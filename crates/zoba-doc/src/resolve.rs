//
//  Zoba
//  resolve.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Turns layers into nodes: variables become values, uses become the layers
//! they show, and what can't be found is written down for `check`.

use std::{
    collections::{BTreeSet, HashMap},
    fmt,
    rc::Rc,
    sync::Arc,
};

use smallvec::SmallVec;
use zoba_file::{
    AssetId, Bind, Case, Color, Effect, EffectKind, Flip, Id, Input, Inputs, Key, Kind, Layer,
    LayoutMode, Name, Pack, Paint, PaintKind, Paints, Path, Place, Real, Run, Size, Stop, Stroke,
    TextAlign, TextValue, Theme, Track, Tracks, VAlign, Value,
};

use crate::{
    Document, Part,
    expand::{UseProblem, expand},
    node::{
        Border, Column, Columns, Fill, FillKind, Fx, GradientStop, Icon, Node, Scope, Shape, Sides,
        Sizing, TextRun, TextStyle, Words,
    },
    vars::VarTable,
};

/// The paper of a sticky note that has no colour of its own.
const NOTE: Color = Color::rgb(0xFE, 0xE7, 0x9A);

/// Something a design refers to that can't be used.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Trouble {
    /// The layer or part.
    pub path: Path,
    /// What is wrong.
    pub kind: TroubleKind,
}

/// What is wrong with a reference.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TroubleKind {
    /// A variable that isn't there, or isn't the type the key takes.
    Variable {
        /// Its name.
        name: Name,
        /// The key that uses it.
        key: Key,
    },
    /// A picture, script or shader that isn't in the file.
    Asset(AssetId),
    /// A use that doesn't show what it should.
    Use(UseProblem),
}

impl fmt::Display for TroubleKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Variable { name, key } => {
                write!(f, "there is no variable `${name}` that `{key}` can follow")
            }
            Self::Asset(id) => write!(f, "`{id}` isn't in the file"),
            Self::Use(problem) => problem.fmt(f),
        }
    }
}

/// What a resolved layer was made from, so a change elsewhere is known to
/// matter to it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Used {
    /// Variables, by name.
    pub vars: BTreeSet<Name>,
    /// Components of this file, by ID.
    pub components: BTreeSet<Id>,
    /// Pictures, scripts and shaders.
    pub assets: BTreeSet<AssetId>,
    /// Whether anything came from a library.
    pub libraries: bool,
}

impl Used {
    /// Adds what something else was made from.
    pub fn add(&mut self, other: Self) {
        self.vars.extend(other.vars);
        self.components.extend(other.components);
        self.assets.extend(other.assets);
        self.libraries |= other.libraries;
    }
}

/// A full theme, and the one that layers set to get it.
type Full = (Rc<Theme>, Rc<Theme>);

/// One of the designs that parts come from.
#[derive(Debug)]
struct Source<'a> {
    doc: &'a Document,
    vars: VarTable<'a>,
    /// A copy that nodes can keep, once one needs it.
    shared: Option<Arc<Document>>,
}

impl<'a> Source<'a> {
    fn new(doc: &'a Document) -> Self {
        Self {
            doc,
            vars: VarTable::new(doc),
            shared: None,
        }
    }
}

/// Resolves layers of one design.
#[derive(Debug)]
pub struct Resolver<'a> {
    doc: &'a Document,
    sources: Vec<Source<'a>>,
    /// Full themes that have been worked out, by table and by the theme that
    /// layers set. The second `Rc` keeps the address in the key alive.
    themes: HashMap<(usize, *const Theme), Full>,
    /// What couldn't be found.
    pub troubles: Vec<Trouble>,
    /// What was used.
    pub used: Used,
    /// How many scripts drew each other to get to these layers.
    depth: usize,
}

/// What applies to one part: its variables, and the theme around it.
struct Around<'r, 'a> {
    resolver: &'r mut Resolver<'a>,
    part: &'r Part<'a>,
    set: &'r Rc<Theme>,
}

impl<'a> Resolver<'a> {
    /// A resolver for one design.
    #[must_use]
    pub fn new(doc: &'a Document) -> Self {
        Self {
            doc,
            sources: vec![Source::new(doc)],
            themes: HashMap::new(),
            troubles: Vec::new(),
            used: Used::default(),
            depth: 0,
        }
    }

