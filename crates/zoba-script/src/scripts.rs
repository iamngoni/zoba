//
//  Zoba
//  scripts.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Draws script layers: runs each script once layout knows how big its layer
//! is, and turns what it returns into nodes.
//!
//! A script of Zoba's returns layers the way an agent writes them. One that
//! came with a design from Pen returns Pen's nodes. Either way they can use
//! the design's variables and components, just as if they had been drawn by
//! hand, but they never become part of the file.

use std::{
    collections::{HashMap, HashSet},
    num::NonZero,
    rc::Rc,
    sync::{
        Arc, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicUsize, Ordering},
    },
    thread,
};

use serde_json::{Value as Json, json};
use zoba_doc::{
    At, Document, Draft, Node, Rect, Resolver, Scope, Shape, Sizing, Used, VarTable, Words, expand,
};
use zoba_file::{
    Asset, AssetData, Bind, Color, Id, IdMaker, Inputs, JsonMap, Name, Path, TextValue, VarValue,
};
use zoba_layout::{Measure, TextSize};

use crate::{Header, Host, Job, Limits, Sandbox, ScriptError, ScriptErrorKind};

/// How many scripts can draw each other.
const DEEPEST: usize = 8;
/// How much of what scripts drew is remembered, in bytes.
const ROOM: usize = 64 << 20;
/// How many scripts run side by side at most.
const THREADS: usize = 8;
/// What scripts are called in errors.
const FILE: &str = "script.js";
const PRELUDE: &str = include_str!("draw.js");

/// Runs the scripts of any number of designs and remembers what they drew.
/// Copies share what they remember, and can be used at the same time.
#[derive(Clone, Debug, Default)]
pub struct Scripts(Arc<Shared>);

#[derive(Debug, Default)]
struct Shared {
    /// Sandboxes nobody is using.
    idle: Mutex<Vec<Sandbox>>,
    drawings: Mutex<Drawings>,
}

/// A script's source and everything it was given.
type Key = (Arc<str>, String);

/// What scripts drew before.
#[derive(Debug, Default)]
struct Drawings {
    kept: HashMap<Key, Arc<Drawing>>,
    size: usize,
}

/// What a script returned.
#[derive(Clone, Debug)]
struct Drawing {
    layers: Result<Vec<Json>, ScriptError>,
    /// Whether the layers are nodes of Pen's.
    is_pen: bool,
    log: Vec<String>,
    odd: Option<String>,
    size: usize,
}

/// A script with everything it is given.
struct Ready {
    key: Key,
    given: Json,
    is_pen: bool,
    /// What it is given that doesn't fit.
    notes: Vec<String>,
    /// The variables its own defaults follow.
    vars: Vec<Name>,
}

impl Ready {
    /// Gets the script of a layer ready to draw in this much room.
    fn new(
        source: &Arc<str>,
        inputs: &Inputs,
        seed: Id,
        scope: &Scope,
        (width, height): (f64, f64),
    ) -> Result<Self, ScriptError> {
        let header = Header::read(source)?;
        let table = VarTable::new(&scope.doc);
        let theme = table.theme(&scope.theme);
        let (mut notes, mut vars) = (Vec::new(), Vec::new());
        let look_up = |name: &str| {
            vars.push(name.into());
            table.value(name, &theme).and_then(plain)
        };
        let input = header.given(inputs, look_up, &mut notes);
        let axes = theme.0.iter();
        let axes: JsonMap = axes
            .map(|(axis, value)| (axis.to_string(), json!(&**value)))
            .collect();
        let given = json!({
            "width": width,
            "height": height,
            "seed": seed.to_string(),
            "input": input,
            "theme": axes,
        });
        Ok(Self {
            key: (Arc::clone(source), given.to_string()),
            given,
            is_pen: header.schema.is_some(),
            notes,
            vars,
        })
    }

    /// The same for a node that already says how big it is. `None` for
    /// anything else.
    fn ahead(node: &Node) -> Option<Self> {
        let Shape::Script {
            asset: Some(asset),
            inputs,
            seed,
            scope,
        } = &node.shape
        else {
            return None;
        };
        let (Sizing::Is(w), Sizing::Is(h)) = (node.w, node.h) else {
            return None;
        };
        let AssetData::Text(source) = &asset.data else {
            return None;
        };
        let within = |side: f64, (least, most): (f64, f64)| side.min(most).max(least);
        let size = (within(w, node.w_limits), within(h, node.h_limits));
        Self::new(source, inputs, *seed, scope, size).ok()
    }
}

