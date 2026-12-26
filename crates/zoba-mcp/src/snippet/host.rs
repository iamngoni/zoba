//
//  Zoba
//  host.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Does what a snippet asks for, on a draft of the design.

use std::{
    path::{Path as FilePath, PathBuf},
    sync::Arc,
};

use serde_json::{Value as Json, json};
use zoba_doc::{At, Delta, Document, Draft, EditError, LibraryDocs, Users};
use zoba_engine::Selection;
use zoba_export::Done;
use zoba_file::{Asset, AssetData, AssetId, Id, JsonMap, Path, relative};
use zoba_html::Layers;
use zoba_script::Host;
use zoba_view::{Axis, LineUp, Room, Side, Views};

use super::{
    ready::ready,
    sizes::Sized,
    wishes::{Errand, Wished},
};
use crate::{
    Agent, Reply,
    args::{Answer, Args, short},
    camera::{Ask, Camera},
    desk::Surroundings,
    export::{self, Asked},
    html::WebPage,
    say::{Boxes, Show, box_json},
};

/// The space between screens that are put next to each other.
const GAP: f64 = 80.0;

/// Does what a snippet asks for.
pub(crate) struct Hands<'a> {
    pub(super) agent: &'a Agent,
    pub(super) draft: Draft,
    pub(super) views: Views,
    around: &'a Surroundings,
    folder: PathBuf,
    selection: Selection,
    /// Layers that were put on a page without a place, and what each should
    /// be next to. They get one once their size is known.
    homeless: Vec<(Id, Option<Path>)>,
    /// New groups that came with a size.
    pub(super) sized: Vec<Sized>,
    /// Assets the snippet changed, and what each is called since.
    changed: Vec<(AssetId, AssetId)>,
    /// The pictures it wants that aren't there yet.
    pub(super) wishes: Vec<Wished>,
    shown: Reply,
    exports: Done,
    pub(super) stash: &'a mut Stash,
    /// What isn't in the layers as it is on their pages.
    pub(super) notes: Vec<String>,
    /// Whether it put in a page that somebody else made.
    pub(super) has_others: bool,
}

/// What a snippet gets besides its code, and what took so long to make that it
/// is kept in case the snippet has to run again.
#[derive(Debug, Default)]
pub(crate) struct Stash {
    /// Pages that were turned into layers before.
    pub(super) given: Vec<Layers>,
    /// The ones it turned itself.
    pub(super) turned: Vec<(WebPage, Arc<Layers>)>,
}

impl Stash {
    /// With pages that are ready.
    pub fn with(given: Vec<Layers>) -> Self {
        Self {
            given,
            ..Self::default()
        }
    }
}

/// What came of a snippet.
#[derive(Debug)]
pub(crate) struct Work {
    pub doc: Document,
    pub delta: Delta,
    /// What may not be what was meant.
    pub warnings: Vec<String>,
    /// The pictures it took.
    pub shown: Reply,
    /// The files it wants written.
    pub exports: Done,
    /// The pictures it wants made.
    pub errands: Vec<Errand>,
    /// What isn't in the layers as it is on their pages.
    pub notes: Vec<String>,
    /// Whether it put in a page that somebody else made.
    pub has_others: bool,
}

pub(super) fn said(error: EditError) -> String {
    error.what
}

/// What a function was called with, one after the other.
pub(super) struct Given(std::vec::IntoIter<Json>);

impl Given {
    pub fn any(&mut self) -> Json {
        self.0.next().unwrap_or_default()
    }

    fn maybe_text(&mut self) -> Option<String> {
        match self.any() {
            Json::String(text) => Some(text),
            _ => None,
        }
    }

    pub fn text(&mut self, what: &str) -> Answer<String> {
        match self.any() {
            Json::String(text) => Ok(text),
            other => Err(format!("{what} is missing, and got {}", short(&other))),
        }
    }

    pub fn map(&mut self) -> Answer<JsonMap> {
        match self.any() {
            Json::Object(map) => Ok(map),
            Json::Null => Ok(JsonMap::new()),
            other => Err(format!("expected an object, not {}", short(&other))),
        }
    }

    pub fn options(&mut self) -> Answer<Args> {
        self.map().map(Args::new)
    }
}

/// Refuses options that would do nothing.
pub(super) fn nothing_left(args: &Args, who: &str, takes: &str) -> Answer<()> {
    match args.left().first() {
        None => Ok(()),
        Some(name) => Err(format!("{who} takes {takes}, not `{name}`")),
    }
}

fn show(args: &mut Args) -> Answer<Show> {
    let show = Show {
        depth: args.count(&["depth"])?,
        inside: args.flag(&["inside", "resolveInstances"])?.unwrap_or(false),
        values: args.flag(&["values", "resolveVariables"])?.unwrap_or(false),
    };
    // Pen has paths left out unless this is set, and here they never are.
    args.take(&["includePathGeometry"]);
    nothing_left(args, "it", "depth, inside and values")?;
    Ok(show)
}

fn users(word: Option<&str>) -> Answer<Users> {
    match word {
        None => Ok(Users::Refuse),
        Some("detach") => Ok(Users::Detach),
        Some("remove" | "delete") => Ok(Users::Remove),
        Some(other) => Err(format!(
            "`uses` is \"detach\" or \"remove\", not \"{other}\""
        )),
    }
}