    /// The same, for layers that a script drew. `depth` is how many scripts
    /// drew each other to get to them.
    #[must_use]
    pub fn for_script(doc: &'a Document, depth: usize) -> Self {
        Self {
            depth,
            ..Self::new(doc)
        }
    }

    /// Resolves a layer and everything inside it. `None` when it isn't there
    /// or is hidden.
    pub fn resolve(&mut self, id: Id) -> Option<Node> {
        let part = expand(self.doc, id)?;
        let mut around: Vec<&Theme> = self
            .doc
            .above(id)
            .filter_map(|layer| layer.theme())
            .collect();
        around.reverse();
        let set = around
            .into_iter()
            .fold(Theme::default(), |all, theme| all.with(theme));
        self.part(&part, &Rc::new(set))
    }

    /// Resolves a part that has already been expanded.
    pub fn part(&mut self, part: &Part<'a>, set: &Rc<Theme>) -> Option<Node> {
        let own = part.layer.theme().map(|theme| Rc::new(set.with(theme)));
        let set = own.as_ref().unwrap_or(set);
        for problem in &part.problems {
            self.trouble(part, TroubleKind::Use(problem.clone()));
        }
        for shown in &part.shows {
            if std::ptr::eq(shown.doc, self.doc) {
                self.used.components.insert(shown.layer.id);
                self.used
                    .components
                    .extend(shown.doc.variant_set(shown.layer).map(|set| set.id));
            } else {
                self.used.libraries = true;
            }
        }
        // One that isn't here yet may be added later.
        if let Some(of) = part
            .of
            .as_ref()
            .filter(|of| part.shows.is_empty() && of.library.is_none())
        {
            self.used.components.insert(of.id);
        }
        let mut node = Around {
            resolver: self,
            part,
            set,
        }
        .node()?;
        let holds = matches!(node.shape, Shape::Frame | Shape::Group { .. });
        if holds {
            node.children = part
                .children
                .iter()
                .filter_map(|child| self.part(child, set))
                .collect();
        }
        Some(node)
    }

    /// What one coat of paint comes to in a theme, also when it is left out.
    /// This is for showing the paint by itself, so nothing that is wrong with
    /// it is written down.
    pub fn paint(&mut self, paint: &Paint, theme: &Theme) -> Option<Fill> {
        let id = self.doc.id();
        let part = Part {
            path: id.into(),
            layer: Arc::new(Layer::new(id, Path::from(id), Kind::Rect)),
            of: None,
            shows: SmallVec::new(),
            doc: self.doc,
            outer: Vec::new(),
            children: Vec::new(),
            problems: Vec::new(),
        };
        let known = self.troubles.len();
        let mut around = Around {
            resolver: self,
            part: &part,
            set: &Rc::new(theme.clone()),
        };
        let fill = around.paint(
            Key::Fill,
            &Paint {
                hidden: false.into(),
                ..paint.clone()
            },
        );
        self.troubles.truncate(known);
        fill
    }

    /// The value of a variable for the file itself, outside any theme.
    #[must_use]
    pub fn table(&self) -> &VarTable<'a> {
        &self.sources[0].vars
    }

    fn trouble(&mut self, part: &Part<'_>, kind: TroubleKind) {
        self.troubles.push(Trouble {
            path: part.path.clone(),
            kind,
        });
    }

    fn source_for(&mut self, doc: &'a Document) -> usize {
        if let Some(index) = self
            .sources
            .iter()
            .position(|source| std::ptr::eq(source.doc, doc))
        {
            return index;
        }
        self.sources.push(Source::new(doc));
        self.sources.len() - 1
    }

    fn theme(&mut self, source: usize, set: &Rc<Theme>) -> Rc<Theme> {
        let key = (source, Rc::as_ptr(set));
        let sources = &self.sources;
        let entry = self
            .themes
            .entry(key)
            .or_insert_with(|| (Rc::new(sources[source].vars.theme(set)), Rc::clone(set)));
        Rc::clone(&entry.0)
    }

    /// A copy of a design that nodes can keep.
    fn shared(&mut self, doc: &'a Document) -> Arc<Document> {
        let source = self.source_for(doc);
        let shared = self.sources[source]
            .shared
            .get_or_insert_with(|| Arc::new(doc.clone()));
        Arc::clone(shared)
    }
}

