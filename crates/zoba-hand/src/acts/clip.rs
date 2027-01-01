//
//  Zoba
//  clip.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Copying, cutting, pasting and duplicating.
//!
//! What is copied is a small design of its own, written as a file is. So it
//! can be pasted in another design, in another window, or tomorrow.

use std::{collections::HashMap, path::Path as FilePath, sync::Arc};

use serde_json::{Value as Json, json};
use zoba_doc::{At, Document, Draft, EditError, Rect, Shape, Sizing};
use zoba_file::{File, Id, JsonMap, Key, Kind, LayoutMode, Path};
use zoba_view::{Room, Side, View, Views, rows, shifted};

use super::select::{Holder, holder_of};
use crate::{
    drag::{Part, neat, settled},
    frame::Frame,
    hand::Hand,
    landing::{Cargo, Landing},
    tool::Ready,
    typing::words_in,
};

/// The space between screens when there aren't two to measure it from.
const APART: f64 = 100.0;

/// The space between pictures that come together.
const BETWEEN: f64 = 20.0;

/// What goes on the clipboard.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Copied {
    /// The layers, as a design with nothing else. Text that is copied while
    /// somebody types is only words.
    pub design: Option<String>,
    /// The words in them, for other programs.
    pub words: String,
}

/// Where something that is pasted goes.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Spot {
    /// In what is selected, or else where one is looking.
    #[default]
    Usual,
    /// Over what is selected.
    Over,
    /// At a point of the canvas.
    At(f64, f64),
    /// Instead of what is selected.
    Instead,
}

/// Where layers were when they were copied.
#[derive(Clone, Debug, Default, PartialEq)]
struct Origin {
    /// What they were in, unless that was the page.
    holder: Option<Path>,
    /// Where that was on the page.
    area: Option<Rect>,
    /// How it placed them.
    mode: Option<LayoutMode>,
    /// Which of them filled it, across and down.
    fills: HashMap<Id, (bool, bool)>,
}

impl Origin {
    fn to_json(&self) -> Json {
        let area = self
            .area
            .map(|own| json!([own.x, own.y, own.w, own.h].map(neat)));
        let fills: JsonMap = self
            .fills
            .iter()
            .map(|(id, fills)| (id.to_string(), json!([fills.0, fills.1])))
            .collect();
        json!({
            "in": self.holder.as_ref().map(Path::to_string),
            "area": area,
            "layout": self.mode.map(LayoutMode::word),
            "fills": fills,
        })
    }

    fn from_json(json: &Json) -> Self {
        let area = json.get("area").and_then(Json::as_array).and_then(|own| {
            let sides: Vec<f64> = own.iter().filter_map(Json::as_f64).collect();
            <[f64; 4]>::try_from(sides).ok()
        });
        let fills = json.get("fills").and_then(Json::as_object);
        let fills = fills.into_iter().flatten().filter_map(|(id, fills)| {
            let is_on = |at: usize| fills.get(at).and_then(Json::as_bool).unwrap_or_default();
            Some((id.parse().ok()?, (is_on(0), is_on(1))))
        });
        let word = |name: &str| json.get(name).and_then(Json::as_str);
        Self {
            holder: word("in").and_then(|path| path.parse().ok()),
            area: area.map(|[x, y, w, h]| Rect::new(x, y, w, h)),
            mode: word("layout").and_then(LayoutMode::from_word),
            fills: fills.collect(),
        }
    }
}

/// What was copied, read and laid out.
struct Clip {
    doc: Document,
    /// The layers directly on its page.
    tops: Vec<Id>,
    /// Those that are shown.
    parts: HashMap<Id, Part>,
    /// The box around all of them on that page.
    bounds: Rect,
    origin: Origin,
    is_screen: bool,
}

/// The one key of the clipboard's page that says where its layers were.
const ORIGIN: &str = "from";

/// Rewrites the files of libraries, which are named from the design's folder.
fn move_libraries(file: &mut File, way: impl Fn(&str) -> String) {
    for library in &mut file.libraries {
        library.file = way(&library.file).into();
    }
}