/// Whether what was written says where a layer goes.
pub(super) fn has_place(keys: &JsonMap) -> bool {
    const PLACES: [&str; 7] = ["x", "y", "left", "top", "right", "bottom", "pin"];
    PLACES.iter().any(|key| keys.contains_key(*key))
}

impl<'a> Hands<'a> {
    pub fn new(
        agent: &'a Agent,
        doc: &Document,
        views: Views,
        around: &'a Surroundings,
        folder: PathBuf,
        selection: Selection,
        stash: &'a mut Stash,
    ) -> Self {
        Self {
            agent,
            draft: Draft::new(doc),
            views,
            around,
            folder,
            selection,
            homeless: Vec::new(),
            sized: Vec::new(),
            changed: Vec::new(),
            wishes: Vec::new(),
            shown: Reply::default(),
            exports: Done::default(),
            stash,
            notes: Vec::new(),
            has_others: false,
        }
    }

    /// What came of it, once the snippet has ended.
    pub fn finish(mut self) -> Answer<Work> {
        self.settle()?;
        self.check_sizes();
        self.draft.review();
        let errands = self.errands();
        let warnings = self.draft.warnings().to_vec();
        let (doc, delta) = self.draft.finish();
        Ok(Work {
            doc,
            delta,
            warnings,
            shown: self.shown,
            exports: self.exports,
            errands,
            notes: self.notes,
            has_others: self.has_others,
        })
    }

    pub(super) fn find(&self, wanted: &str) -> Answer<Path> {
        self.draft.find(wanted).map_err(said)
    }

    fn page_named(&self, wanted: &str) -> Answer<Id> {
        let doc = self.draft.doc();
        let named = doc.pages().iter().find(|page| &*page.name == wanted);
        if let Some(page) = named {
            return Ok(page.id);
        }
        let path = self.find(wanted)?;
        let page = path.as_id().and_then(|id| doc.page(id));
        page.map(|page| page.id)
            .ok_or_else(|| format!("{} isn't a page", doc.called(&path)))
    }

    /// The page the user sees, or the first.
    fn page(&self) -> Id {
        let doc = self.draft.doc();
        let seen = self.selection.page.filter(|page| doc.page(*page).is_some());
        seen.or_else(|| doc.pages().first().map(|page| page.id))
            .unwrap_or_else(|| doc.id())
    }

    fn is_page(&self, path: &Path) -> bool {
        self.draft.doc().page(path.first()).is_some()
    }

    fn at(&self, json: &Json) -> Answer<At> {
        let beside = |json: &Json| {
            let wanted = json.as_str().unwrap_or_default();
            let path = self.find(wanted)?;
            path.as_id()
                .ok_or_else(|| format!("{} is part of a component", self.draft.called(&path)))
        };
        match json {
            Json::Null => Ok(At::End),
            Json::String(word) if word == "start" || word == "first" => Ok(At::Start),
            Json::String(word) if word == "end" || word == "last" => Ok(At::End),
            Json::Number(number) if number.as_u64().is_some() => {
                let index = number.as_u64().and_then(|at| usize::try_from(at).ok());
                Ok(At::Index(index.unwrap_or(usize::MAX)))
            }
            Json::Object(map) => match (map.get("before"), map.get("after")) {
                (Some(layer), None) => beside(layer).map(At::Before),
                (None, Some(layer)) => beside(layer).map(At::After),
                _ => Err("a place is {before: layer} or {after: layer}".to_owned()),
            },
            other => Err(format!(
                "a place is a number, \"start\", \"end\", {{before: layer}} or {{after: layer}}, \
                 not {}",
                short(other)
            )),
        }
    }

    /// A layer that is there already isn't put in a second time. Whoever tries
    /// means a copy, or wants to move it.
    fn refuse_known(&self, layer: &JsonMap) -> Answer<()> {
        let id = layer.get("id").and_then(Json::as_str);
        let id = id.and_then(|id| id.parse::<Id>().ok());
        if let Some(known) = id.filter(|id| self.draft.doc().layer(*id).is_some()) {
            return Err(format!(
                "{} is there already. Use `copy` for another one like it or `move` to put it \
                 here. Without its `id` it is a new layer",
                self.draft.called(&known.into())
            ));
        }
        let children = layer.get("children").and_then(Json::as_array);
        let mut children = children.into_iter().flatten().filter_map(Json::as_object);
        children.try_for_each(|child| self.refuse_known(child))
    }

    /// Layers that were read before can't be put in again as they are: what
    /// is in them may be only a list of IDs.
    fn refuse_ids(&self, layer: &JsonMap) -> Answer<()> {
        let Some(Json::Array(children)) = layer.get("children") else {
            return match layer.get("children") {
                None | Some(Json::Null) => Ok(()),
                Some(other) => Err(format!(
                    "`children` takes a list of layers, not {}",
                    short(other)
                )),
            };
        };
        for child in children {
            match child {
                Json::Object(child) => self.refuse_ids(child)?,
                Json::String(text) => {
                    let path = text.parse::<Path>().ok();
                    let known = path.filter(|path| self.draft.doc().layer(path.first()).is_some());
                    if let Some(path) = known {
                        return Err(format!(
                            "{} is there already. Use `copy` for another one like it, `move` to \
                             put it here, or `wrap` to put a frame around it",
                            self.draft.called(&path)
                        ));
                    }
                }
                _ => {}
            }
        }
        Ok(())
    }

