//
//  Zoba
//  land.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Puts what was made into the design, in the place of what stood in for it.

use std::{fmt::Write as _, thread, time::Duration};

use serde_json::{Value as Json, json};
use zoba_doc::{Document, Draft};
use zoba_engine::{Design, Done, Moment, NotMade};
use zoba_file::{Asset, AssetId, Color, Id, JsonMap, Path};
use zoba_image::{Drawing, Traced};
use zoba_view::{Finding, Problem, View};

use super::{
    Easel, Order,
    make::{Made, Shapes},
    wish::{Wish, credit},
};
use crate::{Desk, args::Answer, tools::fresh};

/// How often to try while others keep changing the same layers, and how long
/// to wait in between.
const TRIES: usize = 20;
const PAUSE: Duration = Duration::from_millis(250);

/// How long fonts may take before words over a picture are judged.
const PATIENCE: Duration = Duration::from_secs(8);

/// How many places are named that can't be read over a picture.
const TOLD: usize = 3;

/// What a layer keeps when shapes take its place. The rest is about how it was
/// painted, or about what was in it.
const KEPT: [&str; 22] = [
    "name",
    "w",
    "h",
    "minW",
    "maxW",
    "minH",
    "maxH",
    "rotate",
    "flip",
    "opacity",
    "blend",
    "radius",
    "effects",
    "stroke",
    "hidden",
    "locked",
    "theme",
    "about",
    "component",
    "props",
    "variant",
    "slot",
];

/// Whether anybody still wants what somebody ordered.
pub(super) fn is_wanted(order: &Order) -> bool {
    wants(&order.design.now().doc, order)
}

fn wants(doc: &Document, order: &Order) -> bool {
    let mut stand_ins = order.stand_ins.iter().map(|(id, _)| id);
    if order.is_loose {
        return stand_ins.any(|id| doc.asset(id).is_some());
    }
    let used = doc.references().assets;
    stand_ins.any(|id| used.contains(id))
}

/// The pages of the pictures a design has from the web.
pub(super) fn pages(doc: &Document) -> Vec<String> {
    let extras = doc.assets().filter_map(|asset| asset.extra.as_ref());
    let pages = extras.filter_map(|extra| extra.get("credit")?["page"].as_str());
    pages.map(ToOwned::to_owned).collect()
}

/// Why something didn't land.
enum Not {
    /// Nobody wants it any more.
    Wanted,
    /// It can't be put in.
    Possible(String),
}

impl From<String> for Not {
    fn from(why: String) -> Self {
        Self::Possible(why)
    }
}

/// Changes the design as a part of the change that the order came with.
fn change(
    order: &Order,
    mut make: impl FnMut(&Moment) -> Result<Document, Not>,
) -> Result<Done, Not> {
    let mut tries = 0;
    loop {
        let done = order
            .design
            .edit_part(&order.by, order.part_of, |now| -> Result<_, Not> {
                if !wants(&now.doc, order) {
                    return Err(Not::Wanted);
                }
                Ok((make(now)?, order.wish.deed().into()))
            });
        match done {
            Ok(done) => return Ok(done),
            Err(NotMade::Failed(not)) => return Err(not),
            Err(NotMade::Stopped(_)) if tries < TRIES => {
                tries += 1;
                thread::sleep(PAUSE);
            }
            Err(NotMade::Stopped(stopped)) => return Err(Not::Possible(stopped.to_string())),
        }
    }
}

/// Puts what was made into the design. Gives what there is to say about it,
/// which is nothing when nobody wants it at the moment.
pub(super) fn land(easel: &Easel, desk: &Desk, order: &Order, made: &Made) -> Answer<Vec<String>> {
    let mut before = None;
    let landed = match made {
        Made::Picture { asset, about } => hang(easel, order, asset, about.as_deref(), &mut before),
        Made::Shapes(all) => draw(easel, desk, order, all, &mut before),
    };
    match landed {
        Ok(Landed {
            mut lines,
            doc,
            places,
        }) => {
            if let Some(before) = before {
                lines.extend(lost_words(desk, order, (&before, &doc), &places));
            }
            Ok(lines)
        }
        Err(Not::Wanted) => Ok(Vec::new()),
        Err(Not::Possible(why)) => Err(why),
    }
}

