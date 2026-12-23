//
//  Zoba
//  build.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Puts the new files together, layer by layer.
//!
//! What a use changes is written as what differs from its component. Several
//! of Pen's keys can feed one of Zoba's, such as a border's width and colour,
//! so both the part and the changed part are converted and then compared.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value as Json;
use zoba_doc::UNSHARED;
use zoba_file::{
    AssetId, File, Id, JsonMap, Key, Kind, Layer, Library, Overrides, Page, PageLines, Path, Props,
    Ref, Refs, Value,
};

use crate::{
    Fetch, Report,
    assets::Assets,
    convert::{Convert, Converted, kind, plain},
    ids::zoba_id,
    read::Change,
    turned::Waiting,
    vars::Derived,
    world::{Raw, Spot, World},
};

pub(crate) struct Builder<'a> {
    world: &'a World,
    /// What each file needs with it.
    assets: Vec<Assets<'a>>,
    derived: Derived,
    report: &'a mut Report,
    waiting: Vec<Waiting>,
    /// The layers of the page being written.
    layers: Vec<Layer>,
}

/// Nodes that go inside a part of a use, or in its place.
struct Given {
    spots: Vec<Spot>,
    parent: Path,
    replaces: Option<Path>,
    in_layout: bool,
}

impl<'a> Builder<'a> {
    pub fn new(world: &'a World, files: &'a dyn Fetch, report: &'a mut Report) -> Self {
        Self {
            world,
            assets: world.sources.iter().map(|_| Assets::new(files)).collect(),
            derived: Derived::default(),
            report,
            waiting: Vec::new(),
            layers: Vec::new(),
        }
    }

    pub fn into_waiting(self) -> Vec<Waiting> {
        self.waiting
    }

    /// Every file, with where it goes. The design itself is first.
    pub fn files(&mut self, name: &str) -> Vec<(String, File)> {
        let world = self.world;
        let pages: Vec<Vec<PageLines>> = (0..world.sources.len())
            .map(|file| self.pages(file))
            .collect();
        let vars = world.vars(&mut self.derived, self.report);
        let assets: Vec<_> = self.assets.drain(..).map(Assets::into_all).collect();
        let mut made = Vec::with_capacity(pages.len());
        for (file, ((pages, vars), assets)) in pages.into_iter().zip(vars).zip(assets).enumerate() {
            let source = &world.sources[file];
            let to = to_zob(&source.from);
            let name = if file == 0 {
                name
            } else {
                let last = to.rsplit('/').next().unwrap_or(&to);
                last.split('.').next().unwrap_or(last)
            };
            let first = pages
                .first()
                .map_or_else(|| zoba_id(""), |page| page.page.id);
            let mut new = File::new(Id::from_hash(&format!("{name}/{first}")), name, first);
            new.libraries = source
                .libraries
                .iter()
                .map(|link| Library {
                    name: link.name.as_str().into(),
                    file: to_zob(&link.path).into(),
                    extra: None,
                })
                .collect();
            new.axes = world.axes(file);
            new.vars = vars;
            let used = used(&pages);
            new.assets = assets;
            new.assets.retain(|asset| used.contains(&asset.id));
            new.pages = pages;
            made.push((to, new));
        }
        made
    }

    fn pages(&mut self, file: usize) -> Vec<PageLines> {
        let source = &self.world.sources[file];
        let mut pages = Vec::new();
        for (index, page) in source.pen.pages.iter().enumerate() {
            let id = source.ids.page(index);
            for at in &page.children {
                self.node(Spot { file, at: *at }, id.into(), None, false);
            }
            pages.push(PageLines {
                page: Page::new(id, &page.name),
                layers: std::mem::take(&mut self.layers),
                comments: Vec::new(),
            });
        }
        pages
    }

    fn id(&self, spot: Spot) -> Id {
        self.world.sources[spot.file].ids.node(spot.at)
    }

