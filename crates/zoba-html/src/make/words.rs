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

use super::{
    Lens, Maker,
    lines::{Gathered, Item, Letters, Line, gather, lines},
    look, lower, paint,
};
use crate::{
    piece::{Align, Flow, Hint, Justify, Name, Piece, Side, What, Words, number},
    style::Style,
    tree::{Element, Kid, Slice, Text},
};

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
pub(super) fn keeps_spaces(style: &Style) -> bool {
    !matches!(style.get("white-space-collapse"), "collapse" | "")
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

/// How much further in the first line of something starts than the others, or
/// how much before them when it is less than nothing. `line` is one that would
/// start at `left` otherwise.
fn indent(holder: &Element, line: &Rect, left: f64) -> f64 {
    let own = css::length(holder.style.get("text-indent"), 16.0).unwrap_or(0.0);
    let is_first = own.abs() > 0.5 && (line.x - left - own).abs() <= 1.5;
    if is_first { own } else { 0.0 }
}

/// How much further inside than their styles say the words are in a field that
/// opens a list.
const LIST: f64 = 4.0;

/// Whether some letters are read from right to left.
fn goes_back(own: &Letters<'_>) -> bool {
    let units = &own.text.shown[own.slice.start..own.slice.end];
    let mut letters = char::decode_utf16(units.iter().copied()).filter_map(Result::ok);
    let is_back = |own: char| matches!(own, '\u{590}'..='\u{8FF}' | '\u{FB1D}'..='\u{FDFF}' | '\u{FE70}'..='\u{FEFC}');
    let first = letters.find(|own| own.is_alphabetic());
    first.map_or_else(|| own.text.style.is("direction", "rtl"), is_back)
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
            Item::Letters(own) => {
                own.text.style.is_seen() && !self.is_beyond(&lens.rect(&own.slice.rect))
            }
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
                Item::Letters(own) => {
                    // Where two ways to read meet, words that follow each other
                    // may stand on both sides of a box.
                    let before = letters.last().map(|own| own.slice.rect);
                    if before.is_some_and(|before| line.parts(&before, &own.slice.rect)) {
                        let words = [(std::mem::take(&mut letters), false)];
                        parts.extend(self.paragraphs(holder, &words, lens, false));
                    }
                    letters.push(*own);
                }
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
            let band = is_alone.then(|| {
                // A first line that starts before the others is a text of its
                // own.
                let (left, right) = self.band(holder, &line);
                (left + indent(holder, &ink, left).min(0.0), right)
            });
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
        let first = lines.first().and_then(|(own, _)| own.first());
        let indent = first.map_or(0.0, |own| {
            let left = band.map_or(own.slice.rect.x, |own| own.0);
            indent(holder, &own.slice.rect, left)
        });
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
                if at == 0 && nth == 0 && indent > 0.0 {
                    // Room at the start of a paragraph is a space as wide.
                    let width = indent - self.blank(part.text);
                    let mut style = style.clone();
                    style.insert("tracking".to_owned(), number(width * lens.scale));
                    joined.push("\u{A0}", style);
                }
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
                for (words, style) in self.varied(&words, style, &part.text.style, lens) {
                    joined.push(words, style);
                }
                let rect = part.slice.rect;
                own = Some(own.map_or(rect, |own| own.union(&rect)));
                before = Some(*part);
            }
            if letters.is_empty() && at > 0 {
                joined.add("\n");
            }
            is_ended = *ends;
            if let Some(own) = own {
                let room = if at == 0 { indent } else { 0.0 };
                width = width.max(own.w + room);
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

    /// How much room the spaces at the start and at the end of a line take on
    /// its left and right. Its text goes without them.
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
        let end = all(self, letters.iter().rev(), true);
        let is_back = |own: Option<&Letters<'_>>| own.is_some_and(goes_back);
        let (mut left, mut right) = (0.0, 0.0);
        *(if is_back(letters.first()) {
            &mut right
        } else {
            &mut left
        }) += start;
        *(if is_back(letters.last()) {
            &mut left
        } else {
            &mut right
        }) += end;
        (left, right)
    }

    /// How wide one space is in a text, without what styles add to it.
    fn blank(&mut self, text: &Text) -> f64 {
        let units = text.shown.iter();
        let at = units.clone().position(|own| is_space(*own));
        let own = match at {
            Some(at) => self.space(text, at, at + 1),
            None => text.style.number("font-size") * 0.25,
        };
        own - text.style.number("letter-spacing") - text.style.number("word-spacing")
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

    /// The words in a field of a form.
    pub(super) fn field(&mut self, own: &Element, lens: Lens) -> Option<Piece> {
        let value = own.extra.value.as_ref()?;
        if value.text.trim().is_empty() {
            return None;
        }
        let mut room = own.room();
        if value.is_list {
            room.x += LIST;
            room.w -= LIST;
        }
        let line = css::length(own.style.get("line-height"), 16.0).or(value.line);
        let pitch = line.unwrap_or_else(|| own.style.number("font-size") * 1.2);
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

#[cfg(test)]
#[path = "words_tests.rs"]
mod tests;