    fn insert(&mut self, mut given: Given) -> Answer<Json> {
        let into = match given.maybe_text() {
            Some(wanted) => self.find(&wanted)?,
            None => self.page().into(),
        };
        let layer = self.stocked(&mut given, true)?;
        let at = self.at(&given.any())?;
        self.refuse_known(&layer)?;
        self.refuse_ids(&layer)?;
        let is_placed = has_place(&layer);
        let studio = self.agent.desk().studio();
        let mut outline = |data: &str| studio.outline(data);
        let id = self
            .draft
            .insert_drawn(&into, at, &Json::Object(layer), &mut outline)
            .map_err(said)?;
        self.size_new(id)?;
        if !is_placed && self.is_page(&into) {
            // Next to the one before it, even when that has no place yet.
            let beside = self.draft.doc().children(&into).iter();
            let before = beside.take_while(|other| **other != id).last();
            let before = before.map(|before| Path::from(*before));
            self.homeless.push((id, before));
        }
        Ok(json!(id.to_string()))
    }

    fn update(&mut self, mut given: Given) -> Answer<Json> {
        let path = self.find(&given.text("the layer to change")?)?;
        let mut keys = self.stocked(&mut given, false)?;
        self.keep_inputs(&path, &mut keys);
        // A layer that was read and changed can be given back whole.
        keys.shift_remove("id");
        let doc = self.draft.doc();
        let now = doc.children(&path).iter().map(|id| json!(id.to_string()));
        if keys.get("children") == Some(&now.collect()) {
            keys.shift_remove("children");
        }
        self.refuse_ids(&keys)?;
        if has_place(&keys) || keys.contains_key("place") {
            self.homeless.retain(|(id, _)| Path::from(*id) != path);
        }
        self.update_sized(&path, &keys)?;
        Ok(Json::Null)
    }

    fn replace(&mut self, mut given: Given) -> Answer<Json> {
        let path = self.find(&given.text("the layer to replace")?)?;
        let layer = self.stocked(&mut given, true)?;
        self.refuse_ids(&layer)?;
        let studio = self.agent.desk().studio();
        let mut outline = |data: &str| studio.outline(data);
        let id = self
            .draft
            .replace_drawn(&path, &Json::Object(layer), &mut outline)
            .map_err(said)?;
        self.size_new(id)?;
        Ok(json!(id.to_string()))
    }

    fn move_to(&mut self, mut given: Given) -> Answer<Json> {
        let path = self.find(&given.text("the layer to move")?)?;
        let doc = self.draft.doc();
        let from = path
            .as_id()
            .and_then(|id| doc.layer(id))
            .map(|layer| layer.parent.clone());
        let wanted = given.maybe_text();
        let into = match (&wanted, &from) {
            (Some(wanted), _) => self.find(wanted)?,
            (None, Some(from)) => from.clone(),
            (None, None) => {
                let called = doc.called(&path);
                return Err(format!("{called} can't be moved within a component"));
            }
        };
        let at = self.at(&given.any())?;
        let screen = from.as_ref().and_then(|from| doc.top_of(from.first()));
        self.draft.move_to(&path, &into, at).map_err(said)?;
        // Where it was in another layer means nothing on a page.
        if self.is_page(&into)
            && from.is_some_and(|from| !self.is_page(&from))
            && let Some(id) = path.as_id()
        {
            let keys = [("x", Json::Null), ("y", Json::Null), ("pin", Json::Null)];
            let keys = keys.map(|(key, value)| (key.to_owned(), value));
            self.draft
                .update(&path, &JsonMap::from_iter(keys))
                .map_err(said)?;
            // It stays close to the screen it came out of.
            let screen = screen.filter(|screen| self.draft.doc().page_of(*screen) == into.as_id());
            self.homeless.push((id, screen.map(Path::from)));
        }
        Ok(Json::Null)
    }

    fn copy(&mut self, mut given: Given) -> Answer<Json> {
        let from = self.find(&given.text("the layer to copy")?)?;
        let wanted = given.maybe_text();
        let changes = self.stocked(&mut given, false)?;
        let at = given.any();
        let doc = self.draft.doc();
        if let Some(page) = doc.page(from.first()) {
            let (id, name) = (page.id, changes.get("name").and_then(Json::as_str));
            let new = self.draft.copy_page(id, name).map_err(said)?;
            return Ok(json!(new.to_string()));
        }
        let own = doc.layer(from.first()).map(|layer| layer.parent.clone());
        let into = match (wanted, own) {
            (Some(wanted), _) => self.find(&wanted)?,
            (None, Some(own)) => own,
            (None, None) => return Err(format!("`{from}` isn't there")),
        };
        let is_beside = doc.children(&into).contains(&from.first());
        let at = match at {
            Json::Null if is_beside => At::After(from.first()),
            at => self.at(&at)?,
        };
        let is_placed = has_place(&changes);
        let before = self.group_size(&from);
        let id = self.draft.copy(&from, &into, at, &changes).map_err(said)?;
        if let Some(before) = before {
            self.stretch_copy(&id.into(), &before)?;
        }
        if !is_placed && self.is_page(&into) {
            self.homeless.push((id, is_beside.then_some(from)));
        }
        Ok(json!(id.to_string()))
    }