impl Clip {
    fn read(text: &str, folder: Option<&FilePath>, view: &View) -> Option<Self> {
        let mut file = zoba_file::read(text).ok()?.file;
        if let Some(folder) = folder {
            move_libraries(&mut file, |own| {
                let own = FilePath::new(own);
                if own.is_absolute() {
                    zoba_file::relative(folder, own)
                } else {
                    own.display().to_string()
                }
            });
        }
        let page = &file.pages.first()?.page;
        let extra = page.extra.as_ref().and_then(|extra| extra.get(ORIGIN));
        let origin = extra.map_or_default(Origin::from_json);
        let page = page.id;
        let mut doc = Document::from_file(file);
        doc.link(Arc::new(view.doc().linked().clone()));
        let tops = doc.children(&page.into()).to_vec();
        if tops.is_empty() {
            return None;
        }
        let shown = Views::new(view.studio()).of(&doc);
        let parts: HashMap<Id, Part> = tops
            .iter()
            .filter_map(|id| Some((*id, Part::new(&shown, page, &(*id).into())?)))
            .collect();
        let boxes = parts.values().map(|part| part.placed().bounds());
        let bounds = boxes.reduce(|all, one| all.union(&one)).unwrap_or_default();
        // On its page every frame stands by itself, so where it was counts.
        let stood_alone = origin.holder.is_none();
        Some(Self {
            is_screen: stood_alone && parts.values().any(|part| part.laid.is_screen()),
            doc,
            tops,
            parts,
            bounds,
            origin,
        })
    }

    /// Puts its layers in a draft, moved by so much on the page.
    fn put(
        &self,
        draft: &mut Draft,
        landing: &Landing,
        by: (f64, f64),
    ) -> Result<Vec<Path>, EditError> {
        let new = draft.paste(&self.doc, &landing.into, landing.at)?;
        let mut made = Vec::new();
        for (top, id) in self.tops.iter().zip(new) {
            let own = Path::from(id);
            if let Some(part) = self.parts.get(top) {
                let mut keys = settled(part, landing, by);
                if landing.flows {
                    // What filled a layout like this one does so again.
                    let fills = self.origin.fills.get(top).copied().unwrap_or_default();
                    let is_alike = self.origin.mode == draft_layout(draft, &landing.into);
                    for (name, does) in [("w", fills.0), ("h", fills.1)] {
                        if does && is_alike {
                            keys.insert(name.into(), json!("fill"));
                        }
                    }
                }
                draft.update(&own, &keys)?;
            }
            made.push(own);
        }
        Ok(made)
    }
}

/// How a frame of a draft places what is in it.
fn draft_layout(draft: &Draft, path: &Path) -> Option<LayoutMode> {
    draft.part(path).ok().map(|part| part.layer.layout())
}

/// The space there usually is between the screens on a page.
pub(crate) fn space_between(view: &View, page: Id) -> f64 {
    let tops = view.page(page);
    let boxes: Vec<Rect> = tops
        .iter()
        .filter(|laid| laid.is_screen())
        .map(|laid| laid.node.bounds())
        .collect();
    let mut gaps: Vec<f64> = rows(&boxes)
        .iter()
        .flat_map(|row| row.windows(2))
        .map(|pair| boxes[pair[1]].x - boxes[pair[0]].right())
        .filter(|gap| *gap > 0.0)
        .collect();
    gaps.sort_by(f64::total_cmp);
    let usual = gaps.get(gaps.len() / 2).copied().unwrap_or(APART);
    usual.clamp(20.0, 400.0).round()
}