/// Something to know about a script layer.
#[derive(Clone, Debug, PartialEq)]
pub struct ScriptNote {
    /// The layer.
    pub path: Path,
    /// What there is to know.
    pub kind: ScriptNoteKind,
}

/// What there is to know about a script layer.
#[derive(Clone, Debug, PartialEq)]
pub enum ScriptNoteKind {
    /// It draws nothing, and why.
    Broken(ScriptError),
    /// It draws something, but perhaps not what was meant.
    Odd(String),
    /// A line it wrote to the console.
    Wrote(String),
}

/// Measures the layers of a design, running its scripts along the way.
pub struct Scripted<'a> {
    ruler: &'a mut dyn Measure,
    scripts: &'a Scripts,
    /// What the layers that scripts drew were made from.
    pub used: Used,
    /// What there is to know about the scripts.
    pub notes: Vec<ScriptNote>,
}

impl std::fmt::Debug for Scripted<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Scripted")
            .field("used", &self.used)
            .field("notes", &self.notes)
            .finish_non_exhaustive()
    }
}

/// A lock that is still good after a thread that had it gave up.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Scripts {
    /// A place to run a script in.
    fn sandbox(&self) -> Result<Sandbox, ScriptError> {
        let idle = lock(&self.0.idle).pop();
        idle.map_or_else(|| Sandbox::new(Limits::default(), PRELUDE), Ok)
    }

    fn give_back(&self, sandbox: Sandbox) {
        lock(&self.0.idle).push(sandbox);
    }

    fn remembered(&self, key: &Key) -> Option<Arc<Drawing>> {
        lock(&self.0.drawings).kept.get(key).cloned()
    }

    fn remember(&self, key: Key, drawing: Arc<Drawing>) {
        let mut drawings = lock(&self.0.drawings);
        if drawings.size + drawing.size > ROOM {
            // What is still on show is drawn again in a moment.
            *drawings = Drawings::default();
        }
        drawings.size += drawing.size;
        drawings.kept.insert(key, drawing);
    }

    /// Runs the scripts of nodes that aren't laid out yet but already say how
    /// big they are, several at a time. Laying the nodes out then finds what
    /// they drew. It is never needed, only faster.
    pub fn draw_ahead(&self, tops: &[Node]) {
        let mut known = HashSet::new();
        let mut waiting = Vec::new();
        for top in tops {
            top.walk(&mut |node| {
                if let Some(ready) = Ready::ahead(node)
                    && self.remembered(&ready.key).is_none()
                    && known.insert(ready.key.clone())
                {
                    waiting.push(ready);
                }
            });
        }
        let next = AtomicUsize::new(0);
        let threads = thread::available_parallelism().map_or(1, NonZero::get);
        let threads = threads.min(THREADS).min(waiting.len());
        if threads < 2 {
            return;
        }
        thread::scope(|scope| {
            for _ in 0..threads {
                scope.spawn(|| {
                    while let Some(ready) = waiting.get(next.fetch_add(1, Ordering::Relaxed)) {
                        // What goes wrong is said when it is laid out.
                        drop(self.run(ready, &mut Elsewhere::default()));
                    }
                });
            }
        });
    }

    /// Runs a script, and remembers what it drew unless that may change
    /// without its inputs changing.
    fn run(&self, ready: &Ready, host: &mut dyn Looks) -> Result<Arc<Drawing>, ScriptError> {
        let mut sandbox = self.sandbox()?;
        let job = Job {
            file: FILE.to_owned(),
            source: ready.key.0.to_string(),
            given: ready.given.clone(),
            fresh: true,
            shows_last: false,
        };
        let ran = sandbox.run(job, host);
        if !matches!(&ran.result, Err(error) if error.kind == ScriptErrorKind::Engine) {
            self.give_back(sandbox);
        }
        let mut layers = Vec::new();
        let result = ran
            .result
            .and_then(|returned| spread(returned.unwrap_or_default(), &mut layers));
        let drawing = Arc::new(Drawing {
            size: ready.key.1.len() + layers.iter().map(size_of).sum::<usize>(),
            layers: result.map(|()| layers),
            is_pen: ready.is_pen,
            log: ran.log,
            odd: ran.odd,
        });
        if !host.has_looked() {
            self.remember(ready.key.clone(), Arc::clone(&drawing));
        }
        Ok(drawing)
    }
}