/// What there is to say about something once it is in the design, and where it
/// is there.
struct Landed {
    lines: Vec<String>,
    doc: Document,
    places: Vec<Path>,
}

/// Words that can't be read any more, now that a picture is behind them.
/// Whoever wrote them couldn't know what it would look like.
fn lost_words(
    desk: &Desk,
    order: &Order,
    (before, after): (&Document, &Document),
    places: &[Path],
) -> Vec<String> {
    let mut tops: Vec<Id> = Vec::new();
    for top in places.iter().filter_map(|path| after.top_of(path.first())) {
        if !tops.contains(&top) {
            tops.push(top);
        }
    }
    let around = desk.surroundings(&order.design);
    let look = around.look();
    let views = desk.views(&order.design);
    let known = views.branch().of(before).check(&tops, &look);
    let found = views.settled(after, &tops, PATIENCE).check(&tops, &look);
    let is_about_words = |own: &Finding| matches!(own.problem, Problem::Contrast { .. });
    let new = fresh(&known, found).into_iter().filter(is_about_words);
    new.take(TOLD)
        .map(|own| format!("Hard to read now that it is there: {own}"))
        .collect()
}

/// Puts a picture in.
fn hang(
    easel: &Easel,
    order: &Order,
    asset: &Asset,
    about: Option<&str>,
    before: &mut Option<Document>,
) -> Result<Landed, Not> {
    let Some((stand_in, _)) = order.stand_ins.first() else {
        return Err(Not::Wanted);
    };
    let mut new = None;
    let done = change(order, |now| {
        *before = Some(now.doc.clone());
        let mut draft = Draft::new(&now.doc);
        let swapped = draft.swap_asset(stand_in, asset.clone());
        let (id, _) = swapped.map_err(|error| error.what)?;
        new = Some(id);
        Ok(draft.finish().0)
    })?;
    let id = new.unwrap_or_else(|| asset.id.clone());
    easel.note(stand_in, &id);
    let doc = &done.now.doc;
    let size = asset.size.map_or_default(|(w, h)| format!(", {w} × {h}"));
    let mut line = format!("{} is `{id}`{size}", capital(&order.wish.title(0)));
    let places = doc.filled_with(&id);
    let _ = write!(line, "{}", within(doc, &places));
    if let Some(about) = about {
        let _ = write!(line, ". It is {about}");
    }
    Ok(Landed {
        lines: vec![line],
        doc: done.now.doc,
        places,
    })
}

/// Puts shapes in the place of the layers that show their stand-ins.
fn draw(
    easel: &Easel,
    desk: &Desk,
    order: &Order,
    all: &[Option<Shapes>],
    before: &mut Option<Document>,
) -> Result<Landed, Not> {
    let views = desk.views(&order.design);
    let studio = desk.studio();
    let mut places: Vec<Vec<Path>> = Vec::new();
    let mut landed = Vec::new();
    let done = change(order, |now| {
        *before = Some(now.doc.clone());
        let mut draft = Draft::new(&now.doc);
        let view = views.of(&now.doc);
        places.clear();
        landed.clear();
        for (it, (stand_in, shape)) in order.stand_ins.iter().enumerate() {
            let Some(Some(shapes)) = all.get(it) else {
                places.push(Vec::new());
                continue;
            };
            let filled = now.doc.filled_with(stand_in);
            for path in &filled {
                let size = size_of(&view, path).or(*shape);
                let drawing = drawing(desk, shapes, size)?;
                let mut layer = framed(&draft, path, stand_in, order, it, &drawing);
                follow(&mut layer["children"], &order.wish);
                draft.stock(&mut layer, drawing.assets);
                let mut outline = |data: &str| studio.outline(data);
                let replaced = draft.replace_drawn(path, &layer, &mut outline);
                replaced.map_err(|error| error.what)?;
            }
            places.push(filled);
            // Somewhere else only a picture can take its place.
            let is_gone = !order.is_loose && draft.drop_asset(stand_in);
            if !is_gone && now.doc.asset(stand_in).is_some() {
                let name = format!("{}.svg", order.wish.name(it));
                let svg = svg(shapes, *shape);
                let new = Asset::from_picture(&name, svg).map_err(|error| error.to_string())?;
                let swapped = draft.swap_asset(stand_in, new);
                let (id, _) = swapped.map_err(|error| error.what)?;
                landed.push((stand_in.clone(), id));
            }
        }
        Ok(draft.finish().0)
    })?;
    for (stand_in, id) in &landed {
        easel.note(stand_in, id);
    }
    let doc = &done.now.doc;
    let lines = places.iter().enumerate().map(|(it, places)| {
        let title = order.wish.title(it);
        if all.get(it).is_none_or(Option::is_none) {
            return format!("There is no {}: it didn't come out", super::bare(&title));
        }
        let stand_in = order.stand_ins.get(it).map(|(id, _)| id);
        let id = landed.iter().find(|(own, _)| Some(own) == stand_in);
        let id = id.map_or_default(|(_, id)| format!(" as `{id}`"));
        format!("{} is there{id}{}", capital(&title), within(doc, places))
    });
    Ok(Landed {
        lines: lines.collect(),
        doc: doc.clone(),
        places: places.concat(),
    })
}

