//
//  Zoba
//  words.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What stands in lines on a page: letters, and boxes between them.
//!
//! Lines of nothing but letters are one text, which breaks where the browser
//! broke it. A line with boxes in it, such as icons or keys to press, becomes
//! a row of texts and boxes.

use serde_json::{Value as Json, json};
use zoba_doc::{Rect, css};
use zoba_file::JsonMap;

use super::{Lens, Maker, heavy::cut_of, look, lower, paint, spread::voice};
use crate::{
    piece::{Align, Flow, Hint, Justify, Name, Piece, Side, What, Words, number},
    style::Style,
    tree::{Element, Kid, Slice, Text},
};

/// Something that stands in a line.
#[derive(Clone, Debug)]
enum Item<'a> {
    Letters(Letters<'a>),
    /// Where a line ends because the page says so.
    Break,
    Box(Element),
}

/// Some letters on one line.
#[derive(Clone, Copy, Debug)]
struct Letters<'a> {
    text: &'a Text,
    slice: Slice,
    link: Option<&'a str>,
    /// How much of them is seen, through what they are in.
    opacity: f64,
}

/// One line of what stands in lines.
#[derive(Clone, Debug, Default)]
struct Line<'a> {
    items: Vec<Item<'a>>,
    /// Whether the page says that it ends here.
    is_ended: bool,
}

impl Item<'_> {
    fn rect(&self) -> Option<Rect> {
        match self {
            Self::Letters(own) => Some(own.slice.rect),
            Self::Box(own) => Some(own.rect),
            Self::Break => None,
        }
    }
}

const fn is_space(unit: u16) -> bool {
    matches!(unit, 0x20 | 0x09 | 0x0A | 0x0D | 0x0C)
}

/// The spaces that go away where a line starts or ends. Those that hold words
/// together stay.
const SPACES: [char; 5] = [' ', '\t', '\n', '\r', '\x0C'];

/// Whether a letter is a sign that only one font knows.
const fn is_sign(own: char) -> bool {
    matches!(own, '\u{E000}'..='\u{F8FF}' | '\u{F0000}'..='\u{10FFFD}')
}

/// Whether nobody sees a letter: a space, or one that only holds others
/// together or keeps them apart.
fn is_unseen(own: char) -> bool {
    own.is_whitespace()
        || matches!(
            own,
            '\u{200B}'..='\u{200F}' | '\u{2060}' | '\u{FEFF}' | '\u{AD}'
        )
}

/// Whether line breaks and spaces in the code of a page are seen.
fn keeps_spaces(style: &Style) -> bool {
    !matches!(style.get("white-space-collapse"), "collapse" | "")
}

/// Whether an element in a line is only there for how its letters look.
fn is_plain(own: &Element) -> bool {
    let style = &own.style;
    let sides = [
        "padding-left",
        "padding-right",
        "margin-left",
        "margin-right",
    ];
    let room: f64 = sides.iter().map(|side| style.number(side).abs()).sum();
    style.is("display", "inline")
        && own.extra.svg.is_none()
        && own.extra.picture.is_none()
        && own.extra.value.is_none()
        && !own.extra.shot
        && own.extra.way.is_none()
        && room < 1.0
        && !is_seen(style)
        && matches!(style.get("vertical-align"), "baseline" | "" | "middle")
}

/// Whether the box of something can be seen.
fn is_seen(style: &Style) -> bool {
    let has_color = style.color("background-color").is_some_and(|own| own.a > 0);
    let is_letters = style.is("background-clip", "text");
    ((has_color || !matches!(style.get("background-image"), "none" | "")) && !is_letters)
        || style.borders().iter().any(|own| *own > 0.0)
        || !matches!(style.get("box-shadow"), "none" | "")
        || !matches!(style.get("filter"), "none" | "")
}

