//
//  Zoba
//  make.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Turns the elements of a page into pieces, each with its look and its place.

mod bullets;
mod corners;
mod cuts;
mod edges;
mod glyphs;
mod heavy;
mod icons;
mod lettering;
mod lines;
mod look;
mod paint;
mod pictures;
mod room;
mod spread;
mod stand;
mod tone;
mod words;

use std::collections::{BTreeSet, HashMap};

use serde_json::Value as Json;
use zoba_doc::{Rect, css};
use zoba_file::{Asset, Color};
use zoba_view::Studio;

use crate::{
    fonts::{Face, Family, family},
    names,
    piece::{Align, Flow, Hint, Justify, Name, Piece, Side, Track, What},
    read::{Metrics, Reading},
    style::Style,
    tree::{Element, Kid, Shown, Text, Way},
};

/// The most looks of letters whose fonts are asked for.
const FACES: usize = 150;

/// How much larger than on the page something is, and where that puts it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Lens {
    pub scale: f64,
    pub x: f64,
    pub y: f64,
}

impl Lens {
    /// As it is.
    pub const PLAIN: Self = Self {
        scale: 1.0,
        x: 0.0,
        y: 0.0,
    };

    pub fn rect(&self, own: &Rect) -> Rect {
        Rect::new(
            own.x.mul_add(self.scale, self.x),
            own.y.mul_add(self.scale, self.y),
            own.w * self.scale,
            own.h * self.scale,
        )
    }
}

/// What tells one font on a page from another.
type Look = [String; 4];

/// Makes pieces of a page, and gathers what they need.
pub(crate) struct Maker<'a> {
    reading: &'a Reading<'a>,
    studio: &'a Studio,
    /// The font that is really used for each look of letters.
    faces: HashMap<Look, Face>,
    /// How wide a space is in each look of letters, with what styles add.
    spaces: HashMap<(Look, [String; 2]), f64>,
    /// How high letters and their lines are.
    metrics: HashMap<Look, Metrics>,
    /// How heavy the fonts are that take the place of others.
    heavy: HashMap<heavy::Cut, f64>,
    /// How much further apart letters stand than the page says, by their
    /// voice.
    spread: HashMap<String, f64>,
    /// Which fonts have small capitals of their own.
    capitals: HashMap<heavy::Cut, bool>,
    pub assets: Vec<Asset>,
    /// The pictures by their addresses, and those that aren't to be had.
    pictures: HashMap<String, Option<pictures::Kept>>,
    /// Those that nothing has asked for yet.
    ready: HashMap<String, Option<Asset>>,
    /// What pictures became through filters.
    toned: HashMap<String, Option<String>>,
    pub notes: BTreeSet<String>,
    shots: usize,
    /// Signs from fonts of icons as SVGs, by what tells them apart.
    glyphs: HashMap<String, Option<String>>,
    /// The paints that letters let through, with the box those are for.
    under: Vec<(Vec<Json>, Rect)>,
    /// What lines go around, of everything that they stand in.
    rooms: Vec<room::Room>,
    /// In how many turned elements this is. Where things in those are says
    /// little about where they are seen.
    turns: usize,
}

/// The texts in an element that stay texts. Letters that are icons need no font
/// that Zoba has.
fn written<'t>(own: &'t Element, to: &mut Vec<&'t Text>) {
    if own.extra.shown != Shown::Layers || icons::lettered(own).is_some() {
        return;
    }
    for kid in &own.kids {
        match kid {
            Kid::Text(own) => to.push(own),
            Kid::Element(own) => written(own, to),
        }
    }
}

fn look_of(style: &Style) -> Look {
    ["font-family", "font-weight", "font-style", "font-size"].map(|name| style.get(name).to_owned())
}