impl Hand {
    /// What is selected, for the clipboard. `folder` is where the design is,
    /// which its libraries are found from.
    #[must_use]
    pub fn copy(&mut self, folder: Option<&FilePath>) -> Option<Copied> {
        if let Some(writing) = self.writing() {
            let words = writing.picked_text().to_owned();
            return (!words.is_empty()).then_some(Copied {
                design: None,
                words,
            });
        }
        let view = Arc::clone(self.view());
        let doc = view.doc();
        let mut picked = self.outer();
        picked.sort_by_cached_key(|path| doc.place_in_order(path.first()));
        if picked.is_empty() {
            return None;
        }
        let clip = doc.clip(&picked);
        let page = clip.pages().first()?.id;
        let tops = clip.children(&page.into()).to_vec();
        let on_page = Landing::on_page(page);
        let mut draft = Draft::new(&clip);
        let mut origin = Origin::default();
        for (path, id) in picked.iter().zip(&tops) {
            let Some(part) = Part::new(&view, self.page, path) else {
                continue;
            };
            let node = part.node();
            let fills = (node.w == Sizing::Fill, node.h == Sizing::Fill);
            if fills != (false, false) {
                origin.fills.insert(*id, fills);
            }
            if origin.area.is_none()
                && let Some(holder) = part.laid.find(&part.parent)
            {
                origin.holder = Some(part.parent.clone());
                origin.area = Some(holder.bounds());
                origin.mode = Some(holder.node.layout.mode);
            }
            let keys = settled(&part, &on_page, (0.0, 0.0));
            draft.update(&(*id).into(), &keys).ok()?;
        }
        let mut file = draft.finish().0.to_file(|_| true);
        if let Some(first) = file.pages.first_mut() {
            let mut extra = JsonMap::new();
            extra.insert(ORIGIN.into(), origin.to_json());
            first.page.extra = Some(Arc::new(extra));
        }
        if let Some(folder) = folder {
            move_libraries(&mut file, |own| {
                zoba_file::absolute(folder, own).display().to_string()
            });
        }
        Some(Copied {
            design: Some(zoba_file::write(&file)),
            words: self.words_of(&picked),
        })
    }

    /// The words in some layers, as one reads them. Without any, their names.
    fn words_of(&self, paths: &[Path]) -> String {
        let mut words = Vec::new();
        for path in paths {
            let Some(laid) = self.view().holder(path) else {
                continue;
            };
            let Some(own) = laid.find(path) else {
                continue;
            };
            let mut waiting = vec![own];
            while let Some(next) = waiting.pop() {
                if let Some(own) = words_in(next.node) {
                    words.push(own.words.text());
                }
                waiting.extend(next.children().rev());
            }
        }
        words.retain(|own| !own.trim().is_empty());
        if words.is_empty() {
            let names = paths
                .iter()
                .map(|path| self.called(std::slice::from_ref(path)));
            words.extend(names);
        }
        words.join("\n")
    }

    /// Copies what is selected, and takes it out of the design.
    pub fn cut(&mut self, folder: Option<&FilePath>) -> Option<Copied> {
        let copied = self.copy(folder)?;
        if self.is_typing() {
            self.write("");
            return Some(copied);
        }
        let picked = self.outer();
        let what = format!("Cut {}", self.called(&picked));
        let is_done = self.change(what, |draft, _| {
            picked
                .iter()
                .try_for_each(|path| draft.remove(path, zoba_doc::Users::Detach))
        });
        if is_done {
            self.picked.clear();
        }
        Some(copied)
    }

    /// Puts in layers that were copied with [`Self::copy`]. Says whether that
    /// is what they are.
    pub fn paste(&mut self, design: &str, spot: Spot, folder: Option<&FilePath>) -> bool {
        let view = Arc::clone(self.view());
        let Some(clip) = Clip::read(design, folder, &view) else {
            return false;
        };
        let is_own = clip.doc.id() == view.doc().id();
        let source = Source {
            bounds: clip.bounds,
            needs: (clip.bounds.w, clip.bounds.h),
            is_screen: clip.is_screen,
            tops: if is_own {
                clip.tops.clone()
            } else {
                Vec::new()
            },
            origin: is_own.then_some(&clip.origin),
            area: clip.origin.area,
        };
        let called = match &clip.tops[..] {
            [only] => {
                let layer = clip.doc.layer(*only);
                let title = layer.and_then(|layer| clip.doc.title(layer));
                title.map_or_else(|| "a layer".to_owned(), |title| title.to_string())
            }
            many => format!("{} layers", many.len()),
        };
        self.put_down(
            &format!("Pasted {called}"),
            &source,
            spot,
            |draft, landing, by| clip.put(draft, landing, by),
        );
        true
    }