/// The part of an element that is on one line, with its box there.
fn on_line(own: &Element, line: &Rect) -> Option<Element> {
    fn cut(own: &Element, line: &Rect) -> Option<Element> {
        let is_here = |rect: &Rect| {
            let middle = rect.y + rect.h / 2.0;
            middle > line.y && middle < line.bottom()
        };
        let mut part = Element {
            kids: Vec::new(),
            ..own.clone()
        };
        for kid in &own.kids {
            match kid {
                Kid::Element(kid) => {
                    part.kids.extend(cut(kid, line).map(Kid::Element));
                }
                Kid::Text(text) => {
                    let mut text = text.clone();
                    text.slices.retain(|own| is_here(&own.rect));
                    if !text.slices.is_empty() {
                        part.kids.push(Kid::Text(text));
                    }
                }
            }
        }
        if part.kids.is_empty() {
            return is_here(&own.rect)
                .then_some(part)
                .filter(|_| own.kids.is_empty());
        }
        Some(part)
    }
    fn bounds(own: &Element) -> Option<Rect> {
        let rects = own.kids.iter().flat_map(|kid| match kid {
            Kid::Element(own) => bounds(own).into_iter().collect::<Vec<_>>(),
            Kid::Text(text) => text.slices.iter().map(|own| own.rect).collect(),
        });
        rects.reduce(|all, own| all.union(&own)).or(Some(own.rect))
    }
    let mut part = cut(own, line)?;
    let inner = bounds(&part)?;
    let style = &own.style;
    let (border, padding) = (style.borders(), style.padding());
    let side = |at: usize| border[at] + padding[at];
    // Only the first part has the left side, and only the last the right one.
    let is_first = (inner.x - own.rect.x).abs() < side(3) + 1.0;
    let is_last = (own.rect.right() - inner.right()).abs() < side(1) + 1.0;
    let left = if is_first { side(3) } else { 0.0 };
    let right = if is_last { side(1) } else { 0.0 };
    part.rect = Rect::new(
        inner.x - left,
        inner.y - side(0),
        inner.w + left + right,
        inner.h + side(0) + side(2),
    );
    Some(part)
}

/// The lines that an element in a line goes over.
fn bands(own: &Element) -> Vec<Rect> {
    let mut rects: Vec<Rect> = Vec::new();
    own.walk(&mut |one| {
        for kid in &one.kids {
            if let Kid::Text(text) = kid {
                rects.extend(text.slices.iter().map(|own| own.rect));
            }
        }
    });
    let mut bands: Vec<Rect> = Vec::new();
    for rect in rects {
        match bands.last_mut() {
            Some(band) if overlap(band, &rect) > 0.4 => *band = band.union(&rect),
            _ => bands.push(rect),
        }
    }
    bands
}

/// How much of the lower of two boxes is beside the other, from top to
/// bottom.
fn overlap(a: &Rect, b: &Rect) -> f64 {
    let both = a.bottom().min(b.bottom()) - a.y.max(b.y);
    both / a.h.min(b.h).max(1e-6)
}

/// What stands in lines, and what is only written among it: that has a place
/// of its own, or floats.
#[derive(Default)]
struct Gathered<'a> {
    items: Vec<Item<'a>>,
    apart: Vec<&'a Element>,
}

/// Puts what stands in lines in order, through elements that only say how
/// letters look.
fn gather<'a>(kids: &'a [Kid], link: Option<&'a str>, opacity: f64, all: &mut Gathered<'a>) {
    for kid in kids {
        let to = &mut all.items;
        match kid {
            Kid::Element(own) if own.style.is_free() || !own.style.is("float", "none") => {
                all.apart.push(own);
            }
            Kid::Text(text) => to.extend(text.slices.iter().map(|slice| {
                Item::Letters(Letters {
                    text,
                    slice: *slice,
                    link,
                    opacity,
                })
            })),
            Kid::Element(own) if own.tag == "br" => to.push(Item::Break),
            Kid::Element(own) if is_plain(own) => {
                let address = own.attribute("href").filter(|_| own.tag == "a");
                let faded = own.style.get("opacity").parse().unwrap_or(1.0);
                gather(&own.kids, address.or(link), opacity * faded, all);
            }
            Kid::Element(own) => {
                let bands = bands(own);
                if own.style.is("display", "inline") && bands.len() > 1 {
                    let parts = bands.iter().filter_map(|band| on_line(own, band));
                    to.extend(parts.map(Item::Box));
                } else {
                    to.push(Item::Box(own.clone()));
                }
            }
        }
    }
}