    /// Gives layers that were put on a page without a place one, now that
    /// they are as big as they will be.
    fn settle(&mut self) -> Answer<()> {
        let homeless = std::mem::take(&mut self.homeless);
        let mut left: Vec<Id> = homeless.iter().map(|(id, _)| *id).collect();
        for (id, near) in homeless {
            let doc = self.draft.doc();
            let page = doc
                .layer(id)
                .and_then(|layer| doc.page(layer.parent.first()))
                .map(|page| page.id);
            let view = self.views.of(doc);
            if let (Some(page), Some(laid)) = (page, view.top(id)) {
                let size = laid.node.bounds();
                let room = Room {
                    w: size.w,
                    h: size.h,
                    gap: GAP,
                    side: Side::Right,
                    near,
                    moving: left.clone(),
                };
                let (x, y) = view.room(page, &room);
                // A turned layer takes more room than its own box.
                let (dx, dy) = (laid.node.rect.x - size.x, laid.node.rect.y - size.y);
                let origin = laid.node.origin;
                let keys = [("x", x + dx + origin.0), ("y", y + dy + origin.1)];
                let keys = keys.map(|(key, value)| (key.to_owned(), json!(value)));
                self.draft
                    .update(&id.into(), &JsonMap::from_iter(keys))
                    .map_err(said)?;
            }
            left.retain(|other| *other != id);
        }
        Ok(())
    }

    /// A layer without what is in it.
    fn shallow(&self, path: &Path) -> Answer<Json> {
        let show = Show {
            depth: Some(0),
            ..Show::default()
        };
        show.read(self.draft.doc(), path).map(Json::Object)
    }

    fn find_one(&mut self, wanted: &Json) -> Answer<Json> {
        if let Json::String(name) = wanted
            && let Ok(path) = self.draft.find(name)
        {
            return self.shallow(&path);
        }
        let found = self.draft.find_all(wanted).map_err(said)?;
        match &found[..] {
            [only] => self.shallow(only),
            [] => match wanted {
                // This one knows names that are close.
                Json::String(name) => Err(self.find(name).err().unwrap_or_default()),
                _ => Err(format!("no layer fits {}", short(wanted))),
            },
            several => {
                let doc = self.draft.doc();
                let some = several.iter().take(6).map(|path| doc.called(path));
                let some: Vec<String> = some.collect();
                let more = several.len().saturating_sub(some.len());
                let more = if more > 0 {
                    format!(" and {more} more")
                } else {
                    String::new()
                };
                Err(format!(
                    "{} layers fit {}: {}{more}. Say more about the one you mean, or use `findAll`",
                    several.len(),
                    short(wanted),
                    some.join(", ")
                ))
            }
        }
    }

    fn walk(&self, start: Option<String>, mut options: Args) -> Answer<Json> {
        let mut show = show(&mut options)?;
        // Without a number it goes all the way.
        let doc = self.draft.doc();
        let starts: Vec<Path> = match start {
            Some(wanted) => vec![self.find(&wanted)?],
            None => doc.pages().iter().map(|page| page.id.into()).collect(),
        };
        let mut rows = Vec::new();
        for start in &starts {
            let is_page = self.is_page(start);
            // A page isn't a layer, so its layers are where it starts.
            show.depth = show.depth.map(|depth| depth + usize::from(is_page));
            let map = show.read(doc, start)?;
            let page = doc.page_of(start.first()).unwrap_or_else(|| start.first());
            if is_page {
                let mut map = map;
                if let Some(Json::Array(children)) = map.shift_remove("children") {
                    for (index, child) in children.into_iter().enumerate() {
                        flat(child, 0, index, page, &mut rows);
                    }
                }
            } else {
                flat(Json::Object(map), 0, 0, page, &mut rows);
            }
            show.depth = show.depth.map(|depth| depth - usize::from(is_page));
        }
        Ok(Json::Array(rows))
    }

    /// Where everything in a layer or page is.
    fn boxes(&mut self, start: Option<String>) -> Answer<Json> {
        self.settle()?;
        let doc = self.draft.doc();
        let starts: Vec<Path> = match start {
            Some(wanted) => vec![self.find(&wanted)?],
            None => doc.pages().iter().map(|page| page.id.into()).collect(),
        };
        let boxes = Boxes::in_view(&self.views.of(doc), &starts);
        let all = boxes.iter();
        let all = all.map(|(path, boxed)| (path.to_string(), box_json(boxed)));
        Ok(Json::Object(all.collect()))
    }

    fn box_of(&mut self, wanted: &str) -> Answer<Json> {
        let path = self.find(wanted)?;
        self.settle()?;
        let doc = self.draft.doc();
        if self.is_page(&path) {
            let view = self.views.of(doc);
            let tops = view.page(path.first());
            let all = tops.iter().map(|top| top.node.bounds());
            let all = all.reduce(|all, one| all.union(&one)).unwrap_or_default();
            return Ok(json!({"x": all.x, "y": all.y, "w": all.w, "h": all.h}));
        }
        let boxes = Boxes::in_view(&self.views.of(doc), std::slice::from_ref(&path));
        boxes
            .get(&path)
            .map(|boxed| box_json(&boxed))
            .ok_or_else(|| format!("{} is hidden, so it isn't anywhere", doc.called(&path)))
    }