    /// Puts in something that is ready, where a paste would go.
    pub fn put(&mut self, ready: &Ready, spot: Spot) {
        self.put_pictures(std::slice::from_ref(ready), spot);
    }

    /// Puts in several pictures at once, side by side.
    pub fn put_pictures(&mut self, all: &[Ready], spot: Spot) {
        let what = match all {
            [] => return,
            [only] => format!("Added {}", only.name),
            many => format!("Added {} pictures", many.len()),
        };
        let between = |own: usize| if own + 1 < all.len() { BETWEEN } else { 0.0 };
        let sides = all.iter().enumerate();
        let w: f64 = sides.map(|(at, own)| own.size.0 + between(at)).sum();
        let h = all.iter().map(|own| own.size.1).fold(0.0, f64::max);
        let shrinks = all.iter().all(|own| own.needs() == (0.0, 0.0));
        let source = Source {
            bounds: Rect::new(0.0, 0.0, w, h),
            needs: if shrinks { (0.0, 0.0) } else { (w, h) },
            is_screen: false,
            tops: Vec::new(),
            origin: None,
            area: None,
        };
        let views = Views::new(self.view().studio());
        self.put_down(&what, &source, spot, |draft, landing, by| {
            let room = landing.room.filter(|_| shrinks);
            let share = room.map_or(1.0, |own| (own.0 / w).min(own.1 / h).min(1.0));
            let back = landing.way.back().unwrap_or_default();
            let (x, y) = back.apply(by.0 + w / 2.0, by.1 + h / 2.0);
            let (mut x, y) = (x - w * share / 2.0, y - h * share / 2.0);
            let mut made = Vec::new();
            let mut at = landing.at;
            for (number, ready) in all.iter().enumerate() {
                let size = if landing.flows {
                    ready.size_in(landing.room)
                } else {
                    ready.scaled(share)
                };
                let mut layer = ready.layer(draft, size);
                if !landing.flows {
                    layer.insert("x".into(), neat(x.round()));
                    layer.insert("y".into(), neat(y.round()));
                }
                x += (ready.size.0 + between(number)) * share;
                let id = draft.insert_json(&landing.into, at, &Json::Object(layer))?;
                ready.shrink(draft, &views, id, size)?;
                at = At::After(id);
                made.push(id.into());
            }
            Ok(made)
        });
    }

    /// Puts words in a new text, where a paste would go.
    pub fn put_words(&mut self, words: &str, spot: Spot) {
        if self.is_typing() {
            self.write(words);
            return;
        }
        let words = words.replace("\r\n", "\n");
        let words = words.trim_end_matches('\n');
        if words.trim().is_empty() {
            return;
        }
        // Long lines would go on forever, so they get a width to break at.
        let longest = words.lines().map(|line| line.chars().count()).max();
        let mut layer = JsonMap::from_iter([
            ("type".to_owned(), json!("text")),
            ("text".to_owned(), json!(words)),
        ]);
        if longest.unwrap_or_default() > 80 {
            layer.insert("w".into(), json!(600));
        }
        let size = self.size_of(&layer);
        let ready = Ready::new("text", layer, size);
        self.put(&ready, spot);
    }

    /// How big a layer will be.
    #[must_use]
    pub fn size_of(&self, layer: &JsonMap) -> (f64, f64) {
        let doc = self.view().doc();
        let mut draft = Draft::new(doc);
        let page = Path::from(self.page);
        let Ok(id) = draft.insert_json(&page, At::End, &Json::Object(layer.clone())) else {
            return (0.0, 0.0);
        };
        let view = Views::new(self.view().studio()).of(draft.doc());
        let top = view.top(id);
        top.map_or((0.0, 0.0), |laid| (laid.node.rect.w, laid.node.rect.h))
    }