    /// Writes a node and everything in it.
    fn node(&mut self, spot: Spot, parent: Path, replaces: Option<Path>, in_layout: bool) {
        let world = self.world;
        let id = self.id(spot);
        let mut raw = world.raw(spot);
        raw.in_layout = in_layout;
        let name = raw.text("name").unwrap_or(&world.node(spot).id).to_owned();
        let Some(kind) = kind(&raw.kind) else {
            let what = format!("Zoba has nothing like a `{}`, so it was left out", raw.kind);
            self.report.note(what, &name);
            return;
        };
        let drawn = world.drawn(&raw);
        let made = self.convert(&drawn, &name);
        if let Some(turned) = made.turned {
            self.waiting.push(Waiting {
                file: spot.file,
                layer: id,
                turned,
            });
        }
        let mut layer = Layer::new(id, parent, kind);
        let mut given = Vec::new();
        if layer.kind == Kind::Use {
            given = self.put_use(&mut layer, spot, &raw, &made, &name);
        } else {
            for (key, value) in made.props.iter() {
                layer.set(key, value.clone());
            }
        }
        if let Some(part) = replaces {
            layer.set(Key::Replaces, Value::Path(part));
        }
        self.layers.push(layer);
        given.insert(
            0,
            Given {
                spots: raw.children,
                parent: id.into(),
                replaces: None,
                in_layout: drawn.lays_out(),
            },
        );
        for given in given {
            for spot in given.spots {
                self.node(
                    spot,
                    given.parent.clone(),
                    given.replaces.clone(),
                    given.in_layout,
                );
            }
        }
    }

    fn convert(&mut self, drawn: &Raw, name: &str) -> Converted {
        Convert {
            world: self.world,
            assets: &mut self.assets[drawn.file],
            derived: &mut self.derived,
            report: self.report,
        }
        .node(drawn, name)
    }

    /// Converts something only to compare with it, so nothing it would say
    /// matters.
    fn quietly(&mut self, raw: &Raw) -> Props {
        let mut report = Report::default();
        Convert {
            world: self.world,
            assets: &mut self.assets[raw.file],
            derived: &mut self.derived,
            report: &mut report,
        }
        .node(&self.world.drawn(raw), "")
        .props
    }