    fn pages(&self) -> Answer<Json> {
        let current = self.page();
        let pages = self.draft.doc().pages().iter().map(|page| {
            let mut map = self.shallow(&page.id.into())?;
            map["current"] = json!(page.id == current);
            // As Pen calls it.
            map["isActive"] = map["current"].clone();
            Ok(map)
        });
        pages.collect()
    }

    fn page_place(&self, json: &Json) -> Answer<Option<usize>> {
        let pages = self.draft.doc().pages();
        let index = |json: &Json| {
            let id = self.page_named(json.as_str().unwrap_or_default())?;
            Ok::<_, String>(pages.iter().position(|page| page.id == id).unwrap_or(0))
        };
        match json {
            Json::Null => Ok(None),
            Json::Number(number) => {
                let at = number.as_u64().and_then(|at| usize::try_from(at).ok());
                at.map(Some)
                    .ok_or_else(|| "a page's place is a number from 0".to_owned())
            }
            Json::String(word) if word == "start" => Ok(Some(0)),
            Json::String(word) if word == "end" => Ok(None),
            Json::Object(map) => match (map.get("before"), map.get("after")) {
                (Some(page), None) => index(page).map(Some),
                (None, Some(page)) => index(page).map(|at| Some(at + 1)),
                _ => Err("a page's place is a number, {before: page} or {after: page}".to_owned()),
            },
            other => Err(format!("a page's place is a number, not {}", short(other))),
        }
    }

    fn move_page(&mut self, mut given: Given) -> Answer<Json> {
        let id = self.page_named(&given.text("the page to move")?)?;
        let pages = self.draft.doc().pages();
        let now = pages.iter().position(|page| page.id == id).unwrap_or(0);
        let to = self.page_place(&given.any())?;
        let to = to.unwrap_or(pages.len());
        // Places are counted with the page still where it was.
        let to = if to > now && to > 0 { to - 1 } else { to };
        self.draft.move_page(id, to).map_err(said)?;
        Ok(Json::Null)
    }

    fn add_page(&mut self, mut given: Given) -> Answer<Json> {
        let name = given.text("the page's name")?;
        let at = self.page_place(&given.any())?;
        let id = self.draft.add_page(&name, at);
        let background = given.any();
        if !background.is_null() {
            let keys = JsonMap::from_iter([("background".to_owned(), background)]);
            self.draft.update_page(id, &keys).map_err(said)?;
        }
        Ok(json!(id.to_string()))
    }

    fn selection(&self) -> Answer<Json> {
        let doc = self.draft.doc();
        let layers = self.selection.layers.iter();
        // Something the snippet removed can't be read any more.
        let there = layers.filter(|path| doc.layer(path.first()).is_some());
        there.map(|path| self.shallow(path)).collect()
    }

    fn variables(&self) -> Json {
        let vars = self.draft.doc().vars().iter().map(|var| {
            let mut map = var.to_json();
            map.shift_remove("var");
            (var.name.to_string(), Json::Object(map))
        });
        Json::Object(vars.collect())
    }

    fn axes(&self) -> Json {
        let axes = self.draft.doc().axes().iter().map(|axis| {
            let values = axis.values.iter().map(ToString::to_string).collect();
            (axis.name.to_string(), values)
        });
        Json::Object(axes.collect())
    }

    pub(super) fn paths(&self, json: &Json) -> Answer<Vec<Path>> {
        let all = json.as_array().into_iter().flatten();
        all.filter_map(Json::as_str)
            .map(|wanted| self.find(wanted))
            .collect()
    }

    fn wrap(&mut self, mut given: Given) -> Answer<Json> {
        let paths = self.paths(&given.any())?;
        let layer = self.stocked(&mut given, false)?;
        self.refuse_ids(&layer)?;
        self.settle()?;
        let new = self
            .views
            .wrap(&mut self.draft, &paths, &layer)
            .map_err(said)?;
        Ok(json!(new.to_string()))
    }

    fn unwrap(&mut self, mut given: Given) -> Answer<Json> {
        let path = self.find(&given.text("the frame to take away")?)?;
        self.settle()?;
        let left = self.views.unwrap(&mut self.draft, &path).map_err(said)?;
        Ok(left.iter().map(ToString::to_string).collect())
    }

    fn align(&mut self, mut given: Given) -> Answer<Json> {
        let paths = self.paths(&given.any())?;
        let word = given.text("how to line them up")?;
        let (axis, to) = match word.as_str() {
            "left" => (Axis::Across, LineUp::Start),
            "center" | "centre" => (Axis::Across, LineUp::Middle),
            "right" => (Axis::Across, LineUp::End),
            "top" => (Axis::Down, LineUp::Start),
            "middle" => (Axis::Down, LineUp::Middle),
            "bottom" => (Axis::Down, LineUp::End),
            other => {
                return Err(format!(
                    "align takes \"left\", \"center\", \"right\", \"top\", \"middle\" or \
                     \"bottom\", not \"{other}\""
                ));
            }
        };
        self.settle()?;
        self.views
            .align(&mut self.draft, &paths, axis, to)
            .map_err(said)?;
        Ok(Json::Null)
    }