impl<'a> Around<'_, 'a> {
    /// Whether something in the theme around it is `dark`, as `key`'s value
    /// sees it.
    fn is_dark(&mut self, key: Key) -> bool {
        let source = self.resolver.source_for(self.part.doc_for(key));
        let theme = self.resolver.theme(source, self.set);
        let mut values = theme.0.values();
        values.any(|value| value.eq_ignore_ascii_case("dark"))
    }

    /// Looks something up in the variables that `key`'s value follows.
    fn look_up<T>(
        &mut self,
        key: Key,
        name: Option<&Name>,
        get: impl FnOnce(&VarTable<'a>, &Theme) -> Option<T>,
    ) -> Option<T> {
        let doc = self.part.doc_for(key);
        let source = self.resolver.source_for(doc);
        let theme = self.resolver.theme(source, self.set);
        let found = get(&self.resolver.sources[source].vars, &theme);
        if let Some(name) = name {
            self.resolver.used.vars.insert(name.clone());
            if name.contains(':') {
                self.resolver.used.libraries = true;
            }
            if found.is_none() {
                self.resolver.trouble(
                    self.part,
                    TroubleKind::Variable {
                        name: name.clone(),
                        key,
                    },
                );
            }
        }
        found
    }

    fn number(&mut self, key: Key, bind: &Bind<Real>) -> f64 {
        match bind {
            Bind::Is(number) => number.get(),
            Bind::Var(name) => self
                .look_up(key, Some(name), |table, theme| table.number(bind, theme))
                .unwrap_or(0.0),
        }
    }

    #[expect(clippy::cast_possible_truncation, reason = "drawing works in f32")]
    fn number32(&mut self, key: Key, bind: &Bind<Real>) -> f32 {
        self.number(key, bind) as f32
    }

    /// An opacity. A variable that can't be found leaves things visible.
    #[expect(clippy::cast_possible_truncation, reason = "drawing works in f32")]
    fn opacity(&mut self, key: Key, bind: &Bind<Real>) -> f32 {
        let found = match bind {
            Bind::Is(number) => Some(number.get()),
            Bind::Var(name) => {
                self.look_up(key, Some(name), |table, theme| table.number(bind, theme))
            }
        };
        found.unwrap_or(1.0).clamp(0.0, 1.0) as f32
    }

    fn toggle(&mut self, key: Key, bind: &Bind<bool>) -> bool {
        match bind {
            Bind::Is(on) => *on,
            Bind::Var(name) => self
                .look_up(key, Some(name), |table, theme| table.toggle(bind, theme))
                .unwrap_or(false),
        }
    }

    fn color(&mut self, key: Key, bind: &Bind<Color>) -> Color {
        match bind {
            Bind::Is(color) => *color,
            Bind::Var(name) => self
                .look_up(key, Some(name), |table, theme| table.color(bind, theme))
                .unwrap_or(Color::BLACK),
        }
    }

    fn name(&mut self, key: Key, bind: &Bind<Arc<str>>) -> Option<Arc<str>> {
        match bind {
            Bind::Is(name) => Some(Arc::clone(name)),
            Bind::Var(name) => {
                self.look_up(key, Some(name), |table, theme| table.words(name, theme))
            }
        }
    }

    fn words(&mut self, key: Key, text: &TextValue) -> Arc<str> {
        match text {
            TextValue::Is(words) => Arc::clone(words),
            TextValue::Var(name) => self
                .look_up(key, Some(name), |table, theme| table.words(name, theme))
                .unwrap_or_else(|| "".into()),
        }
    }

    fn asset(&mut self, key: Key, id: &AssetId) -> Option<Arc<zoba_file::Asset>> {
        self.resolver.used.assets.insert(id.clone());
        let found = self.part.doc_for(key).asset(id).cloned();
        if found.is_none() {
            self.resolver
                .trouble(self.part, TroubleKind::Asset(id.clone()));
        }
        found
    }

    fn sizing(&mut self, key: Key, size: &Size) -> Sizing {
        match size {
            Size::Hug => Sizing::Hug,
            Size::Fill => Sizing::Fill,
            Size::Is(bind) => Sizing::Is(self.number(key, bind).max(0.0)),
        }
    }

    fn stops(&mut self, key: Key, stops: &[Stop]) -> Vec<GradientStop> {
        stops
            .iter()
            .map(|stop| GradientStop {
                color: self.color(key, &stop.color),
                at: self.opacity(key, &stop.at),
            })
            .collect()
    }

    /// The inputs of a script or shader, with variables replaced.
    fn inputs(&mut self, key: Key, inputs: &Inputs) -> Arc<Inputs> {
        let mut plain = inputs.clone();
        for input in plain.values_mut() {
            if let Input::Var(name) = &*input {
                let name = name.clone();
                let found = self.look_up(key, Some(&name), |table, theme| {
                    match table.value(&name, theme)? {
                        zoba_file::VarValue::Color(Bind::Is(color)) => {
                            Some(Input::Text(color.to_string().into()))
                        }
                        zoba_file::VarValue::Number(Bind::Is(number)) => {
                            Some(Input::Number(*number))
                        }
                        zoba_file::VarValue::Text(TextValue::Is(words)) => {
                            Some(Input::Text(words.clone()))
                        }
                        zoba_file::VarValue::Toggle(Bind::Is(on)) => Some(Input::Toggle(*on)),
                        _ => None,
                    }
                });
                *input = found.unwrap_or(Input::Number(Real::ZERO));
            }
        }
        plain.into()
    }

    /// The pictures that inputs name. Whether an input is a picture is up to
    /// the shader, so what isn't one is left alone.
    fn pictures(&mut self, key: Key, inputs: &Inputs) -> Arc<[Arc<zoba_file::Asset>]> {
        let doc = self.part.doc_for(key);
        let found: Arc<[_]> = inputs
            .values()
            .filter_map(|input| match input {
                Input::Text(words) => doc.asset(&words.parse().ok()?).cloned(),
                _ => None,
            })
            .collect();
        let ids = found.iter().map(|asset| asset.id.clone());
        self.resolver.used.assets.extend(ids);
        found
    }

    fn paint(&mut self, key: Key, paint: &Paint) -> Option<Fill> {
        if self.toggle(key, &paint.hidden) {
            return None;
        }
        let pair = |point: &[Real; 2]| [point[0].to_f32(), point[1].to_f32()];
        let kind = match &paint.kind {
            PaintKind::Solid(color) => FillKind::Solid(self.color(key, color)),
            PaintKind::Linear {
                from,
                to,
                stretch,
                stops,
            } => FillKind::Linear {
                from: pair(from),
                to: pair(to),
                stretch: *stretch,
                stops: self.stops(key, stops),
            },
            PaintKind::Radial {
                at,
                size,
                angle,
                stretch,
                stops,
            } => FillKind::Radial {
                at: pair(at),
                size: pair(size),
                angle: angle.to_f32(),
                stretch: *stretch,
                stops: self.stops(key, stops),
            },
            PaintKind::Angular {
                at,
                size,
                angle,
                stretch,
                stops,
            } => FillKind::Angular {
                at: pair(at),
                size: size.as_ref().map(pair),
                angle: angle.to_f32(),
                stretch: *stretch,
                stops: self.stops(key, stops),
            },
            PaintKind::Mesh {
                columns,
                rows,
                colors,
                points,
            } => FillKind::Mesh {
                columns: *columns,
                rows: *rows,
                colors: colors.iter().map(|color| self.color(key, color)).collect(),
                points: points.clone(),
            },
            PaintKind::Image { asset, fit, crop } => match self.asset(key, asset) {
                Some(asset) => FillKind::Image {
                    asset,
                    fit: *fit,
                    crop: crop.map(Real::to_f32),
                },
                None => FillKind::Missing(asset.clone()),
            },
            PaintKind::Shader { asset, inputs } => match self.asset(key, asset) {
                Some(asset) => FillKind::Shader {
                    asset,
                    inputs: self.inputs(key, inputs),
                    pictures: self.pictures(key, inputs),
                },
                None => FillKind::Missing(asset.clone()),
            },
        };
        Some(Fill {
            kind,
            opacity: self.opacity(key, &paint.opacity),
            blend: paint.blend,
        })
    }

    fn paints(&mut self, key: Key, paints: &Paints) -> Vec<Fill> {
        paints
            .0
            .iter()
            .filter_map(|paint| self.paint(key, paint))
            .collect()
    }

    fn sides(&mut self, key: Key, edges: &zoba_file::Edges) -> Sides {
        Sides {
            top: self.number(key, &edges.top),
            right: self.number(key, &edges.right),
            bottom: self.number(key, &edges.bottom),
            left: self.number(key, &edges.left),
        }
    }

    fn border(&mut self, stroke: &Stroke) -> Option<Border> {
        let width = self.sides(Key::Stroke, &stroke.width);
        let fills = self.paints(Key::Stroke, &stroke.paint);
        (width.most() > 0.0 && !fills.is_empty()).then(|| Border {
            fills,
            width,
            align: stroke.align,
            cap: stroke.cap,
            join: stroke.join,
            dash: stroke.dash.iter().map(|length| length.to_f32()).collect(),
        })
    }

    fn effect(&mut self, effect: &Effect) -> Option<Fx> {
        const KEY: Key = Key::Effects;
        if self.toggle(KEY, &effect.hidden) {
            return None;
        }
        Some(match &effect.kind {
            EffectKind::Shadow {
                x,
                y,
                blur,
                spread,
                color,
                inner,
                blend,
            } => Fx::Shadow {
                x: self.number32(KEY, x),
                y: self.number32(KEY, y),
                blur: self.number32(KEY, blur).max(0.0),
                spread: self.number32(KEY, spread),
                color: self.color(KEY, color),
                inner: *inner,
                blend: *blend,
            },
            EffectKind::Blur { radius } => Fx::Blur(self.number32(KEY, radius).max(0.0)),
            EffectKind::BackdropBlur { radius } => {
                Fx::BackdropBlur(self.number32(KEY, radius).max(0.0))
            }
            EffectKind::Glass {
                refraction,
                depth,
                blur,
                tint,
            } => Fx::Glass {
                refraction: self.number32(KEY, refraction),
                depth: self.number32(KEY, depth).max(0.0),
                blur: self.number32(KEY, blur).max(0.0),
                tint: self.color(KEY, tint),
            },
            EffectKind::Shader { asset, inputs } => Fx::Shader {
                asset: self.asset(KEY, asset)?,
                inputs: self.inputs(KEY, inputs),
                pictures: self.pictures(KEY, inputs),
            },
        })
    }

    /// Reads the layer's keys once, each into its place on the node.
    fn node(&mut self) -> Option<Node> {
        let part = self.part;
        let layer = &part.layer;
        if let Some(Value::Toggle(hidden)) = layer.get(Key::Hidden)
            && self.toggle(Key::Hidden, hidden)
        {
            return None;
        }
        let mut node = Node::new(part.path.clone(), layer.name(), Shape::Frame);
        node.of.clone_from(&part.of);
        for (key, value) in layer.props().iter() {
            match (key, value) {
                (Key::X, Value::Number(x)) => node.x = self.number(key, x),
                (Key::Y, Value::Number(y)) => node.y = self.number(key, y),
                (Key::W, Value::Size(size)) => node.w = self.sizing(key, size),
                (Key::H, Value::Size(size)) => node.h = self.sizing(key, size),
                (Key::MinW, Value::Number(least)) => {
                    node.w_limits.0 = self.number(key, least).max(0.0);
                }
                (Key::MaxW, Value::Number(most)) => {
                    node.w_limits.1 = self.number(key, most).max(0.0);
                }
                (Key::MinH, Value::Number(least)) => {
                    node.h_limits.0 = self.number(key, least).max(0.0);
                }
                (Key::MaxH, Value::Number(most)) => {
                    node.h_limits.1 = self.number(key, most).max(0.0);
                }
                (Key::Rotate, Value::Number(degrees)) => {
                    node.rotate = self.number(key, degrees) % 360.0;
                }
                (Key::Flip, Value::Flip(flip)) => {
                    node.flip = Some(*flip).filter(|flip| *flip != Flip::None);
                }
                (Key::Place, Value::Place(place)) => node.free = *place == Place::Free,
                (Key::Pin, Value::Pin(pin)) => node.pin = *pin,
                (Key::Span, Value::Numbers(span)) => node.span = cells(span),
                (Key::Opacity, Value::Number(opacity)) => node.opacity = self.opacity(key, opacity),
                (Key::Blend, Value::Blend(blend)) => node.blend = *blend,
                (Key::Mask, Value::Toggle(on)) => node.mask = self.toggle(key, on),
                (Key::Clip, Value::Toggle(on)) => node.clip = self.toggle(key, on),
                (Key::Locked, Value::Toggle(on)) => node.locked = self.toggle(key, on),
                (Key::Fill, Value::Paints(paints)) => node.fills = self.paints(key, paints).into(),
                (Key::Stroke, Value::Strokes(strokes)) => {
                    node.borders = strokes
                        .iter()
                        .filter_map(|stroke| self.border(stroke))
                        .collect();
                }
                (Key::Effects, Value::Effects(effects)) => {
                    node.effects = effects
                        .iter()
                        .filter_map(|effect| self.effect(effect))
                        .collect();
                }
                (Key::Radius, Value::Corners(corners)) => {
                    node.radius = [
                        &corners.top_left,
                        &corners.top_right,
                        &corners.bottom_right,
                        &corners.bottom_left,
                    ]
                    .map(|radius| self.number32(key, radius).max(0.0));
                }
                (Key::Layout, Value::Layout(mode)) => node.layout.mode = *mode,
                (Key::Gap, Value::Gap(gap)) => {
                    node.layout.row_gap = self.number(key, &gap.row);
                    node.layout.column_gap = self.number(key, &gap.column);
                    node.layout.has_gap = true;
                }
                (Key::Padding, Value::Edges(edges)) => node.layout.padding = self.sides(key, edges),
                (Key::Justify, Value::Justify(justify)) => node.layout.justify = *justify,
                (Key::Align, Value::Align(align)) => node.layout.align = *align,
                (Key::Wrap, Value::Toggle(on)) => node.layout.wrap = self.toggle(key, on),
                (Key::Columns, Value::Tracks(tracks)) => node.layout.columns = self.columns(tracks),
                _ => {}
            }
        }
        node.shape = self.shape(&mut node);
        Some(node)
    }

    fn columns(&mut self, tracks: &Tracks) -> Columns {
        Columns(match tracks {
            Tracks::Count(count) => vec![Column::Share(1.0); usize::from(*count)],
            Tracks::List(tracks) => tracks
                .iter()
                .map(|track| match track {
                    Track::Share(share) => Column::Share(share.get()),
                    Track::Is(width) => Column::Is(self.number(Key::Columns, width).max(0.0)),
                    Track::Hug => Column::Hug,
                })
                .collect(),
        })
    }

    fn shape(&mut self, node: &mut Node) -> Shape {
        let part = self.part;
        let layer = &part.layer;
        let literal = |key: Key| match layer.get(key) {
            Some(Value::Words(words)) => Arc::clone(words),
            _ => "".into(),
        };
        match &layer.kind {
            Kind::Frame => Shape::Frame,
            Kind::Group => {
                // A group is as big as what is in it, wherever it is.
                (node.w, node.h, node.layout.mode) = (Sizing::Hug, Sizing::Hug, LayoutMode::Free);
                Shape::Group {
                    combine: match layer.get(Key::Combine) {
                        Some(Value::Combine(combine)) => Some(*combine),
                        _ => None,
                    },
                }
            }
            Kind::Rect => Shape::Rect,
            Kind::Ellipse => {
                let (start, sweep) = match layer.get(Key::Arc) {
                    Some(Value::Numbers(arc)) if arc.len() == 2 => {
                        (arc[0].to_f32(), arc[1].to_f32())
                    }
                    _ => (0.0, 360.0),
                };
                Shape::Ellipse {
                    start,
                    sweep,
                    hole: self.number_at(Key::Hole).unwrap_or(0.0).clamp(0.0, 1.0),
                }
            }
            Kind::Polygon => {
                #[expect(
                    clippy::cast_possible_truncation,
                    clippy::cast_sign_loss,
                    reason = "clamped first"
                )]
                let sides = self
                    .number_at(Key::Sides)
                    .unwrap_or(3.0)
                    .round()
                    .clamp(3.0, 100.0) as u32;
                Shape::Polygon { sides }
            }
            Kind::Path => Shape::Path {
                data: literal(Key::Data),
                view: match layer.get(Key::Box) {
                    Some(Value::Numbers(view)) if view.len() == 4 => {
                        Some([0, 1, 2, 3].map(|side| view[side].to_f32()))
                    }
                    _ => None,
                },
                rule: match layer.get(Key::Rule) {
                    Some(Value::Rule(rule)) => *rule,
                    _ => zoba_file::FillRule::Nonzero,
                },
            },
            Kind::Text => Shape::Text(self.text(node)),
            Kind::Icon => {
                filled(node, layer, Color::BLACK);
                Shape::Icon(Icon {
                    pack: match layer.get(Key::Pack) {
                        Some(Value::Pack(pack)) => *pack,
                        _ => Pack::Lucide,
                    },
                    name: match layer.get(Key::Icon) {
                        Some(Value::Name(name)) => {
                            self.name(Key::Icon, name).unwrap_or_else(|| "".into())
                        }
                        _ => "".into(),
                    },
                    weight: self.number_at(Key::Weight).unwrap_or(400.0),
                })
            }
            Kind::Script => Shape::Script {
                asset: match layer.get(Key::Asset) {
                    Some(Value::Asset(asset)) => self.asset(Key::Asset, asset),
                    _ => None,
                },
                inputs: match layer.get(Key::Inputs) {
                    Some(Value::Inputs(inputs)) => self.inputs(Key::Inputs, inputs),
                    _ => Arc::default(),
                },
                seed: layer.id,
                scope: Arc::new(Scope {
                    doc: self.resolver.shared(self.part.doc_for(Key::Asset)),
                    theme: (**self.set).clone(),
                    depth: self.resolver.depth,
                }),
            },
            Kind::Web => Shape::Web {
                url: literal(Key::Url),
                device: match layer.get(Key::Device) {
                    Some(Value::Device(device)) => *device,
                    _ => zoba_file::Device::Desktop,
                },
                zoom: self.number_at(Key::Zoom).unwrap_or(1.0).clamp(0.1, 10.0),
                scroll: match layer.get(Key::Scroll) {
                    Some(Value::Numbers(at)) if at.len() == 2 => [at[0].to_f32(), at[1].to_f32()],
                    _ => [0.0; 2],
                },
                is_dark: self.is_dark(Key::Url),
            },
            Kind::Note => {
                filled(node, layer, NOTE);
                Shape::Note {
                    text: match layer.get(Key::Text) {
                        Some(Value::Text(text)) => self.words(Key::Text, text),
                        _ => "".into(),
                    },
                }
            }
            Kind::Use => Shape::Missing("its component isn't here".into()),
            Kind::Other(kind) => {
                Shape::Missing(format!("this version of Zoba doesn't know `{kind}`").into())
            }
        }
    }

    fn number_at(&mut self, key: Key) -> Option<f32> {
        match self.part.layer.get(key) {
            Some(Value::Number(bind)) => Some(self.number32(key, bind)),
            _ => None,
        }
    }

    fn text(&mut self, node: &mut Node) -> Words {
        filled(node, &self.part.layer, Color::BLACK);
        let layer = &self.part.layer;
        let mut style = TextStyle {
            fills: Arc::clone(&node.fills),
            ..TextStyle::default()
        };
        let mut case = None;
        for (key, value) in layer.props().iter().filter(|(key, _)| *key != Key::Fill) {
            self.style(&mut style, &mut case, key, value);
        }
        let style = Arc::new(style);
        let runs = match (layer.get(Key::Runs), layer.get(Key::Text)) {
            (Some(Value::Runs(runs)), _) => {
                runs.iter().map(|run| self.run(run, &style, case)).collect()
            }
            (_, Some(Value::Text(text))) => vec![TextRun {
                text: in_case(&self.words(Key::Text, text), case),
                style,
            }],
            _ => vec![TextRun {
                text: "".into(),
                style,
            }],
        };
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "clamped first"
        )]
        let lines = self
            .number_at(Key::Lines)
            .map(|lines| lines.round().clamp(1.0, 10_000.0) as usize);
        let layer = &self.part.layer;
        Words {
            runs,
            align: match layer.get(Key::TextAlign) {
                Some(Value::TextAlign(align)) => *align,
                _ => TextAlign::Left,
            },
            v_align: match layer.get(Key::VAlign) {
                Some(Value::VAlign(align)) => *align,
                _ => VAlign::Top,
            },
            lines,
        }
    }

    fn run(&mut self, run: &Run, base: &Arc<TextStyle>, case: Option<Case>) -> TextRun {
        if run.style.is_empty() {
            return TextRun {
                text: in_case(&run.text, case),
                style: Arc::clone(base),
            };
        }
        let mut style = (**base).clone();
        let mut case = case;
        for (key, value) in run.style.iter() {
            self.style(&mut style, &mut case, key, value);
        }
        TextRun {
            text: in_case(&run.text, case),
            style: style.into(),
        }
    }

    fn style(&mut self, style: &mut TextStyle, case: &mut Option<Case>, key: Key, value: &Value) {
        match (key, value) {
            (Key::Font, Value::Name(font)) => {
                if let Some(font) = self.name(key, font) {
                    style.font = font;
                }
            }
            (Key::FontSize, Value::Number(size)) => {
                style.size = self.number32(key, size).clamp(0.1, 10_000.0);
            }
            (Key::Weight, Value::Number(weight)) => {
                style.weight = self.number32(key, weight).clamp(1.0, 1000.0);
            }
            (Key::Italic, Value::Toggle(on)) => style.italic = self.toggle(key, on),
            (Key::LineHeight, Value::Number(height)) => {
                style.line_height = Some(self.number32(key, height)).filter(|height| *height > 0.0);
            }
            (Key::Tracking, Value::Number(tracking)) => {
                style.tracking = self.number32(key, tracking);
            }
            (Key::Raise, Value::Number(raise)) => {
                style.raise = self.number32(key, raise).clamp(-10_000.0, 10_000.0);
            }
            (Key::Underline, Value::Toggle(on)) => style.underline = self.toggle(key, on),
            (Key::Strike, Value::Toggle(on)) => style.strike = self.toggle(key, on),
            (Key::Link, Value::Words(link)) => style.link = Some(Arc::clone(link)),
            (Key::Features, Value::Features(features)) => style.features = Arc::clone(features),
            (Key::Axes, Value::FontAxes(axes)) => style.axes = Arc::clone(axes),
            (Key::Case, Value::Case(value)) => *case = Some(*value),
            (Key::Fill, Value::Paints(paints)) => style.fills = self.paints(key, paints).into(),
            _ => {}
        }
    }
}