/// A host that knows whether a script saw anything of the design that may
/// change.
trait Looks: Host {
    fn has_looked(&self) -> bool;
}

/// Answers a script that runs away from its design.
#[derive(Default)]
struct Elsewhere {
    was_asked: bool,
}

impl Host for Elsewhere {
    fn call(&mut self, name: &str, args: Vec<Json>) -> Result<Json, String> {
        if name == "color" {
            return color(&args);
        }
        self.was_asked = true;
        ().call(name, args)
    }
}

impl Looks for Elsewhere {
    fn has_looked(&self) -> bool {
        self.was_asked
    }
}

/// Any colour that CSS knows, as `#RRGGBB`.
fn color(args: &[Json]) -> Result<Json, String> {
    let text = args.first().and_then(Json::as_str).unwrap_or_default();
    text.parse::<Color>()
        .map(|color| json!(color.to_string()))
        .map_err(|_| format!("`{text}` isn't a colour"))
}

impl Measure for Scripted<'_> {
    fn text(&mut self, words: &Words, width: Option<f64>) -> TextSize {
        self.ruler.text(words, width)
    }

    fn outline(&mut self, data: &str) -> Option<Rect> {
        self.ruler.outline(data)
    }

    fn script(&mut self, node: &Node) -> Vec<Node> {
        let Shape::Script {
            asset,
            inputs,
            seed,
            scope,
        } = &node.shape
        else {
            return Vec::new();
        };
        let Some(asset) = asset else {
            return vec![sign(node, "Its script isn't in the file")];
        };
        self.draw(node, asset, inputs, *seed, scope)
            .unwrap_or_else(|error| {
                let sign = sign(node, &error.to_string());
                self.note(&node.path, ScriptNoteKind::Broken(error));
                vec![sign]
            })
    }
}

impl<'a> Scripted<'a> {
    /// Runs scripts with `scripts`, and asks `ruler` everything else.
    pub fn new(ruler: &'a mut dyn Measure, scripts: &'a Scripts) -> Self {
        Self {
            ruler,
            scripts,
            used: Used::default(),
            notes: Vec::new(),
        }
    }

    fn note(&mut self, path: &Path, kind: ScriptNoteKind) {
        let path = path.clone();
        self.notes.push(ScriptNote { path, kind });
    }

    fn odd(&mut self, path: &Path, what: impl Into<String>) {
        self.note(path, ScriptNoteKind::Odd(what.into()));
    }

    fn draw(
        &mut self,
        node: &Node,
        asset: &Asset,
        inputs: &Inputs,
        seed: Id,
        scope: &Scope,
    ) -> Result<Vec<Node>, ScriptError> {
        if scope.depth >= DEEPEST {
            let what = format!("Scripts can't draw each other more than {DEEPEST} deep");
            return Err(ScriptError::new(ScriptErrorKind::Depth, what));
        }
        let AssetData::Text(source) = &asset.data else {
            let what = format!("`{}` isn't a script", asset.id);
            return Err(ScriptError::new(ScriptErrorKind::Header, what));
        };
        if node.rect.w <= 0.0 || node.rect.h <= 0.0 {
            self.odd(&node.path, "It has no width or height to draw in");
        }
        let drawing = self.drawing(node, source, inputs, seed, scope)?;
        for line in &drawing.log {
            self.note(&node.path, ScriptNoteKind::Wrote(line.clone()));
        }
        if let Some(odd) = &drawing.odd {
            self.odd(&node.path, format!("In what it returns, {odd}"));
        }
        let layers = drawing.layers.clone()?;
        Ok(self.nodes(layers, drawing.is_pen, &node.path, seed, scope))
    }

    /// Runs a script, unless it has been given exactly the same before.
    fn drawing(
        &mut self,
        node: &Node,
        source: &Arc<str>,
        inputs: &Inputs,
        seed: Id,
        scope: &Scope,
    ) -> Result<Arc<Drawing>, ScriptError> {
        let size = (node.rect.w, node.rect.h);
        let mut ready = Ready::new(source, inputs, seed, scope, size)?;
        self.used.vars.extend(ready.vars.drain(..));
        for note in std::mem::take(&mut ready.notes) {
            self.odd(&node.path, note);
        }
        if let Some(known) = self.scripts.remembered(&ready.key) {
            return Ok(known);
        }
        let scripts = self.scripts;
        let mut answers = Answers {
            scripted: self,
            is_pen: ready.is_pen,
            path: &node.path,
            seed,
            scope,
            has_looked: false,
        };
        scripts.run(&ready, &mut answers)
    }