impl<'a> Maker<'a> {
    pub fn new(reading: &'a Reading<'a>, studio: &'a Studio) -> Self {
        let mut texts = Vec::new();
        written(&reading.root, &mut texts);
        // The text of each look with the most letters tells its font. A sign
        // alone often comes from another one.
        let mut looks: HashMap<Look, (usize, i64)> = HashMap::new();
        for text in &texts {
            let count = spread::usual(text);
            let own = looks.entry(look_of(&text.style));
            let own = own.or_insert((count, text.node));
            if count > own.0 {
                *own = (count, text.node);
            }
        }
        let looks: HashMap<Look, i64> = looks
            .into_iter()
            .map(|(look, (_, node))| (look, node))
            .collect();
        let mut nodes: Vec<i64> = looks.values().copied().collect();
        nodes.sort_unstable();
        nodes.dedup();
        nodes.truncate(FACES);
        let found = reading.faces(&nodes);
        let faces = looks
            .into_iter()
            .filter_map(|(look, node)| Some((look, found.get(&node)?.clone())))
            .collect();
        let mut own = Self {
            reading,
            studio,
            faces,
            spaces: HashMap::new(),
            metrics: HashMap::new(),
            heavy: HashMap::new(),
            spread: HashMap::new(),
            capitals: HashMap::new(),
            assets: Vec::new(),
            pictures: HashMap::new(),
            ready: pictures::gathered(reading),
            toned: HashMap::new(),
            notes: BTreeSet::new(),
            shots: 0,
            glyphs: HashMap::new(),
            under: Vec::new(),
            rooms: Vec::new(),
            turns: 0,
        };
        own.weigh(&texts);
        own.measure(&texts);
        own
    }

    /// Notes something that the layers don't show as the page does.
    fn note(&mut self, words: &str) {
        self.notes.insert(words.to_owned());
    }

    /// The family of some letters, and the size they are drawn for, where
    /// their font has one for each.
    fn family(&mut self, style: &Style) -> (Family, Option<f64>) {
        let face = self.faces.get(&look_of(style)).cloned();
        let face = face.as_ref();
        let found = family(face, style.get("font-family"));
        if let Some(missing) = &found.missing {
            let name = &found.name;
            self.note(&format!(
                "the font {missing}, which Zoba doesn't have: {name} stands in"
            ));
        }
        // Those of the Mac follow the size of the letters by themselves.
        let optical = face.filter(|face| face.is_own).and_then(Face::optical_size);
        (found, optical.filter(|own| (own - 14.0).abs() > 0.05))
    }

    /// Whether something is beside the page, where nobody gets to see it.
    fn is_beyond(&self, rect: &Rect) -> bool {
        let about = &self.reading.about;
        let (wide, high) = (
            about.size.0.max(about.screen.0),
            about.size.1.max(about.screen.1),
        );
        let is_out =
            rect.right() <= 0.0 || rect.bottom() <= 0.0 || rect.x >= wide || rect.y >= high;
        is_out && self.turns == 0
    }