/// Gives a layer that says nothing about its fill the one such layers have, so
/// a forgotten one still shows. One that is there but hidden stays hidden.
fn filled(node: &mut Node, layer: &zoba_file::Layer, color: Color) {
    if layer.get(Key::Fill).is_none() {
        node.fills = Arc::from([Fill::from(color)]);
    }
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "whole and from 1 to 200"
)]
fn cells(span: &[Real]) -> (usize, usize) {
    let cell = |at: usize| {
        span.get(at)
            .map_or(1, |count| count.get().max(1.0) as usize)
    };
    (cell(0), cell(1))
}

fn in_case(words: &Arc<str>, case: Option<Case>) -> Arc<str> {
    match case {
        None => Arc::clone(words),
        Some(Case::Upper) => words.to_uppercase().into(),
        Some(Case::Lower) => words.to_lowercase().into(),
        Some(Case::Title) => {
            let mut starts = true;
            let mut titled = String::with_capacity(words.len());
            for letter in words.chars() {
                if starts && letter.is_alphanumeric() {
                    titled.extend(letter.to_uppercase());
                } else {
                    titled.push(letter);
                }
                starts = !(letter.is_alphanumeric() || letter == '\'' || letter == '’');
            }
            titled.into()
        }
    }
}

#[cfg(test)]
#[path = "resolve_tests.rs"]
mod tests;