    /// Turns what a script returned into nodes.
    fn nodes(
        &mut self,
        layers: Vec<Json>,
        is_pen: bool,
        path: &Path,
        seed: Id,
        scope: &Scope,
    ) -> Vec<Node> {
        let found = if is_pen {
            self.pen_page(layers, path, seed, scope)
        } else {
            Some(self.zoba_page(&layers, path, seed, scope))
        };
        let Some((doc, page)) = found else {
            return Vec::new();
        };
        let mut resolver = Resolver::for_script(&doc, scope.depth + 1);
        let theme = Rc::new(scope.theme.clone());
        let nodes = doc
            .children(&page.into())
            .iter()
            .filter_map(|id| {
                let mut node = resolver.part(&expand(&doc, *id)?, &theme)?;
                put_inside(&mut node, path);
                Some(node)
            })
            .collect();
        for trouble in resolver.troubles {
            self.odd(path, format!("In what it draws, {}", trouble.kind));
        }
        self.used.add(resolver.used);
        nodes
    }

    /// The design with a page that has the layers an agent would have written.
    fn zoba_page(
        &mut self,
        layers: &[Json],
        path: &Path,
        seed: Id,
        scope: &Scope,
    ) -> (Document, Id) {
        let ids = seed.to_string().bytes().fold(0_u64, |number, byte| {
            number.wrapping_mul(257).wrapping_add(u64::from(byte))
        });
        let mut draft = Draft::with_ids(&scope.doc, IdMaker::seeded(ids));
        let page = draft.add_page("", None);
        let mut notes = Vec::new();
        for (index, json) in layers.iter().enumerate() {
            let before = draft.doc().clone();
            let mut outline = |data: &str| self.ruler.outline(data);
            if let Err(error) = draft.insert_drawn(&page.into(), At::End, json, &mut outline) {
                // A draft that failed may have half of the layer in it.
                let ids = IdMaker::seeded(ids.wrapping_add(index as u64 + 1));
                draft = Draft::with_ids(&before, ids);
                notes.push(format!("Layer {} can't be drawn: {error}", index + 1));
            } else {
                notes.extend_from_slice(draft.warnings());
                draft.forget_warnings();
            }
        }
        for note in notes {
            self.odd(path, note);
        }
        (draft.doc().clone(), page)
    }

    /// The same, from nodes of Pen's.
    fn pen_page(
        &mut self,
        nodes: Vec<Json>,
        path: &Path,
        seed: Id,
        scope: &Scope,
    ) -> Option<(Document, Id)> {
        let table = VarTable::new(&scope.doc);
        let theme = table.theme(&scope.theme);
        let mut names = Vec::new();
        for node in &nodes {
            followed(node, &mut names);
        }
        let variables = names
            .into_iter()
            .filter_map(|name| {
                self.used.vars.insert(name.into());
                let (kind, value) = match table.value(name, &theme)? {
                    VarValue::Color(Bind::Is(color)) => ("color", json!(color.to_string())),
                    VarValue::Number(Bind::Is(number)) => ("number", number.to_json()),
                    VarValue::Text(TextValue::Is(words)) => ("string", json!(&**words)),
                    VarValue::Toggle(Bind::Is(on)) => ("boolean", json!(on)),
                    _ => return None,
                };
                Some((name.to_owned(), json!({"type": kind, "value": value})))
            })
            .collect();
        let drawn = zoba_pen::drawn(
            Json::Array(nodes),
            &seed.to_string(),
            &variables,
            self.ruler,
        )?;
        for note in &drawn.report.notes {
            self.odd(path, note.to_string());
        }
        let page = drawn.page.page.id;
        Some((scope.doc.with_page(drawn.page, drawn.vars), page))
    }
}

/// Answers what a script asks while it runs.
struct Answers<'s, 'a> {
    scripted: &'s mut Scripted<'a>,
    is_pen: bool,
    path: &'s Path,
    seed: Id,
    scope: &'s Scope,
    /// Whether it saw anything of the design that may change.
    has_looked: bool,
}

impl Looks for Answers<'_, '_> {
    fn has_looked(&self) -> bool {
        self.has_looked
    }
}