/// Sorts what stands in lines into them.
fn lines(items: Vec<Item<'_>>) -> Vec<Line<'_>> {
    let mut lines: Vec<Line<'_>> = vec![Line::default()];
    let mut band: Option<Rect> = None;
    for item in items {
        let Some(line) = lines.last_mut() else { break };
        let Some(rect) = item.rect() else {
            line.is_ended = true;
            band = None;
            lines.push(Line::default());
            continue;
        };
        let is_break = |letters: &Letters<'_>| {
            let units = &letters.text.shown[letters.slice.start..letters.slice.end];
            keeps_spaces(&letters.text.style) && units == [0x0A]
        };
        if matches!(&item, Item::Letters(own) if is_break(own)) {
            line.is_ended = true;
            band = None;
            lines.push(Line::default());
            continue;
        }
        let is_beside = band.is_none_or(|band| {
            overlap(&band, &rect) > 0.3 && rect.x > band.right() - rect.w.max(1.0) - 1.0
        });
        if is_beside {
            band = Some(band.map_or(rect, |band| band.union(&rect)));
            line.items.push(item);
        } else {
            band = Some(rect);
            lines.push(Line {
                items: vec![item],
                is_ended: false,
            });
        }
    }
    while lines.last().is_some_and(|line| line.items.is_empty()) {
        lines.pop();
    }
    lines
}

impl<'a> Line<'a> {
    /// Its letters, when it has nothing else.
    fn letters(&self) -> Option<Vec<Letters<'a>>> {
        self.items
            .iter()
            .map(|item| match item {
                Item::Letters(own) => Some(*own),
                _ => None,
            })
            .collect()
    }

    fn rect(&self) -> Rect {
        let rects = self.items.iter().filter_map(Item::rect);
        rects.reduce(|all, own| all.union(&own)).unwrap_or_default()
    }
}

/// How high the line of some letters is, and where it starts.
fn line_of(letters: &Letters<'_>, usual: Option<f64>) -> (f64, f64) {
    let rect = letters.slice.rect;
    let own = css::length(letters.text.style.get("line-height"), 16.0);
    let height = match (own, usual) {
        (Some(own), Some(usual)) => own.max(usual),
        (Some(own), None) => own,
        (None, Some(usual)) => usual.max(rect.h),
        (None, None) => rect.h,
    };
    // Browsers put the room that is left half above the letters, and round it.
    (rect.y - ((height - rect.h) / 2.0).floor(), height)
}

/// Text on its way to being one: runs, and what joins them.
#[derive(Default)]
struct Joined {
    runs: Vec<(String, JsonMap)>,
    breaks: Vec<usize>,
    length: usize,
}

impl Joined {
    fn push(&mut self, text: &str, style: JsonMap) {
        self.length += text.len();
        match self.runs.last_mut() {
            Some((last, own)) if *own == style => last.push_str(text),
            _ => self.runs.push((text.to_owned(), style)),
        }
    }

    /// Adds something in the style of what is before it.
    fn add(&mut self, text: &str) {
        if let Some((last, _)) = self.runs.last_mut() {
            last.push_str(text);
            self.length += text.len();
        }
    }
}

/// The letters of a slice as they are written.
fn written(letters: &Letters<'_>) -> String {
    let own = &letters.text.written;
    let units = own.get(letters.slice.start..letters.slice.end);
    let text = String::from_utf16_lossy(units.unwrap_or_default());
    let text = text.replace('\u{AD}', "");
    if keeps_spaces(&letters.text.style) {
        text.replace('\t', "    ")
    } else {
        text.replace(['\n', '\t', '\r'], " ")
    }
}

/// Whether there is a space between two parts of a text that a new line took
/// the place of.
fn has_space_between(before: &Letters<'_>, after: &Letters<'_>) -> bool {
    let (end, start) = (before.slice.end, after.slice.start);
    let any = |units: Option<&[u16]>| units.is_some_and(|own| own.iter().copied().any(is_space));
    let (first, second) = (&before.text.shown, &after.text.shown);
    let ends_with_one = end > before.slice.start && is_space(first[end - 1]);
    if ends_with_one {
        return false;
    }
    if std::ptr::eq(before.text, after.text) {
        any(first.get(end..start))
    } else {
        after.text.is_apart || any(first.get(end..)) || any(second.get(..start))
    }
}