    fn space_out(&mut self, mut given: Given) -> Answer<Json> {
        let paths = self.paths(&given.any())?;
        let axis = match given.maybe_text().as_deref() {
            Some("x" | "across" | "row" | "horizontal") => Axis::Across,
            Some("y" | "down" | "column" | "vertical") => Axis::Down,
            _ => {
                return Err(
                    "spaceOut takes \"x\" or \"y\", as in spaceOut(cards, \"x\", 16)".into(),
                );
            }
        };
        let gap = given.any().as_f64();
        self.settle()?;
        self.views
            .space_out(&mut self.draft, &paths, axis, gap)
            .map_err(said)?;
        Ok(Json::Null)
    }

    fn empty_space(&mut self, mut given: Given) -> Answer<Json> {
        let mut args = given.options()?;
        let (Some(w), Some(h)) = (args.number(&["w"])?, args.number(&["h"])?) else {
            return Err(
                "emptySpace takes how much room there has to be, as in emptySpace({w: 390, h: 844})"
                    .to_owned(),
            );
        };
        let side = match args.text(&["side"])?.as_deref() {
            None | Some("right") => Side::Right,
            Some("left") => Side::Left,
            Some("below" | "bottom" | "down") => Side::Below,
            Some("above" | "top" | "up") => Side::Above,
            Some(other) => {
                return Err(format!(
                    "`side` is \"right\", \"left\", \"below\" or \"above\", not \"{other}\""
                ));
            }
        };
        let gap = args.number(&["gap"])?.unwrap_or(GAP).max(0.0);
        let near = args.text(&["near"])?;
        let page = args.text(&["page"])?;
        self.settle()?;
        let near = near.map(|near| self.find(&near)).transpose()?;
        // A page to be near is only the page to look on.
        let (near, on) = match near {
            Some(path) if self.is_page(&path) => (None, Some(path.first())),
            near => (near, None),
        };
        let doc = self.draft.doc();
        let of = near.as_ref().and_then(|near| doc.page_of(near.first()));
        let page = match page {
            Some(page) => self.page_named(&page)?,
            None => on.or(of).unwrap_or_else(|| self.page()),
        };
        let room = Room {
            w: w.max(0.0),
            h: h.max(0.0),
            gap,
            side,
            near,
            moving: Vec::new(),
        };
        let (x, y) = self.views.of(doc).room(page, &room);
        Ok(json!({"x": x, "y": y, "in": page.to_string()}))
    }

    fn camera(&self) -> Camera<'_> {
        Camera {
            views: &self.views,
            doc: self.draft.doc(),
            around: self.around,
            page: self.page(),
        }
    }

    fn screenshot(&mut self, mut given: Given) -> Answer<Json> {
        let paths = self.paths(&given.any())?;
        let mut options = given.options()?;
        let ask = Ask::read(&mut options)?;
        nothing_left(
            &options,
            "screenshot",
            "size, scale, area, margin, background, theme, alone, together and shadows",
        )?;
        self.settle()?;
        let mut shown = std::mem::take(&mut self.shown);
        let taken = self.camera().take(&paths, &ask, &mut shown);
        self.shown = shown;
        taken.map(|()| Json::Null)
    }

    fn export(&mut self, mut given: Given) -> Answer<Json> {
        let paths = self.paths(&given.any())?;
        let mut options = given.options()?;
        let asked = Asked::read(&mut options, |path| self.agent.place(path))?;
        nothing_left(
            &options,
            "exportTo",
            "format, to, scale, quality, background, theme, shadows and words",
        )?;
        self.settle()?;
        let done = asked.make(&self.camera(), &paths)?;
        for note in &done.notes {
            self.draft.warn(note.clone());
        }
        if asked.is_shown {
            return Ok(json!(export::show(&done)));
        }
        let names = done.files.iter();
        let names = names.map(|file| file.path.display().to_string());
        let names = names.collect();
        self.exports.files.extend(done.files);
        self.exports.extras.extend(done.extras);
        Ok(names)
    }

    fn assets(&self) -> Json {
        let doc = self.draft.doc();
        let used = doc.references().assets;
        let assets = doc.assets().map(|asset| {
            let mut map = json!({
                "id": asset.id.as_str(),
                "mime": &*asset.mime,
                "used": used.contains(&asset.id),
            });
            if let Some((w, h)) = asset.size {
                map["w"] = json!(w);
                map["h"] = json!(h);
            }
            // Who made it, or what it stands in for.
            for name in ["credit", "wish"] {
                let own = asset.extra.as_ref().and_then(|extra| extra.get(name));
                if let Some(own) = own {
                    map[name] = own.clone();
                }
            }
            map
        });
        assets.collect()
    }

    pub(super) fn asset(&self, id: &str) -> Answer<Arc<Asset>> {
        let doc = self.draft.doc();
        let mut wanted = id.parse::<AssetId>().ok();
        // Its ID comes from what is in it, so the one it had before an edit
        // still says which one is meant.
        for (old, new) in &self.changed {
            if wanted.as_ref() == Some(old) && doc.asset(old).is_none() {
                wanted = Some(new.clone());
            }
        }
        // The same goes for one that stood in for a picture.
        if let Some(id) = &wanted
            && doc.asset(id).is_none()
        {
            wanted = self.agent.desk().easel().became(id);
        }
        let found = wanted.and_then(|id| doc.asset(&id).cloned());
        found.ok_or_else(|| {
            let known: Vec<_> = doc.assets().map(|asset| asset.id.to_string()).collect();
            if known.is_empty() {
                format!("there is no asset `{id}`. The design has none")
            } else {
                format!("there is no asset `{id}`. There are {}", known.join(", "))
            }
        })
    }

    fn read_asset(&self, id: &str) -> Answer<Json> {
        if let Some(ready) = ready(id) {
            return Ok(json!(ready?.text));
        }
        let asset = self.asset(id)?;
        text_of(&asset).map(|text| json!(text))
    }

    fn edit_asset(&mut self, mut given: Given) -> Answer<Json> {
        let id = given.text("the asset's ID")?;
        if let Some(ready) = ready(&id) {
            // One of its own, so that what uses the ready-made one stays.
            let ready = ready?;
            let text = edited(ready.text, &given.any())?;
            let new = Asset::text(&ready.file_name(), ready.mime(), &text);
            return Ok(json!(self.draft.add_asset(new).as_str()));
        }
        let old = self.asset(&id)?;
        let text = edited(&text_of(&old)?, &given.any())?;
        let new = Asset::text(old.id.name(), &old.mime, &text);
        let (id, _) = self.draft.swap_asset(&old.id, new).map_err(said)?;
        self.changed.push((old.id.clone(), id.clone()));
        Ok(json!(id.as_str()))
    }

    /// Uses another design's components and variables. They can be used in
    /// the same snippet.
    fn use_library(&mut self, mut given: Given) -> Answer<Json> {
        let name = given.text("what to call it")?;
        let file = given.text("the design's file")?;
        let path = self.agent.place(&file);
        let design = self.agent.open(&path.to_string_lossy())?;
        let relative = relative(&self.folder, &design.path());
        self.draft.add_library(&name, &relative).map_err(said)?;
        let mut linked: LibraryDocs = self.draft.doc().linked().clone();
        linked.insert(name.as_str().into(), design.now().doc.into());
        self.draft.link(linked.into());
        let doc = design.now().doc;
        let components = doc.components().into_iter();
        Ok(components
            .map(|component| json!(format!("{name}:{}", component.name())))
            .collect())
    }
}