    /// Puts something in every place it goes, and selects it.
    fn put_down(
        &mut self,
        what: &str,
        source: &Source<'_>,
        spot: Spot,
        put: impl Fn(&mut Draft, &Landing, (f64, f64)) -> Result<Vec<Path>, EditError>,
    ) {
        self.stop_typing();
        self.cancel();
        let places = self.places(source, spot);
        let old = if spot == Spot::Instead {
            self.outer()
        } else {
            Vec::new()
        };
        let mut made = Vec::new();
        let is_done = self.change(what, |draft, _| {
            for (landing, by) in &places {
                made.extend(put(draft, landing, *by)?);
            }
            old.iter()
                .try_for_each(|path| draft.remove(path, zoba_doc::Users::Detach))
        });
        if !is_done {
            return;
        }
        self.picked = made;
        self.forget_the_gone();
        let is_seen = Frame::around(self.view(), &self.picked).is_none_or(|frame| {
            self.size == (0.0, 0.0) || frame.bounds().overlaps(&self.camera.seen(self.size))
        });
        if !is_seen && let Some(first) = self.picked.first().cloned() {
            self.bring_into_view(&first);
        }
    }

    /// Where something goes, and how far it moves on the page to get there.
    fn places(&self, source: &Source<'_>, spot: Spot) -> Vec<(Landing, (f64, f64))> {
        let view = self.view();
        let bounds = source.bounds;
        let (w, h) = (bounds.w, bounds.h);
        let to = |x: f64, y: f64| ((x - bounds.x).round(), (y - bounds.y).round());
        let cargo = Cargo {
            size: source.needs,
            is_screen: source.is_screen,
            ..Cargo::default()
        };
        if let Spot::At(x, y) = spot {
            let at = self.camera.page((x, y));
            let landing = Landing::at(view, self.page, at, &cargo);
            return vec![(landing, to(at.0 - w / 2.0, at.1 - h / 2.0))];
        }
        let parts = self.parts();
        if spot == Spot::Instead && !parts.is_empty() {
            let places = parts.iter().filter_map(|part| {
                let mut landing = Landing::of(view, self.page, &part.path)?;
                landing.at = At::After(part.path.last());
                let own = part.placed().bounds();
                Some((landing, to(own.x, own.y)))
            });
            return places.collect();
        }
        if spot == Spot::Over
            && let Some(last) = parts.last()
            && let Some(landing) = self.beside_layer(&last.path)
            && let Some(frame) = Frame::around(view, &self.picked)
        {
            let (x, y) = frame.bounds().center();
            return vec![(landing, to(x - w / 2.0, y - h / 2.0))];
        }
        // Into every frame that is selected, when they all can hold it.
        let into: Vec<Landing> = parts
            .iter()
            .filter(|part| self.can_take(part, source))
            .filter_map(|part| {
                let middle = part.placed().bounds().center();
                let mut landing = Landing::into(view, &part.path, middle, &cargo)?;
                landing.at = At::End;
                Some(landing)
            })
            .collect();
        if !into.is_empty() && into.len() == parts.len() {
            return into
                .into_iter()
                .map(|landing| {
                    let by = self.place_in(&landing, source);
                    (landing, by)
                })
                .collect();
        }
        // Beside what is selected, in what that is in.
        if let Some(landing) = parts.last().and_then(|last| self.beside_layer(&last.path)) {
            let by = self.place_in(&landing, source);
            return vec![(landing, by)];
        }
        // Where it was, when that can be seen.
        let seen = self.camera.seen(self.size);
        let is_seen = |area: &Rect| self.size == (0.0, 0.0) || area.overlaps(&seen);
        if let Some(origin) = source.origin
            && is_seen(&bounds)
        {
            let is_here = source
                .tops
                .iter()
                .any(|id| view.doc().page_of(*id).is_none_or(|page| page == self.page));
            if let Some(landing) = self.home(origin).filter(|_| is_here) {
                let by = self.place_in(&landing, source);
                return vec![(landing, by)];
            }
        }
        let (x, y) = seen.center();
        let landing = Landing::at(view, self.page, (x, y), &cargo);
        let by = if landing.into.as_id() == Some(self.page) {
            self.place_in(&landing, source)
        } else {
            to(x - w / 2.0, y - h / 2.0)
        };
        vec![(landing, by)]
    }