/// Puts back what was there before somebody wanted it changed. Whatever else
/// was wanted leaves its stand-in.
pub(super) fn take_away(order: &Order) {
    let Some(source) = order.wish.source() else {
        return;
    };
    // When that can't be, `check` says so.
    drop(change(order, |now| {
        let mut draft = Draft::new(&now.doc);
        for (stand_in, _) in &order.stand_ins {
            if now.doc.asset(stand_in).is_some() {
                let swapped = draft.swap_asset(stand_in, Asset::clone(source));
                swapped.map_err(|error| error.what)?;
            }
        }
        Ok(draft.finish().0)
    }));
}

/// How large a layer is.
fn size_of(view: &View, path: &Path) -> Option<(f64, f64)> {
    let holder = view.holder(path)?;
    let size = holder.find(path)?.node.rect;
    (size.w >= 1.0 && size.h >= 1.0).then_some((size.w, size.h))
}

fn drawing(desk: &Desk, shapes: &Shapes, size: Option<(f64, f64)>) -> Answer<Drawing> {
    let room = match shapes {
        // It says itself how large it is.
        Shapes::Traced(..) => None,
        Shapes::Svg(_) => size,
    };
    let drawing = desk.drawing(&svg(shapes, size), room);
    drawing.map_err(|error| error.to_string())
}

/// Shapes as an SVG in the middle of a place, as large as they fit there.
fn svg(shapes: &Shapes, size: Option<(f64, f64)>) -> Vec<u8> {
    let (traced, (across, down)) = match shapes {
        Shapes::Traced(traced, room) => (traced, *room),
        Shapes::Svg(svg) => return svg.clone(),
    };
    let own = traced.svg();
    let inside = own.split_once('>').map_or("", |(_, rest)| rest);
    let (w, h) = size.unwrap_or((across, down));
    let units = (across / w).max(down / h);
    let (wide, high) = (w * units, h * units);
    let (left, top) = middle(traced, (wide, high));
    let svg = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}\" height=\"{h}\" \
         viewBox=\"{left} {top} {wide} {high}\">{inside}"
    );
    svg.into_bytes()
}

/// Where the top left corner of some room is with a drawing in its middle.
fn middle(traced: &Traced, (wide, high): (f64, f64)) -> (f64, f64) {
    #[expect(clippy::cast_precision_loss, reason = "the sides of a picture")]
    let size = (traced.width as f64, traced.height as f64);
    ((size.0 - wide) / 2.0, (size.1 - high) / 2.0)
}