impl Maker<'_> {
    /// What stands in lines in an element, as pieces: the words and boxes of a
    /// single line, or one piece for each paragraph and line. `holder` is what
    /// they stand in, and `is_alone` whether they have its whole width.
    pub(super) fn inline(
        &mut self,
        holder: &Element,
        kids: &[Kid],
        lens: Lens,
        is_alone: bool,
    ) -> Vec<Piece> {
        let mut gathered = Gathered::default();
        gather(kids, None, 1.0, &mut gathered);
        let mut pieces = Vec::new();
        for own in gathered.apart {
            self.float(own);
            pieces.extend(self.element(own, Some(holder), lens));
        }
        let mut items = gathered.items;
        items.retain(|item| match item {
            Item::Letters(own) => own.text.style.is_seen(),
            _ => true,
        });
        let lines = lines(items);
        // Spaces alone, between two boxes for example, say nothing.
        let is_blank = |line: &Line<'_>| {
            let letters = line.letters();
            letters.is_some_and(|all| all.iter().all(|own| written(own).trim().is_empty()))
        };
        if lines.iter().all(is_blank) {
            return pieces;
        }
        let is_all = lines.iter().all(|line| line.letters().is_some());
        if is_all {
            let lines: Vec<_> = lines
                .iter()
                .filter_map(|line| Some((line.letters()?, line.is_ended)))
                .collect();
            pieces.extend(self.paragraphs(holder, &lines, lens, is_alone));
            return pieces;
        }
        let is_one = lines.iter().filter(|line| !is_blank(line)).count() == 1;
        let mut plain: Vec<(Vec<Letters<'_>>, bool)> = Vec::new();
        for line in &lines {
            if let Some(letters) = line.letters() {
                plain.push((letters, line.is_ended));
                continue;
            }
            pieces.extend(self.paragraphs(holder, &std::mem::take(&mut plain), lens, true));
            let parts = self.line(holder, line, lens);
            if is_one {
                pieces.extend(parts);
            } else {
                pieces.extend(self.row(holder, line, parts, lens));
            }
        }
        pieces.extend(self.paragraphs(holder, &plain, lens, true));
        pieces
    }

    /// One line among several, as a row.
    fn row(&self, holder: &Element, line: &Line<'_>, parts: Vec<Piece>, lens: Lens) -> Vec<Piece> {
        // What lies under the box that holds the line isn't in line.
        let (mut pieces, mut parts) = lower(parts, holder.paint);
        if parts.len() < 2 {
            pieces.append(&mut parts);
            return pieces;
        }
        let rect = line.rect();
        let (left, right) = self.band(holder, &rect);
        pieces.push(Piece {
            rect: lens.rect(&Rect::new(left, rect.y, right - left, rect.h)),
            name: Name::new("Line", 1),
            paint: holder.paint,
            hint: Hint {
                flow: Flow::Row {
                    wraps: false,
                    justify: Justify::Start,
                },
                w: Side::Fill,
                ..Hint::default()
            },
            what: What::Holds(parts),
            ..Piece::default()
        });
        pieces
    }

    /// The words and boxes of one line.
    fn line(&mut self, holder: &Element, line: &Line<'_>, lens: Lens) -> Vec<Piece> {
        let mut parts = Vec::new();
        let mut letters: Vec<Letters<'_>> = Vec::new();
        for item in &line.items {
            match item {
                Item::Letters(own) => letters.push(*own),
                Item::Box(own) => {
                    let words = [(std::mem::take(&mut letters), false)];
                    parts.extend(self.paragraphs(holder, &words, lens, false));
                    parts.extend(self.element(own, Some(holder), lens));
                }
                Item::Break => {}
            }
        }
        parts.extend(self.paragraphs(holder, &[(letters, false)], lens, false));
        parts
    }

    /// Where a line in something may start, and where it has to end.
    fn band(&self, holder: &Element, line: &Rect) -> (f64, f64) {
        let room = holder.room();
        let own = self.rooms.last();
        own.map_or((room.x, room.right()), |own| own.band(&room, line))
    }

    /// Lines of letters as texts: one, unless they aren't evenly far apart or
    /// go around something. `is_alone` when they have the whole width that
    /// there is.
    fn paragraphs(
        &mut self,
        holder: &Element,
        lines: &[(Vec<Letters<'_>>, bool)],
        lens: Lens,
        is_alone: bool,
    ) -> Vec<Piece> {
        let usual = css::length(holder.style.get("line-height"), 16.0);
        let usual = usual.filter(|_| !holder.tag.starts_with("::"));
        let measured = |letters: &[Letters<'_>]| {
            let own = letters.iter().map(|own| line_of(own, usual));
            let own = own.max_by(|a, b| a.1.total_cmp(&b.1))?;
            let rects = letters.iter().map(|own| own.slice.rect);
            let ink = rects.reduce(|all, own| all.union(&own))?;
            let line = Rect::new(ink.x, own.0, ink.w, own.1);
            let band = is_alone.then(|| self.band(holder, &line));
            Some((own.0, own.1, band))
        };
        let is_same = |a: Option<(f64, f64)>, b: Option<(f64, f64)>| match (a, b) {
            (Some(a), Some(b)) => (a.0 - b.0).abs() <= 1.0 && (a.1 - b.1).abs() <= 1.0,
            _ => true,
        };
        let mut ranges = Vec::new();
        let mut at = 0;
        while at < lines.len() {
            // An empty line has nothing to measure, and goes with the others.
            let Some((top, height, band)) = measured(&lines[at].0) else {
                at += 1;
                continue;
            };
            let mut end = at + 1;
            let mut pitch = height;
            let (mut count, mut last) = (1.0, top);
            while end < lines.len() {
                let Some((next, high, room)) = measured(&lines[end].0) else {
                    end += 1;
                    count += 1.0;
                    continue;
                };
                let step = next - last;
                let is_even = if end == at + 1 && usual.is_none() {
                    (step - pitch).abs() <= height * 0.2
                } else {
                    (step - pitch * count).abs() <= 1.0 && (high - height).abs() <= 1.0
                };
                if !is_even || !is_same(band, room) {
                    break;
                }
                if end == at + 1 && usual.is_none() {
                    pitch = step;
                }
                (count, last) = (1.0, next);
                end += 1;
            }
            // Empty lines at the end belong to nothing.
            let mut upto = end;
            while upto > at + 1 && lines[upto - 1].0.is_empty() {
                upto -= 1;
            }
            ranges.push((at..upto, (top, pitch), band));
            at = end;
        }
        let texts = ranges
            .into_iter()
            .filter_map(|(own, places, band)| self.text(holder, &lines[own], places, lens, band));
        texts.collect()
    }

    /// Lines of letters that are evenly far apart, as one text. `band` is where
    /// they may start and have to end, unless other things are beside them.
    fn text(
        &mut self,
        holder: &Element,
        lines: &[(Vec<Letters<'_>>, bool)],
        (top, pitch): (f64, f64),
        lens: Lens,
        band: Option<(f64, f64)>,
    ) -> Option<Piece> {
        let is_alone = band.is_some();
        let mut joined = Joined::default();
        let (mut ink, mut width): (Option<Rect>, f64) = (None, 0.0);
        let mut before: Option<Letters<'_>> = None;
        let mut is_ended = false;
        let mut is_same = true;
        for (at, (letters, ends)) in lines.iter().enumerate() {
            let mut own: Option<Rect> = None;
            for (nth, part) in letters.iter().enumerate() {
                if at > 0 && nth == 0 {
                    if is_ended {
                        joined.add("\n");
                    } else {
                        if before.is_some_and(|before| has_space_between(&before, part)) {
                            joined.add(" ");
                        }
                        joined.breaks.push(joined.length);
                    }
                }
                let (style, is_there) = self.letters(part, pitch, lens);
                is_same &= is_there;
                let mut words = written(part);
                if !is_there && words.contains(is_sign) {
                    // No other font has the signs of this one.
                    words.retain(|own| !is_sign(own));
                    let family = part.text.style.get("font-family");
                    let family = family.split(',').next().unwrap_or_default();
                    let family = family.trim_matches(['"', '\'']);
                    self.note(&format!(
                        "signs of the font {family}, which Zoba doesn't have"
                    ));
                }
                joined.push(&words, style);
                let rect = part.slice.rect;
                own = Some(own.map_or(rect, |own| own.union(&rect)));
                before = Some(*part);
            }
            if letters.is_empty() && at > 0 {
                joined.add("\n");
            }
            is_ended = *ends;
            if let Some(own) = own {
                width = width.max(own.w);
                ink = Some(ink.map_or(own, |ink| ink.union(&own)));
            }
        }
        let ink = ink?;
        let mut runs = joined.runs;
        // Spaces at either end are only there for what was beside them.
        let mut start = 0;
        let is_trimmed = !keeps_spaces(&holder.style);
        if is_trimmed {
            while let Some((first, _)) = runs.first_mut() {
                let own = first.trim_start_matches(SPACES);
                start += first.len() - own.len();
                *first = own.to_owned();
                if !first.is_empty() {
                    break;
                }
                runs.remove(0);
            }
            while let Some((last, _)) = runs.last_mut() {
                last.truncate(last.trim_end_matches(SPACES).len());
                if !last.is_empty() {
                    break;
                }
                runs.pop();
            }
        }
        runs.retain(|(text, _)| !text.is_empty());
        if runs.iter().all(|(text, _)| text.chars().all(is_unseen)) {
            return None;
        }
        let count = lines.len();
        let style = &holder.style;
        let room = holder.room();
        let (left, right) = band.unwrap_or((room.x, room.right()));
        let is_cut = style.is("text-overflow", "ellipsis") && style.clips();
        let clamp = style.get("-webkit-line-clamp").parse::<usize>().ok();
        let wraps = !style.is("text-wrap-mode", "nowrap");
        let most = clamp
            .filter(|most| style.clips() && count > *most)
            .or_else(|| (is_cut && !wraps && ink.w > right - left + 1.0).then_some(1));
        let shown = most.map_or(count, |most| most.min(count));
        #[expect(clippy::cast_precision_loss, reason = "far fewer lines than that")]
        let height = pitch * shown as f64;
        let rect = if is_alone {
            Rect::new(left, top, right - left, height)
        } else {
            let (lead, trail) = if is_trimmed && count == 1 {
                self.ends(&lines[0].0)
            } else {
                (0.0, 0.0)
            };
            width = (width - lead - trail).max(0.0);
            Rect::new(ink.x + lead, top, width, height)
        };
        let align = match (style.get("text-align"), style.get("direction")) {
            _ if !is_alone && count == 1 => Align::Start,
            ("center" | "-webkit-center", _) => Align::Center,
            ("right" | "-webkit-right" | "end", "ltr" | "") | ("start" | "", "rtl") => Align::End,
            ("justify", _) => Align::Stretch,
            ("left" | "-webkit-left" | "start" | "", _) => Align::Start,
            _ => Align::End,
        };
        let first = &lines[0].0.first()?.text.style;
        let shadows = look::text_shadows(first, lens.scale);
        let outline = look::outline(first, lens.scale);
        let words = Words {
            line: pitch * lens.scale,
            breaks: joined
                .breaks
                .iter()
                .map(|own| own - start.min(*own))
                .collect(),
            lines: count,
            width: width * lens.scale,
            wraps,
            most,
            align,
            is_same,
            is_open: false,
            runs: runs
                .into_iter()
                .map(|(text, mut style)| {
                    style.shift_insert(0, "text".to_owned(), json!(text));
                    style
                })
                .collect(),
        };
        let mut piece = Piece {
            what: What::Text(words),
            rect: lens.rect(&rect),
            paint: lines[0].0.first()?.text.paint,
            hint: Hint {
                w: if is_alone { Side::Fill } else { Side::Hug },
                ..Hint::default()
            },
            ..Piece::default()
        };
        if !shadows.is_empty() {
            piece.set("effects", shadows);
        }
        if let Some(outline) = outline {
            piece.set("stroke", outline);
        }
        if let Some((letters, from)) = self.under.last().cloned() {
            let place = paint::shares(&from, &rect);
            let fills: Vec<Json> = letters
                .into_iter()
                .map(|own| {
                    if own.is_object() {
                        paint::refit(own, &place)
                    } else {
                        own
                    }
                })
                .collect();
            if let What::Text(words) = &mut piece.what {
                for run in &mut words.runs {
                    // Only letters that let it through show what is under
                    // them.
                    if run.get("fill").is_none_or(|own| *own == json!("#00000000")) {
                        run.insert("fill".to_owned(), json!(fills));
                    }
                }
            }
        }
        Some(piece)
    }

    /// How much room the spaces at the start and at the end of a line take.
    /// Its text goes without them.
    fn ends(&mut self, letters: &[Letters<'_>]) -> (f64, f64) {
        fn all<'a, 'b: 'a>(
            maker: &mut Maker<'_>,
            letters: impl Iterator<Item = &'a Letters<'b>>,
            is_end: bool,
        ) -> f64 {
            let mut width = 0.0;
            for own in letters {
                let Slice { start, end, rect } = own.slice;
                let units = &own.text.shown[start..end];
                let is_space = |unit: &&u16| is_space(**unit);
                let count = if is_end {
                    units.iter().rev().take_while(is_space).count()
                } else {
                    units.iter().take_while(is_space).count()
                };
                if count == units.len() {
                    width += rect.w;
                    continue;
                }
                if count > 0 {
                    let from = if is_end { end - count } else { start };
                    width += maker.space(own.text, from, from + count);
                }
                break;
            }
            width
        }
        let start = all(self, letters.iter(), false);
        (start, all(self, letters.iter().rev(), true))
    }

    /// How wide the spaces in a part of a text are.
    fn space(&mut self, text: &Text, start: usize, end: usize) -> f64 {
        let style = &text.style;
        let more = ["letter-spacing", "word-spacing"].map(|name| style.get(name).to_owned());
        let look = (super::look_of(style), more);
        #[expect(clippy::cast_precision_loss, reason = "a few spaces")]
        let count = (end - start).max(1) as f64;
        if let Some(own) = self.spaces.get(&look) {
            return own * count;
        }
        // What styles add to a page has no text that could be measured.
        let Some(width) = self.reading.wide(text, start, end) else {
            return style.number("font-size") * 0.25 * count;
        };
        self.spaces.insert(look, width / count);
        width
    }

    /// How some letters look, as the keys of a run, and whether Zoba has their
    /// font.
    fn letters(&mut self, own: &Letters<'_>, pitch: f64, lens: Lens) -> (JsonMap, bool) {
        let (mut keys, is_there) = self.lettering(&own.text.style, pitch, lens);
        if own.opacity < 0.999
            && let Some(color) = keys.get("fill").and_then(Json::as_str)
            && let Ok(color) = color.parse::<zoba_file::Color>()
        {
            #[expect(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "a share of a byte"
            )]
            let alpha = (f64::from(color.a) * own.opacity).round() as u8;
            let faded = color.with_alpha(alpha).to_string();
            keys.insert("fill".to_owned(), json!(faded));
        }
        if let Some(link) = own.link.filter(|own| own.starts_with("http")) {
            keys.insert("link".to_owned(), json!(link));
        }
        (keys, is_there)
    }

    /// How letters in some style look.
    pub(super) fn lettering(&mut self, style: &Style, pitch: f64, lens: Lens) -> (JsonMap, bool) {
        let mut keys = JsonMap::new();
        let (family, optical) = self.family(style);
        let size = style.number("font-size");
        let mut weight = family.weight.unwrap_or_else(|| style.number("font-weight"));
        let mut axes = JsonMap::new();
        if let Some(optical) = optical {
            axes.insert("opsz".to_owned(), number(optical));
        }
        for own in css::split(style.get("font-variation-settings"), ',') {
            let mut parts = css::split(own, ' ').into_iter();
            let axis = parts.next().map(|own| own.trim_matches(['"', '\'']));
            let value = parts.next().and_then(|own| own.parse::<f64>().ok());
            match (axis, value) {
                // This one wins over the weight that styles ask for.
                (Some("wght"), Some(value)) => weight = value,
                (Some(axis), Some(value)) if axis.len() == 4 => {
                    axes.insert(axis.to_owned(), number(value));
                }
                _ => {}
            }
        }
        if family.missing.is_some() {
            weight = self.heavy.get(&cut_of(style)).copied().unwrap_or(weight);
        }
        let mut set = |key: &str, value: Json| drop(keys.insert(key.to_owned(), value));
        set("font", json!(family.name));
        set("size", number(size * lens.scale));
        if (weight - 400.0).abs() > 0.5 && weight > 0.0 {
            set("weight", number(weight));
        }
        if !matches!(style.get("font-style"), "normal" | "") {
            set("italic", json!(true));
        }
        if size > 0.0 {
            let lines = (pitch / size * 1e4).round() / 1e4;
            set("lineHeight", json!(lines));
        }
        let spread = self.spread.get(&voice(style)).copied().unwrap_or(0.0);
        let tracking = (style.number("letter-spacing") + spread) * lens.scale;
        if tracking.abs() > 0.004 {
            set("tracking", json!((tracking * 1e3).round() / 1e3));
        }
        let line = style.get("text-decoration-line");
        for (word, key) in [("underline", "underline"), ("line-through", "strike")] {
            if line.contains(word) {
                set(key, json!(true));
            }
        }
        let case = match style.get("text-transform") {
            "uppercase" => Some("upper"),
            "lowercase" => Some("lower"),
            "capitalize" => Some("title"),
            _ => None,
        };
        if let Some(case) = case {
            set("case", json!(case));
        }
        let features = features(style);
        if !features.is_empty() {
            set("features", json!(features));
        }
        if !axes.is_empty() {
            set("axes", json!(axes));
        }
        let color = style.color("-webkit-text-fill-color");
        let color = color.or_else(|| style.color("color")).unwrap_or_default();
        set("fill", json!(color.to_string()));
        (keys, family.missing.is_none())
    }

    /// The words in a field of a form.
    pub(super) fn field(&mut self, own: &Element, lens: Lens) -> Option<Piece> {
        let value = own.extra.value.as_ref()?;
        if value.text.trim().is_empty() {
            return None;
        }
        let room = own.room();
        let size = own.style.number("font-size");
        let pitch = css::length(own.style.get("line-height"), 16.0).unwrap_or(size * 1.2);
        let (mut keys, is_same) = self.lettering(&own.style, pitch, lens);
        if let Some(color) = value
            .color
            .as_ref()
            .and_then(|own| own.parse::<zoba_file::Color>().ok())
        {
            let opacity = value.opacity.unwrap_or(1.0);
            #[expect(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "a share of a byte"
            )]
            let alpha = (f64::from(color.a) * opacity).round() as u8;
            keys.insert(
                "fill".to_owned(),
                json!(color.with_alpha(alpha).to_string()),
            );
        }
        keys.shift_insert(0, "text".to_owned(), json!(value.text));
        let top = if value.is_long {
            room.y
        } else {
            room.y + (room.h - pitch) / 2.0
        };
        let count = value.text.lines().count().max(1);
        let align = match own.style.get("text-align") {
            _ if value.is_middle => Align::Center,
            "center" => Align::Center,
            "right" | "end" => Align::End,
            _ => Align::Start,
        };
        #[expect(clippy::cast_precision_loss, reason = "far fewer lines than that")]
        let height = pitch * count as f64;
        Some(Piece {
            rect: lens.rect(&Rect::new(room.x, top, room.w, height)),
            paint: own.paint,
            what: What::Text(Words {
                runs: vec![keys],
                line: pitch * lens.scale,
                breaks: Vec::new(),
                lines: count,
                width: room.w * lens.scale,
                wraps: value.is_long,
                most: (!value.is_long).then_some(1),
                align,
                is_same,
                is_open: value.is_long,
            }),
            hint: Hint {
                w: Side::Fill,
                ..Hint::default()
            },
            ..Piece::default()
        })
    }
}