    /// What layers go back into when they are pasted where they were.
    fn home(&self, origin: &Origin) -> Option<Landing> {
        match &origin.holder {
            None => Some(Landing::on_page(self.page)),
            Some(holder) if self.holds(holder) => {
                let middle = origin.area.unwrap_or_default().center();
                let landing = Landing::into(self.view(), holder, middle, &Cargo::default())?;
                Some(Landing {
                    at: At::End,
                    ..landing
                })
            }
            Some(holder) => self.beside_layer(holder),
        }
    }

    /// Whether layers can be put in something. A use of a component can only
    /// fill its slots.
    fn holds(&self, path: &Path) -> bool {
        let layer = self.view().doc().layer(path.last());
        layer.is_some_and(|layer| {
            let is_open = matches!(layer.kind, Kind::Frame | Kind::Group);
            is_open && (path.as_id().is_some() || layer.is_on(Key::Slot))
        })
    }

    /// The place right after a layer. The parts of a use stay as they are, so
    /// after one of those is after the use.
    fn beside_layer(&self, path: &Path) -> Option<Landing> {
        let view = self.view();
        let mut own = path.clone();
        loop {
            match holder_of(view, &own)? {
                Holder::Layer(holder) if !self.holds(&holder) => own = holder,
                _ => break,
            }
        }
        let landing = Landing::of(view, self.page, &own)?;
        Some(Landing {
            at: At::After(own.last()),
            ..landing
        })
    }

    /// Whether what is pasted goes into a selected layer, rather than beside
    /// it.
    fn can_take(&self, part: &Part, source: &Source<'_>) -> bool {
        let node = part.node();
        let is_itself = |id: &Id| part.path == Path::from(*id);
        let is_frame = matches!(node.shape, Shape::Frame) && self.holds(&part.path);
        let Rect { w, h, .. } = node.rect;
        let fits = !source.is_screen || (w > source.bounds.w && h > source.bounds.h);
        is_frame && !node.locked && fits && !source.tops.iter().any(is_itself)
    }

    /// How far something moves on the page to be in a sensible place in what
    /// it goes into.
    fn place_in(&self, landing: &Landing, source: &Source<'_>) -> (f64, f64) {
        let view = self.view();
        let bounds = source.bounds;
        if landing.flows {
            return (0.0, 0.0);
        }
        let home = source.origin.and_then(|origin| self.home(origin));
        let is_home = home.is_some_and(|home| home.into == landing.into);
        let is_page = landing.into.as_id() == Some(self.page);
        if is_page {
            return self.place_on_page(source, is_home);
        }
        if is_home {
            return (0.0, 0.0);
        }
        let holder = view.holder(&landing.into);
        let area = holder
            .as_ref()
            .and_then(|laid| laid.find(&landing.into))
            .map_or(bounds, |own| own.bounds());
        // As far from its corner as it was from that of what it was in.
        if let Some(from) = source.area {
            let (x, y) = (bounds.x - from.x, bounds.y - from.y);
            let fits = x >= 0.0 && y >= 0.0 && x + bounds.w <= area.w && y + bounds.h <= area.h;
            if fits {
                return ((area.x - from.x).round(), (area.y - from.y).round());
            }
        }
        let (x, y) = area.center();
        (
            (x - bounds.w / 2.0 - bounds.x).round(),
            (y - bounds.h / 2.0 - bounds.y).round(),
        )
    }

    /// The same on the page itself, where screens don't lie over each other.
    fn place_on_page(&self, source: &Source<'_>, was_here: bool) -> (f64, f64) {
        let view = self.view();
        let bounds = source.bounds;
        let seen = self.camera.seen(self.size);
        let has_canvas = self.size != (0.0, 0.0);
        let start = if !has_canvas || (was_here && bounds.overlaps(&seen)) {
            bounds
        } else {
            let (x, y) = seen.center();
            Rect::new(
                (x - bounds.w / 2.0).round(),
                (y - bounds.h / 2.0).round(),
                bounds.w,
                bounds.h,
            )
        };
        let (mut x, mut y) = (start.x, start.y);
        if source.is_screen {
            let tops = view.page(self.page);
            let under = tops
                .iter()
                .map(|laid| laid.node.bounds())
                .find(|own| own.overlaps(&start));
            if let Some(under) = under {
                let room = Room {
                    w: bounds.w,
                    h: bounds.h,
                    gap: space_between(view, self.page),
                    side: Side::Right,
                    near: None,
                    moving: Vec::new(),
                };
                (x, y) = view.room_beside(self.page, &under, &room);
            }
        }
        (x - bounds.x, y - bounds.y)
    }