impl Host for Answers<'_, '_> {
    fn call(&mut self, name: &str, args: Vec<Json>) -> Result<Json, String> {
        if name == "color" {
            return color(&args);
        }
        let asked = args.into_iter().next().unwrap_or_default();
        match name {
            "value" => {
                self.has_looked = true;
                let text = asked.as_str().unwrap_or_default();
                let name = text.strip_prefix('$').unwrap_or(text);
                self.scripted.used.vars.insert(name.into());
                let table = VarTable::new(&self.scope.doc);
                let theme = table.theme(&self.scope.theme);
                Ok(table
                    .value(name, &theme)
                    .and_then(plain)
                    .unwrap_or_default())
            }
            "measure" => {
                self.has_looked = true;
                let mut layers = Vec::new();
                spread(asked, &mut layers).map_err(|error| error.to_string())?;
                let nodes =
                    self.scripted
                        .nodes(layers, self.is_pen, self.path, self.seed, self.scope);
                let around = nodes.into_iter().map(|mut node| {
                    zoba_layout::place(&mut node, self.scripted);
                    node.bounds()
                });
                let around = around.reduce(|one, other| one.union(&other));
                let (w, h) = around.map_or((0.0, 0.0), |around| (around.w, around.h));
                Ok(json!({"w": w, "h": h}))
            }
            _ => ().call(name, Vec::new()),
        }
    }
}

/// Lists the layers in what a script returned, however they are nested.
/// Nothing, as in `isWide && {…}` or `name && {…}`, is left out.
fn spread(returned: Json, layers: &mut Vec<Json>) -> Result<(), ScriptError> {
    match returned {
        Json::Array(all) => all.into_iter().try_for_each(|json| spread(json, layers)),
        Json::Object(_) => {
            layers.push(returned);
            Ok(())
        }
        Json::Null | Json::Bool(_) => Ok(()),
        Json::String(words) if words.is_empty() => Ok(()),
        Json::Number(count) if count.as_f64() == Some(0.0) => Ok(()),
        other => {
            let what = format!("It has to return a list of layers, but {other} is in there");
            Err(ScriptError::new(ScriptErrorKind::Layers, what))
        }
    }
}

/// About how many bytes a value takes.
fn size_of(json: &Json) -> usize {
    const EACH: usize = std::mem::size_of::<Json>();
    EACH + match json {
        Json::String(text) => text.len(),
        Json::Array(all) => all.iter().map(size_of).sum(),
        Json::Object(map) => map
            .iter()
            .map(|(key, json)| key.len() + EACH + size_of(json))
            .sum(),
        _ => 0,
    }
}

/// The variables that values follow.
fn followed<'j>(json: &'j Json, names: &mut Vec<&'j str>) {
    match json {
        Json::String(text) => {
            if let Some(name) = text.strip_prefix('$')
                && !names.contains(&name)
            {
                names.push(name);
            }
        }
        Json::Array(all) => {
            for json in all {
                followed(json, names);
            }
        }
        Json::Object(map) => {
            for json in map.values() {
                followed(json, names);
            }
        }
        _ => {}
    }
}

/// A variable's value, the way a script sees it.
fn plain(value: &VarValue) -> Option<Json> {
    match value {
        VarValue::Color(Bind::Is(color)) => Some(json!(color.to_string())),
        VarValue::Number(Bind::Is(number)) => Some(number.to_json()),
        VarValue::Text(TextValue::Is(words)) => Some(json!(&**words)),
        VarValue::Toggle(Bind::Is(on)) => Some(json!(on)),
        _ => None,
    }
}

/// Makes the way to a node start with the script that drew it.
fn put_inside(node: &mut Node, path: &Path) {
    node.path = path.join_all(&node.path);
    for child in &mut node.children {
        put_inside(child, path);
    }
}

/// What stands where a script couldn't draw.
fn sign(node: &Node, why: &str) -> Node {
    let path = node.path.join(Id::from_hash("why"));
    let mut sign = Node::new(path, &node.name, Shape::Missing(why.into()));
    // It is as big as it needs to be when the layer has no size itself.
    let sized = |side: f64| (side > 0.0).then_some(Sizing::Is(side));
    sign.w = sized(node.rect.w).unwrap_or_default();
    sign.h = sized(node.rect.h).unwrap_or_default();
    sign
}

#[cfg(test)]
#[path = "scripts_tests.rs"]
mod tests;