    /// Says what a use shows and changes. Gives back what goes inside it.
    fn put_use(
        &mut self,
        layer: &mut Layer,
        spot: Spot,
        raw: &Raw,
        made: &Converted,
        name: &str,
    ) -> Vec<Given> {
        let world = self.world;
        let mut bare = raw.clone();
        bare.keys.retain(|key, _| key == "ref" || key == "variant");
        bare.children.clear();
        let mut base = self.quietly(&bare);
        for key in UNSHARED {
            base.remove(*key);
        }
        for (key, value) in changes(&base, &made.props, &raw.keys).iter() {
            layer.set(key, value.clone());
        }
        let changed = &world.node(spot).changes;
        self.unsettled(&world.drawn(&bare), &world.drawn(raw), changed, name);
        self.point(raw, name, |key, value| layer.set(key, value));

        let mut all: BTreeMap<Path, Props> = BTreeMap::new();
        let mut given = Vec::new();
        let root = world.shown(raw).map(|root| &world.node(root).id);
        for change in changed {
            if change.path.len() == 1 && change.path.last() == root {
                continue;
            }
            let Some(found) = world.part(raw, &change.path) else {
                self.report.note(
                    "It changes a part its component doesn't have, which does nothing",
                    name,
                );
                continue;
            };
            let part = self.path(&found.path);
            let here = Path::from(layer.id).join_all(&part);
            let spots = |all: &[usize]| {
                let file = spot.file;
                all.iter().map(|at| Spot { file, at: *at }).collect()
            };
            if let Some(instead) = change.instead {
                given.push(Given {
                    spots: spots(&[instead]),
                    parent: layer.id.into(),
                    replaces: Some(here),
                    in_layout: found.raw.in_layout,
                });
                continue;
            }
            let mut now = found.raw.clone();
            World::apply(&mut now, change, spot.file);
            // Another component or variant brings its own look with it.
            let mut before = found.raw.clone();
            for key in ["ref", "variant"] {
                if let Some(json) = change.keys.get(key) {
                    before.keys.insert(key.to_owned(), json.clone());
                }
            }
            let before = self.quietly(&before);
            let drawn = world.drawn(&now);
            let after = self.convert(&drawn, name);
            self.unsettled(&found.raw, &drawn, changed, name);
            if after.turned.is_some() {
                self.report.note(
                    "A part of it is turned, and may be a little out of place",
                    name,
                );
            }
            let mut props = changes(&before, &after.props, &change.keys);
            if now.kind == "ref" {
                let mut changed = now.clone();
                changed.keys.retain(|key, _| change.keys.contains_key(key));
                self.point(&changed, name, |key, value| props.set(key, value));
            }
            match &change.children {
                None => {}
                // A part with nothing in it shows what the component has
                // there, so that has to be hidden.
                Some(children) if children.is_empty() => {
                    for child in &found.raw.children {
                        let mut path = found.path.clone();
                        path.pop();
                        path.push(*child);
                        let hidden = Value::Toggle(true.into());
                        let child = all.entry(self.path(&path)).or_default();
                        child.set(Key::Hidden, hidden);
                    }
                }
                Some(children) => given.push(Given {
                    spots: spots(children),
                    parent: here,
                    replaces: None,
                    in_layout: drawn.lays_out(),
                }),
            }
            if !props.is_empty() {
                all.entry(part).or_default().extend(&props);
            }
        }
        if !all.is_empty() {
            layer.set(Key::Override, Value::Overrides(Overrides(all).into()));
        }
        given
    }

    /// Says so when a use turns a layout on or off around children that ask
    /// something of it. What they do then depends on more than the use.
    fn unsettled(&mut self, before: &Raw, after: &Raw, changed: &[Change], name: &str) {
        let world = self.world;
        let is_changed = before.holds() && before.lays_out() != after.lays_out();
        if !is_changed || after.children != before.children {
            return;
        }
        // What fills it, or stands apart from it, asks for a layout.
        let asks = |keys: &JsonMap| {
            ["width", "height", "layoutPosition"].iter().any(|key| {
                let word = keys.get(*key).and_then(Json::as_str);
                word.is_some_and(|word| word == "absolute" || word.starts_with("fill_container"))
            })
        };
        let mut children = after.children.iter();
        if children.any(|child| asks(&world.drawn(&world.raw(*child)).keys))
            || changed.iter().any(|change| asks(&change.keys))
        {
            self.report.note(
                "It turns a layout on or off, so what is in it may be placed differently",
                name,
            );
        }
    }

    /// The way to a part, in Zoba's IDs.
    fn path(&self, path: &[Spot]) -> Path {
        let mut ids = path.iter().map(|spot| self.id(*spot));
        let first = ids.next().unwrap_or_else(|| zoba_id(""));
        ids.fold(first.into(), |path, id| path.join(id))
    }

    /// Says which component a use shows, and which variant of it.
    fn point(&mut self, raw: &Raw, name: &str, mut set: impl FnMut(Key, Value)) {
        if let Some(of) = raw.text("ref") {
            let found = self.world.find(raw.file, of);
            if found.is_none() && self.world.is_whole {
                self.report
                    .note(format!("Its component, `{of}`, isn't in the file"), name);
            }
            let id = found.map_or_else(
                || zoba_id(of.rsplit(':').next().unwrap_or(of)),
                |spot| self.id(spot),
            );
            let library = of.split_once(':').map(|(library, _)| library.into());
            set(Key::Of, Value::Ref(Ref { library, id }.into()));
        }
        if let Some(variant) = raw.keys.get("variant")
            && let Ok(variant) = Key::Variant.read(variant)
        {
            set(Key::Variant, variant);
        }
    }
}