    /// Makes a copy of what is selected. Screens go beside the others, and
    /// everything else right over the original. A copy that was moved is
    /// followed by the next one as far from it.
    pub(super) fn duplicate(&mut self) {
        let parts = self.parts();
        if parts.is_empty() {
            return;
        }
        let paths: Vec<Path> = parts.iter().map(|part| part.path.clone()).collect();
        let bounds = parts.iter().map(|part| part.placed().bounds());
        let bounds = bounds
            .reduce(|all, one| all.union(&one))
            .unwrap_or_default();
        let is_on_page = parts.iter().all(|part| part.room.is_none());
        let by = if let Some(by) = self.last_step(&paths, &bounds) {
            by
        } else if is_on_page && parts.iter().any(|part| part.laid.is_screen()) {
            let view = self.view();
            let room = Room {
                w: bounds.w,
                h: bounds.h,
                gap: space_between(view, self.page),
                side: Side::Right,
                near: None,
                moving: Vec::new(),
            };
            let (x, y) = view.room_beside(self.page, &bounds, &room);
            (x - bounds.x, y - bounds.y)
        } else {
            (0.0, 0.0)
        };
        let what = format!("Duplicated {}", self.called(&paths));
        let mut made = Vec::new();
        let is_done = self.change(what, |draft, _| {
            let mut copies = Vec::new();
            for part in &parts {
                let at = match part.path.as_id() {
                    Some(id) => At::After(id),
                    None => At::End,
                };
                let own = draft.copy(&part.path, &part.parent, at, &JsonMap::new())?;
                copies.extend(part.path.as_id().map(|from| (from, own)));
                let own = Path::from(own);
                if !part.flows {
                    let node = part.node();
                    let mut keys = shifted(node, part.step(by));
                    // A use of a component starts at its corner.
                    keys.entry("x").or_insert_with(|| neat(node.x));
                    keys.entry("y").or_insert_with(|| neat(node.y));
                    draft.update(&own, &keys)?;
                }
                made.push(own);
            }
            draft.link_copies(&copies);
            Ok(())
        });
        if is_done {
            self.copied = Some((paths, made.clone()));
            self.picked = made;
        }
    }

    /// How far the last copies are from what they are copies of, when those
    /// copies are what is selected now.
    fn last_step(&self, paths: &[Path], now: &Rect) -> Option<(f64, f64)> {
        let (from, to) = self.copied.as_ref()?;
        let is_same = to.len() == paths.len() && to.iter().all(|path| paths.contains(path));
        if !is_same {
            return None;
        }
        let boxes = from.iter().map(|path| {
            let laid = self.view().holder(path)?;
            Some(laid.find(path)?.bounds())
        });
        let boxes: Vec<Rect> = boxes.collect::<Option<_>>()?;
        let was = boxes.into_iter().reduce(|all, one| all.union(&one))?;
        let by = (now.x - was.x, now.y - was.y);
        (by != (0.0, 0.0)).then_some(by)
    }
}

/// What is about to be put in, wherever it comes from.
struct Source<'a> {
    /// Where it is on its own page.
    bounds: Rect,
    /// How big what it goes into has to be at least.
    needs: (f64, f64),
    is_screen: bool,
    /// The layers of this design that it is a copy of.
    tops: Vec<Id>,
    /// Where it was in this design.
    origin: Option<&'a Origin>,
    /// The box of what it was in, in whichever design.
    area: Option<Rect>,
}

#[cfg(test)]
#[path = "clip_tests.rs"]
mod tests;