    /// An element with everything in it. Nothing for one that can't be seen.
    pub fn element(&mut self, own: &Element, holder: Option<&Element>, lens: Lens) -> Vec<Piece> {
        if is_gone(own) {
            return Vec::new();
        }
        let style = &own.style;
        let Some((rect, lens, turn)) = turned(own, lens) else {
            return Vec::new();
        };
        if let Some(bullet) = holder.and_then(|holder| self.bullet(own, holder, lens)) {
            return vec![bullet];
        }
        let mut piece = Piece {
            rect,
            name: names::name(own),
            about: names::about(own),
            paint: own.paint,
            is_free: holder.is_some() && style.is_free(),
            hint: hint(own, holder, lens.scale),
            ..Piece::default()
        };
        let is_seen = style.is_seen();
        let mut ground = paint::Ground::default();
        if is_seen {
            ground = self.dress(own, lens, &mut piece);
        } else {
            look::fade(style, &mut piece);
        }
        let (mut oval, over) = (ground.oval.take(), ground.over.take());
        let lettered = icons::lettered(own).filter(|_| is_seen);
        let is_stencil = is_seen && self.stencil(own, lens, &mut piece);
        // A picture of it is without what its clip and masks hide already.
        let is_shot = own.extra.shown == Shown::Picture;
        let is_cut = is_shot || is_stencil;
        if is_cut || lettered.is_some() {
            oval = None;
        }
        let mut under = Vec::new();
        let made = if is_stencil {
            true
        } else if is_shot {
            is_seen && self.pictured(own, lens, &mut piece)
        } else if let Some(mut keys) = lettered {
            // A letter of a font of icons stands in the middle of its line.
            let side = own.style.number("font-size") * lens.scale;
            let (x, y) = (
                f64::midpoint(rect.x, rect.right()),
                f64::midpoint(rect.y, rect.bottom()),
            );
            piece.rect = Rect::new(x - side / 2.0, y - side / 2.0, side, side);
            keys.extend(
                std::mem::take(&mut piece.keys)
                    .into_iter()
                    .filter(|(key, _)| key == "opacity"),
            );
            piece.keys = keys;
            piece.what = What::Layer;
            piece.clips = false;
            (piece.hint.w, piece.hint.h) = (Side::Is, Side::Is);
            true
        } else if own.extra.shown == Shown::Glyph {
            is_seen && self.glyph(own, lens, &mut piece)
        } else if let Some(svg) = &own.extra.svg {
            is_seen && self.svg(own, svg, lens, &mut piece)
        } else if let Some(source) = &own.extra.picture {
            is_seen && self.image(own, source, lens, &mut piece)
        } else {
            let has_letters = !ground.letters.is_empty();
            if has_letters {
                self.under.push((ground.letters, own.rect));
            }
            let mut kids = ground.parts;
            self.turns += usize::from(turn.is_some());
            let (own, flow) = self.held(own, holder, lens);
            self.turns -= usize::from(turn.is_some());
            kids.extend(own);
            if let Some(flow) = flow {
                piece.hint.flow = flow;
            }
            if has_letters {
                self.under.pop();
            }
            (under, kids) = apart(kids, &piece);
            if !kids.is_empty() {
                piece.what = What::Holds(kids);
            }
            true
        };
        if !made || (holder.is_some() && turn.is_none() && self.is_beyond(&piece.reach())) {
            return Vec::new();
        }
        if let Some(corners) = oval {
            corners::ovaled(own, &corners, lens, &mut piece);
        }
        let beside = over.and_then(|over| put_over(&mut piece, over));
        if !is_cut {
            let Some(own) = self.cut(own, lens, piece, turn.is_some()) else {
                return Vec::new();
            };
            piece = own;
        }
        if !is_shot {
            self.tone(&mut piece, own.style.get("filter"));
        }
        if let Some((angle, flip)) = turn {
            if angle.abs() > 0.01 {
                piece.set("rotate", crate::piece::number(angle));
            }
            if let Some(flip) = flip {
                piece.set("flip", flip);
            }
        }
        under.push(piece);
        under.extend(beside);
        under
    }

    /// What is in an element, and how it follows each other where the styles
    /// of that aren't all there is to it.
    fn held(
        &mut self,
        own: &Element,
        holder: Option<&Element>,
        lens: Lens,
    ) -> (Vec<Piece>, Option<Flow>) {
        let Some(room) = room::Room::of(own, holder) else {
            return (self.content(own, lens), None);
        };
        self.rooms.push(room);
        let pieces = self.content(own, lens);
        match self.rooms.pop() {
            Some(room) => room.columned(pieces, own, lens),
            None => (pieces, None),
        }
    }

    /// An element that lines go around.
    fn float(&mut self, own: &Element) {
        if let Some(room) = self.rooms.last_mut()
            && !own.style.is("float", "none")
            && !own.style.is_free()
        {
            room.float(own);
        }
    }

    /// What is in an element, in order.
    fn content(&mut self, own: &Element, lens: Lens) -> Vec<Piece> {
        let mut pieces = Vec::new();
        if own.extra.value.is_some() {
            pieces.extend(self.field(own, lens));
            if own.extra.value.as_ref().is_some_and(|value| value.is_list) {
                pieces.push(pictures::arrow(own, lens));
            }
            return pieces;
        }
        // In a row or grid everything stands for itself, and in other boxes
        // letters and what stands among them make lines.
        let display = own.style.get("display");
        let is_spread = display.contains("flex") || display.contains("grid");
        let mut line: Vec<Kid> = Vec::new();
        let mut marker = None;
        for kid in &own.kids {
            let is_beside = match kid {
                Kid::Text(_) => true,
                Kid::Element(kid) => {
                    let is_outside = kid.rect.right() <= own.rect.x + 1.0
                        || kid.rect.x >= own.rect.right() - 1.0;
                    if kid.tag == "::marker" && is_outside {
                        marker = self.element(kid, Some(own), lens).pop();
                        continue;
                    }
                    let is_apart = kid.style.is_free() || !kid.style.is("float", "none");
                    if is_apart {
                        self.float(kid);
                        pieces.extend(self.element(kid, Some(own), lens));
                        continue;
                    }
                    !is_spread && (kid.style.is_inline() || kid.tag == "br")
                }
            };
            if is_beside {
                line.push(kid.clone());
                continue;
            }
            pieces.extend(self.inline(own, &std::mem::take(&mut line), lens, !is_spread));
            if let Kid::Element(kid) = kid {
                pieces.extend(self.element(kid, Some(own), lens));
            }
        }
        pieces.extend(self.inline(own, &line, lens, !is_spread));
        match marker {
            Some(marker) => {
                let (mut under, pieces) = lower(pieces, own.paint);
                under.push(marked(marker, pieces, lens.rect(&own.rect)));
                under
            }
            None => pieces,
        }
    }
}