/// A tree of layers as a list, with each layer's place in the tree.
fn flat(layer: Json, depth: usize, index: usize, page: Id, rows: &mut Vec<Json>) {
    let Json::Object(mut map) = layer else { return };
    let children = map.get_mut("children").map(Json::take);
    let mut inside = Vec::new();
    match children {
        Some(Json::Array(children)) => {
            // What isn't shown any more is only listed.
            let ids = children.iter().map(|child| match child {
                Json::Object(child) => child.get("id").cloned().unwrap_or_default(),
                id => id.clone(),
            });
            map.insert("children".into(), ids.collect());
            inside = children;
        }
        Some(other) => {
            map.insert("children".into(), other);
        }
        None => {}
    }
    rows.push(json!([depth, index, page.to_string(), map]));
    for (index, child) in inside.into_iter().enumerate() {
        flat(child, depth + 1, index, page, rows);
    }
}

/// The text of a script, shader or drawing.
pub(crate) fn text_of(asset: &Asset) -> Answer<String> {
    match &asset.data {
        AssetData::Text(text) => Ok(text.to_string()),
        _ => Err(format!(
            "`{}` is {}, which has no text to read",
            asset.id, asset.mime
        )),
    }
}

/// A text after some edits: `{find, replace, all}`, one after the other.
pub(crate) fn edited(text: &str, edits: &Json) -> Answer<String> {
    let mut text = text.to_owned();
    let edits = match edits {
        Json::Array(edits) => edits.clone(),
        one => vec![one.clone()],
    };
    for edit in edits {
        let Json::Object(map) = edit else {
            return Err(format!(
                "an edit is an object such as {{find: \"12\", replace: \"16\"}}, not {}",
                short(&edit)
            ));
        };
        let mut args = Args::new(map);
        let find = args.need(
            &["find", "old", "old_string", "oldText"],
            "the text to change",
        )?;
        let new = args
            .text(&["replace", "new", "new_string", "newText", "with"])?
            .unwrap_or_default();
        let is_all = args
            .flag(&["all", "replaceAll", "replace_all"])?
            .unwrap_or(false);
        let count = text.matches(&find).count();
        let shown = short(&json!(find));
        text = match count {
            0 => return Err(format!("{shown} isn't in it")),
            1 => text.replacen(&find, &new, 1),
            _ if is_all => text.replace(&find, &new),
            _ => {
                return Err(format!(
                    "{shown} is in it {count} times. Give more of the text around it, or set \
                     `all: true`"
                ));
            }
        };
    }
    Ok(text)
}

/// Reads a picture from disk, to be kept in a design.
pub(crate) fn read_picture(path: &FilePath) -> Answer<Asset> {
    let wrong = |error: &dyn std::fmt::Display| format!("{}: {error}", path.display());
    let content = std::fs::read(path).map_err(|error| wrong(&error))?;
    let content = zoba_image::take_in(content).map_err(|error| wrong(&error))?;
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    Asset::from_picture(&name, content).map_err(|error| wrong(&error))
}