/// What has to be said for `before` to become `after`. `said` is what Pen
/// said, which is kept even where it changes nothing: later changes to the
/// component must not show through it.
fn changes(before: &Props, after: &Props, said: &JsonMap) -> Props {
    let said: BTreeSet<Key> = said.keys().flat_map(|key| feeds(key)).copied().collect();
    let mut changes: Props = after
        .iter()
        .filter(|(key, value)| said.contains(key) || before.get(*key) != Some(*value))
        .map(|(key, value)| (key, value.clone()))
        .collect();
    for (key, _) in before.iter().filter(|(key, _)| after.get(*key).is_none()) {
        if let Some(plain) = plain(key) {
            changes.set(key, plain);
        }
    }
    changes
}

/// The keys of Zoba's that one of Pen's has a part in.
fn feeds(key: &str) -> &'static [Key] {
    match key {
        "name" => &[Key::Name],
        "context" => &[Key::About],
        "theme" => &[Key::Theme],
        "enabled" => &[Key::Hidden],
        "opacity" => &[Key::Opacity],
        "effect" => &[Key::Effects],
        "rotation" => &[Key::Rotate],
        "flipX" | "flipY" => &[Key::Flip],
        "width" => &[Key::W],
        "height" => &[Key::H],
        "fill" | "color" => &[Key::Fill],
        "stroke" | "strokeWidth" | "strokeAlignment" | "strokeLinecap" | "strokeLinejoin"
        | "strokeDash" => &[Key::Stroke],
        "cornerRadius" => &[Key::Radius],
        "layout" => &[Key::Layout],
        "gap" => &[Key::Gap],
        "padding" => &[Key::Padding],
        "justifyContent" => &[Key::Justify],
        "alignItems" => &[Key::Align],
        "clip" => &[Key::Clip],
        "content" => &[Key::Text],
        "fontFamily" => &[Key::Font],
        "fontSize" => &[Key::FontSize],
        "fontWeight" | "weight" => &[Key::Weight],
        "fontStyle" => &[Key::Italic],
        "letterSpacing" => &[Key::Tracking],
        "lineHeight" => &[Key::LineHeight],
        "textAlign" => &[Key::TextAlign],
        "textAlignVertical" => &[Key::VAlign],
        "underline" => &[Key::Underline],
        "strikethrough" => &[Key::Strike],
        "href" => &[Key::Link],
        "library" => &[Key::Pack],
        "icon" => &[Key::Icon],
        "geometry" => &[Key::Data],
        "viewBox" => &[Key::Box],
        "fillRule" => &[Key::Rule],
        "innerRadius" => &[Key::Hole],
        "startAngle" | "sweepAngle" => &[Key::Arc],
        "polygonCount" => &[Key::Sides],
        "scriptUri" => &[Key::Asset],
        "inputs" => &[Key::Inputs],
        "url" => &[Key::Url],
        "deviceId" => &[Key::Device],
        "zoom" => &[Key::Zoom],
        "scrollX" | "scrollY" => &[Key::Scroll],
        _ => &[],
    }
}

/// Where the new file goes for one of Pen's.
fn to_zob(from: &str) -> String {
    let from = from.strip_prefix("pencil:").unwrap_or(from);
    format!("{}.zob", from.strip_suffix(".pen").unwrap_or(from))
}

/// The pictures, scripts and shaders that layers use.
fn used(pages: &[PageLines]) -> BTreeSet<AssetId> {
    struct Used(BTreeSet<AssetId>);
    impl Refs for Used {
        fn asset(&mut self, id: &AssetId) -> Option<AssetId> {
            self.0.insert(id.clone());
            None
        }
    }
    let mut used = Used(BTreeSet::new());
    for layer in pages.iter().flat_map(|page| &page.layers) {
        layer.map_refs(&mut used);
    }
    used.0
}

#[cfg(test)]
#[path = "build_tests.rs"]
mod tests;