/// Puts something over everything in a piece. Gives it back when it has to
/// stand beside that, which would cut it off or can't hold anything.
fn put_over(piece: &mut Piece, mut over: Piece) -> Option<Piece> {
    fn last(own: &Piece) -> i64 {
        own.kids().iter().map(last).fold(own.paint, i64::max)
    }
    over.paint = last(piece) + 1;
    match &mut piece.what {
        What::Holds(kids) if !piece.clips => kids.push(over),
        What::Box if !piece.clips => piece.what = What::Holds(vec![over]),
        _ => return Some(over),
    }
    None
}

/// What is painted before something, and the rest.
fn lower(pieces: Vec<Piece>, paint: i64) -> (Vec<Piece>, Vec<Piece>) {
    pieces.into_iter().partition(|own| own.paint < paint)
}

/// Takes out what is painted before the box that it is in: it lies under that,
/// where one can see it at all.
fn apart(kids: Vec<Piece>, own: &Piece) -> (Vec<Piece>, Vec<Piece>) {
    let shows = |key: &str| own.keys.contains_key(key);
    if !["fill", "stroke", "effects"].into_iter().any(shows) {
        return (Vec::new(), kids);
    }
    let (under, mut kids) = lower(kids, own.paint);
    let is_solid = own.keys.get("fill").and_then(Json::as_str);
    let is_solid = is_solid.and_then(|own| own.parse::<Color>().ok());
    let is_solid = is_solid.is_some_and(|own| own.a == u8::MAX);
    let is_inside = |kid: &Piece| own.rect.union(&kid.reach()) == own.rect;
    let mut out = Vec::new();
    for (at, mut kid) in under.into_iter().enumerate() {
        if own.clips && !is_inside(&kid) {
            // What this hides of it, it would hide no longer.
            if !is_solid {
                kids.insert(at.min(kids.len()), kid);
            }
            continue;
        }
        kid.is_free = true;
        (kid.hint.w, kid.hint.h) = (Side::Is, Side::Is);
        kid.hint.ends = (false, false);
        out.push(kid);
    }
    (out, kids)
}

/// The sign of a list's item beside what is in it.
fn marked(marker: Piece, mut pieces: Vec<Piece>, rect: Rect) -> Piece {
    let own = if pieces.len() == 1 {
        pieces.remove(0)
    } else {
        Piece {
            rect,
            paint: marker.paint,
            hint: Hint {
                w: Side::Fill,
                ..Hint::default()
            },
            name: Name::new("Item", 1),
            what: What::Holds(pieces),
            ..Piece::default()
        }
    };
    Piece {
        rect: rect.union(&marker.rect),
        paint: marker.paint,
        name: Name::new("Item", 1),
        hint: Hint {
            flow: Flow::Row {
                wraps: false,
                justify: Justify::Start,
            },
            w: Side::Fill,
            ..Hint::default()
        },
        what: What::Holds(vec![marker, own]),
        ..Piece::default()
    }
}

/// Whether nothing of an element can be seen, nor of what is in it.
fn is_gone(own: &Element) -> bool {
    let opacity = own.style.get("opacity").parse::<f64>();
    opacity.is_ok_and(|own| own < 0.004) || is_hidden(own)
}

/// Whether an element is only there for those who don't see the page.
fn is_hidden(own: &Element) -> bool {
    let rect = own.rect;
    let is_tiny = rect.w <= 1.0 && rect.h <= 1.0;
    if is_tiny && own.style.clips() {
        return true;
    }
    let clip = own.style.get("clip-path");
    if clip.starts_with("inset(50%") || clip.starts_with("inset(100%") {
        return true;
    }
    // A box without any room hides everything, if it hides anything.
    (rect.w < 0.5 || rect.h < 0.5) && own.style.clips()
}