/// What kind of file a text is, from its name or how it starts.
pub(crate) fn mime_of(name: &str, text: &str) -> &'static str {
    let ending = FilePath::new(name).extension();
    let ending = ending.map(|ending| ending.to_string_lossy().to_lowercase());
    match ending.as_deref() {
        Some("js" | "mjs") => "text/javascript",
        Some("glsl" | "frag" | "sksl" | "shader" | "fs") => "x-shader/x-fragment",
        Some("svg") => "image/svg+xml",
        _ if text.trim_start().starts_with("<svg") || text.contains("<svg ") => "image/svg+xml",
        _ if text.contains("gl_FragColor")
            || text.contains("mainImage")
            || text.contains("half4 main")
            || text.contains("void main") =>
        {
            "x-shader/x-fragment"
        }
        _ => "text/javascript",
    }
}

impl Host for Hands<'_> {
    fn call(&mut self, name: &str, args: Vec<Json>) -> Answer<Json> {
        let mut given = Given(args.into_iter());
        let nothing = |()| Json::Null;
        match name {
            "insert" => self.insert(given),
            "update" => self.update(given),
            "replace" => self.replace(given),
            "move" => self.move_to(given),
            "copy" => self.copy(given),
            "remove" => {
                let path = self.find(&given.text("the layer to remove")?)?;
                let users = users(given.maybe_text().as_deref())?;
                if let Some(page) = self.draft.doc().page(path.first()) {
                    let id = page.id;
                    return self.draft.remove_page(id, users).map(nothing).map_err(said);
                }
                self.draft.remove(&path, users).map(nothing).map_err(said)
            }
            "get" => {
                let path = self.find(&given.text("the layer to read")?)?;
                let show = show(&mut given.options()?)?;
                show.read(self.draft.doc(), &path).map(Json::Object)
            }
            "find" => self.find_one(&given.any()),
            "findAll" => {
                let found = self.draft.find_all(&given.any()).map_err(said)?;
                found.iter().map(|path| self.shallow(path)).collect()
            }
            "walk" => {
                let start = given.maybe_text();
                self.walk(start, given.options()?)
            }
            "box" => self.box_of(&given.text("the layer to look at")?),
            "boxes" => self.boxes(given.maybe_text()),
            "pages" => self.pages(),
            "selection" => self.selection(),
            "addPage" => self.add_page(given),
            "movePage" => self.move_page(given),
            "copyPage" => {
                let page = self.page_named(&given.text("the page to copy")?)?;
                let name = given.maybe_text();
                let new = self.draft.copy_page(page, name.as_deref()).map_err(said)?;
                Ok(json!(new.to_string()))
            }
            "removePage" => {
                let page = self.page_named(&given.text("the page to remove")?)?;
                let users = users(given.maybe_text().as_deref())?;
                self.draft
                    .remove_page(page, users)
                    .map(nothing)
                    .map_err(said)
            }
            "variables" => Ok(self.variables()),
            "setVariables" => {
                let map = given.map()?;
                self.draft.set_vars(&map).map(nothing).map_err(said)
            }
            "renameVariable" => {
                let from = given.text("the variable's name")?;
                let to = given.text("its new name")?;
                let bare = |name: &str| name.trim().trim_start_matches('$').to_owned();
                self.draft
                    .rename_var(&bare(&from), &bare(&to))
                    .map(nothing)
                    .map_err(said)
            }
            "axes" => Ok(self.axes()),
            "setAxes" => {
                let map = given.map()?;
                self.draft.set_axes(&map).map(nothing).map_err(said)
            }
            "detach" => {
                let path = self.find(&given.text("the use to detach")?)?;
                self.draft.detach(&path).map(nothing).map_err(said)
            }
            "scale" => self.scale(given),
            "wrap" => self.wrap(given),
            "unwrap" => self.unwrap(given),
            "align" => self.align(given),
            "spaceOut" => self.space_out(given),
            "emptySpace" => self.empty_space(given),
            "screenshot" => self.screenshot(given),
            "export" => self.export(given),
            "assets" => Ok(self.assets()),
            "readAsset" => self.read_asset(&given.text("the asset's ID")?),
            "writeAsset" => {
                let name = given.text("what to call it, such as \"dots.js\"")?;
                let text = given.text("its text")?;
                let asset = Asset::text(&name, mime_of(&name, &text), &text);
                Ok(json!(self.draft.add_asset(asset).as_str()))
            }
            "editAsset" => self.edit_asset(given),
            "addPicture" => {
                let from = given.text("a picture on disk")?;
                let asset = read_picture(&self.agent.place(&from))?;
                Ok(json!(self.draft.add_asset(asset).as_str()))
            }
            "svg" => self.svg(given),
            "picture" => self.picture(given),
            "html" => self.html(given),
            "given" => self.given(given),
            "image" => self.image(given),
            "useStyle" => self.use_style(given),
            "useLibrary" => self.use_library(given),
            "removeLibrary" => {
                let name = given.text("the library's name")?;
                let users = users(given.maybe_text().as_deref())?;
                self.draft
                    .remove_library(&name, users)
                    .map(nothing)
                    .map_err(said)
            }
            "libraries" => {
                let all = self.draft.doc().libraries().iter();
                let all = all.map(|one| (one.name.to_string(), json!(&*one.file)));
                Ok(Json::Object(all.collect()))
            }
            "renameDesign" => {
                self.draft.rename(&given.text("the design's name")?);
                Ok(Json::Null)
            }
            other => Err(format!("`{other}` can't be used here")),
        }
    }
}

#[cfg(test)]
#[path = "host_tests.rs"]
mod tests;