/// The OpenType features that styles ask for, as Zoba writes them.
fn features(style: &Style) -> Vec<String> {
    let mut features = Vec::new();
    for word in style.get("font-variant-numeric").split(' ') {
        let own = match word {
            "tabular-nums" => "tnum",
            "proportional-nums" => "pnum",
            "lining-nums" => "lnum",
            "oldstyle-nums" => "onum",
            "slashed-zero" => "zero",
            "ordinal" => "ordn",
            "diagonal-fractions" => "frac",
            "stacked-fractions" => "afrc",
            _ => continue,
        };
        features.push(own.to_owned());
    }
    match style.get("font-variant-caps") {
        "small-caps" => features.push("smcp".to_owned()),
        "all-small-caps" => features.extend(["c2sc", "smcp"].map(ToOwned::to_owned)),
        _ => {}
    }
    for own in css::split(style.get("font-feature-settings"), ',') {
        let mut parts = css::split(own, ' ').into_iter();
        let name = parts.next().map(|own| own.trim_matches(['"', '\'']));
        let Some(name) = name.filter(|own| own.len() == 4) else {
            continue;
        };
        let own = match parts.next() {
            None | Some("1" | "on") => name.to_owned(),
            Some("off") => format!("{name}=0"),
            Some(value) => format!("{name}={value}"),
        };
        if !features.contains(&own) {
            features.push(own);
        }
    }
    features
}

#[cfg(test)]
#[path = "words_tests.rs"]
mod tests;