/// How something is turned, in degrees, and which way it is flipped.
type Turn = Option<(f64, Option<&'static str>)>;

/// The box of an element before it is turned, what is seen through it, and how
/// it is turned. None when it is made so small that it is gone.
fn turned(own: &Element, lens: Lens) -> Option<(Rect, Lens, Turn)> {
    let plain = lens.rect(&own.rect);
    let Some(Way::By(way)) = &own.extra.way else {
        return Some((plain, lens, None));
    };
    let [a, b, c, d, e, f, ox, oy] = *way;
    let across = a.hypot(b);
    let down = if across > 0.0 {
        a.mul_add(d, -(b * c)) / across
    } else {
        0.0
    };
    if across < 0.004 || down.abs() < 0.004 {
        return None;
    }
    let mut angle = b.atan2(a).to_degrees();
    let mut flip = None;
    if down < 0.0 {
        flip = Some("y");
        if angle.abs() > 90.0 {
            angle -= angle.signum() * 180.0;
            flip = Some("x");
        }
    }
    let rect = own.rect;
    let middle = (rect.w / 2.0 - ox, rect.h / 2.0 - oy);
    let to = (
        a.mul_add(middle.0, c * middle.1) + e + ox + rect.x,
        b.mul_add(middle.0, d * middle.1) + f + oy + rect.y,
    );
    let (w, h) = (rect.w * across, rect.h * down.abs());
    let place = lens.rect(&Rect::new(to.0 - w / 2.0, to.1 - h / 2.0, w, h));
    let scale = lens.scale * across.min(down.abs());
    let inner = Lens {
        scale,
        x: rect.x.mul_add(-scale, place.x),
        y: rect.y.mul_add(-scale, place.y),
    };
    let is_turned = angle.abs() > 0.01 || flip.is_some();
    Some((place, inner, is_turned.then_some((angle, flip))))
}

/// What the browser was told about the size and layout of an element.
fn hint(own: &Element, holder: Option<&Element>, scale: f64) -> Hint {
    let style = &own.style;
    let (border, padding) = (style.borders(), style.padding());
    let mut inside = [0.0; 4];
    for (at, side) in inside.iter_mut().enumerate() {
        *side = (border[at] + padding[at]) * scale;
    }
    let display = holder.map_or("block", |own| own.style.get("display"));
    let is_flex = display.contains("flex");
    let is_down = holder.is_some_and(|own| own.style.get("flex-direction").starts_with("column"));
    let grows = if is_flex {
        style.number("flex-grow")
    } else {
        0.0
    };
    let said = |name: &str| own.said(name);
    let side = |name: &str, usual: Side| match said(name) {
        "" => usual,
        "100%" | "stretch" | "-webkit-fill-available" => Side::Fill,
        "fit-content" | "max-content" | "min-content" => Side::Hug,
        _ => Side::Is,
    };
    let is_held = |a: &str, b: &str| !said(a).is_empty() && !said(b).is_empty();
    let stretched = |own: &str, all: &str| {
        let is_stretch = |value: &str| matches!(value, "normal" | "stretch" | "");
        match style.get(own) {
            "auto" | "" => holder.is_none_or(|holder| is_stretch(holder.style.get(all))),
            own => is_stretch(own),
        }
    };
    let filled = |is_filled: bool| if is_filled { Side::Fill } else { Side::Hug };
    let is_apart = !style.is("float", "none") || style.is_inline() || style.is("display", "table");
    let (w, h) = if style.is_free() {
        (
            filled(is_held("left", "right")),
            filled(is_held("top", "bottom")),
        )
    } else if is_flex && !is_down {
        (
            filled(grows > 0.0),
            filled(stretched("align-self", "align-items")),
        )
    } else if is_flex {
        (
            filled(stretched("align-self", "align-items")),
            filled(grows > 0.0),
        )
    } else if display.contains("grid") {
        (
            filled(stretched("justify-self", "justify-items")),
            filled(stretched("align-self", "align-items")),
        )
    } else {
        (filled(!is_apart), Side::Hug)
    };
    let limit = |name: &str, size: f64| {
        let own = css::length(said(name), 16.0).filter(|own| (own - size).abs() < 0.75);
        own.map(|own| own * scale)
    };
    let has = |name: &str| !said(name).is_empty();
    Hint {
        flow: flow(own),
        w: side("width", w),
        h: side("height", h),
        most: limit("max-width", own.rect.w),
        least: limit("min-height", own.rect.h),
        grows,
        padding: inside,
        ends: (has("right") && !has("left"), has("bottom") && !has("top")),
        align: match style.get("align-items") {
            "center" => Some(Align::Center),
            "flex-end" | "end" => Some(Align::End),
            "flex-start" | "start" => Some(Align::Start),
            own if own.contains("baseline") => Some(Align::Baseline),
            _ => None,
        },
        span: (span(style, "column"), span(style, "row")),
    }
}

/// How many columns or rows of a grid something takes, as far as it says so.
fn span(style: &Style, what: &str) -> usize {
    let (start, end) = (
        style.get(&format!("grid-{what}-start")),
        style.get(&format!("grid-{what}-end")),
    );
    let told = |own: &str| own.strip_prefix("span ").and_then(|own| own.parse().ok());
    let line = |own: &str| own.parse::<usize>().ok();
    match (line(start), line(end)) {
        (Some(start), Some(end)) if end > start => end - start,
        _ => told(start).or_else(|| told(end)).unwrap_or(1),
    }
}

/// How things in an element follow each other.
fn flow(own: &Element) -> Flow {
    let style = &own.style;
    let display = style.get("display");
    let justify = match style.get("justify-content") {
        "center" => Justify::Center,
        "flex-end" | "end" | "right" => Justify::End,
        "space-between" => Justify::Between,
        "space-around" => Justify::Around,
        "space-evenly" => Justify::Evenly,
        _ => Justify::Start,
    };
    if display.contains("flex") {
        return if style.get("flex-direction").starts_with("column") {
            Flow::Column { justify }
        } else {
            let wraps = style.get("flex-wrap").starts_with("wrap");
            Flow::Row { wraps, justify }
        };
    }
    if display.contains("grid") {
        let gap = style.number("column-gap");
        return Flow::Grid {
            columns: tracks(own),
            gap,
        };
    }
    Flow::Block
}

/// The columns of a grid: as wide as its styles say, or as they came out.
fn tracks(own: &Element) -> Vec<(Track, f64)> {
    let used: Vec<f64> = css::split(own.style.get("grid-template-columns"), ' ')
        .into_iter()
        .filter_map(|own| css::length(own, 16.0))
        .collect();
    let mut told = Vec::new();
    for word in css::split(own.said("grid-template-columns"), ' ') {
        let inside = word
            .strip_prefix("repeat(")
            .and_then(|own| own.strip_suffix(')'));
        let Some((count, inner)) = inside.and_then(|own| own.split_once(',')) else {
            told.push(track(word));
            continue;
        };
        let inner: Vec<Option<Track>> = css::split(inner, ' ').into_iter().map(track).collect();
        // As many as there is room for.
        let count = count
            .trim()
            .parse()
            .unwrap_or(used.len() / inner.len().max(1));
        told.extend(std::iter::repeat_n(inner, count.min(200)).flatten());
    }
    if told.len() == used.len()
        && let Some(told) = told.into_iter().collect::<Option<Vec<_>>>()
    {
        return told.into_iter().zip(used).collect();
    }
    let is_even = used.iter().all(|own| (own - used[0]).abs() < 1.0);
    let track = |own: f64| {
        if is_even {
            Track::Share(1.0)
        } else {
            Track::Is(own)
        }
    };
    used.iter().map(|own| (track(*own), *own)).collect()
}

fn track(word: &str) -> Option<Track> {
    if let Some(inside) = word
        .strip_prefix("minmax(")
        .and_then(|own| own.strip_suffix(')'))
    {
        // What it may be at most decides, unless it is only as wide as its
        // content.
        return track(inside.split_once(',')?.1.trim());
    }
    if let Some(share) = word.strip_suffix("fr") {
        return share.trim().parse().ok().map(Track::Share);
    }
    match word {
        "auto" => Some(Track::Share(1.0)),
        "min-content" | "max-content" => Some(Track::Hug),
        own => css::length(own, 16.0).map(Track::Is),
    }
}

#[cfg(test)]
#[path = "make_tests.rs"]
mod tests;