/// The layer that takes the place of another one with a drawing in it. It has
/// everything the other one said about itself.
fn framed(
    draft: &Draft,
    path: &Path,
    stand_in: &AssetId,
    order: &Order,
    it: usize,
    drawing: &Drawing,
) -> Json {
    let old = draft.part(path);
    let old = old.map_or_default(|part| part.layer.to_json());
    let name = drawing.title.clone();
    let name = name.unwrap_or_else(|| capital(&order.wish.name(it)));
    let mut layer = drawing.framed(&name);
    // Whoever made the picture it comes from still has a part in it.
    if let Some((credit, _)) = order.wish.source().and_then(|own| credit(own)) {
        layer.insert("about".to_owned(), json!(format!("Traced from {credit}")));
    }
    let kept = old.iter().filter(|(key, _)| KEPT.contains(&key.as_str()));
    layer.extend(kept.map(|(key, value)| (key.clone(), value.clone())));
    // What else it was painted with stays behind the shapes.
    let is_other = |paint: &&Json| paint["asset"] != stand_in.as_str();
    let other: Vec<Json> = match old.get("fill") {
        Some(Json::Array(all)) => all.iter().filter(is_other).cloned().collect(),
        _ => Vec::new(),
    };
    if !other.is_empty() {
        layer.insert("fill".to_owned(), Json::Array(other));
    }
    Json::Object(layer)
}

/// Has shapes follow the variables whose colours they were drawn with.
fn follow(layers: &mut Json, wish: &Wish) {
    let named = |color: &str| {
        let color: Color = color.parse().ok()?;
        let mut tints = wish.colors.iter();
        let tint = tints.find(|tint| tint.color == color && tint.name.is_some())?;
        tint.name.as_ref().map(|name| json!(format!("${name}")))
    };
    for layer in layers.as_array_mut().into_iter().flatten() {
        let Json::Object(map) = layer else { continue };
        for key in ["fill", "stroke"] {
            if let Some(paint) = map.get_mut(key) {
                dye(paint, &named);
            }
        }
        if let Some(inside) = map.get_mut("children") {
            follow(inside, wish);
        }
    }
}

fn dye(paint: &mut Json, named: &dyn Fn(&str) -> Option<Json>) {
    match paint {
        Json::String(color) => {
            if let Some(name) = named(color) {
                *paint = name;
            }
        }
        Json::Array(all) => all.iter_mut().for_each(|own| dye(own, named)),
        Json::Object(map) => dye_in(map, named),
        _ => {}
    }
}

fn dye_in(map: &mut JsonMap, named: &dyn Fn(&str) -> Option<Json>) {
    let is_solid = map.get("paint").is_none_or(|kind| kind != "image");
    for key in ["color", "paint"] {
        if let Some(own) = map.get_mut(key).filter(|_| is_solid) {
            dye(own, named);
        }
    }
}

/// Where something is, for people.
fn within(doc: &Document, places: &[Path]) -> String {
    match places {
        [] => String::new(),
        [first, rest @ ..] => {
            let more = match rest.len() {
                0 => String::new(),
                many => format!(" and {many} more"),
            };
            format!(", in {}{more}", doc.called(first))
        }
    }
}

/// Words with a large letter at the start.
pub(crate) fn capital(words: &str) -> String {
    let mut letters = words.chars();
    let first = letters.next().into_iter().flat_map(char::to_uppercase);
    first.chain(letters).collect()
}

/// A stand-in whose picture never came.
pub(crate) struct Lost {
    /// The layers that show it.
    pub places: Vec<Path>,
    /// What it was to be, for agents.
    pub words: String,
}

/// The stand-ins in a design that nobody makes a picture for any more.
pub(crate) fn lost(design: &Design, easel: &Easel) -> Vec<Lost> {
    let doc = design.now().doc;
    let coming = easel.under_way(design);
    let used = doc.references().assets;
    let assets = doc.assets().filter(|asset| used.contains(&asset.id));
    let lost = assets.filter_map(|asset| {
        let is_coming = coming.iter().any(|(id, _)| *id == asset.id);
        let wish = asset.wish().filter(|_| !is_coming)?;
        let places = doc.filled_with(&asset.id);
        let words = format!("{wish}{}", within(&doc, &places));
        Some(Lost { places, words })
    });
    lost.collect()
}

#[cfg(test)]
#[path = "land_tests.rs"]
mod tests;
