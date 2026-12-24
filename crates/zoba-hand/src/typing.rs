//
//  Zoba
//  typing.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Typing in a text on the canvas.
//!
//! Each letter is a change of its own, so that others see it at once, and all
//! of them together are taken back as one. Places in a text are bytes. Input
//! methods, which put letters together before they are typed, count in UTF-16
//! as the Mac does.

use std::{ops::Range, sync::Arc};

use serde_json::Value as Json;
use unicode_segmentation::UnicodeSegmentation;
use zoba_doc::{Draft, FONT_SIZE, Node, Rect, Shape, Users, Words};
use zoba_draw::{Caret, SetText};
use zoba_file::{JsonMap, Path};
use zoba_layout::{NOTE_PADDING, note_words};
use zoba_view::Affine;

use crate::{
    easel::{Easel, Pen, boxed, fill},
    event::Press,
    hand::{Hand, new_group},
    rich::Rich,
    show::Inks,
};

/// How far beside a text one can press and still mean it, in points.
const BESIDE: f64 = 6.0;

/// Somebody's place in a text.
#[derive(Clone, Debug)]
pub(crate) struct Typing {
    pub path: Path,
    /// The end of what is selected that moves.
    caret: usize,
    /// The end that stays.
    anchor: usize,
    /// Whether the caret is at the end of a line rather than at the start of
    /// the next, where the line breaks by itself.
    leans: bool,
    /// How far across it goes when it moves up and down.
    aim: Option<f64>,
    /// What an input method is still putting together.
    marked: Option<Range<usize>>,
    /// The style of what is typed next, when that was chosen.
    next: Option<JsonMap>,
    /// All of it is taken back as one.
    group: Arc<str>,
    /// Whether the text was made to be typed in. It goes when nothing is.
    is_new: bool,
}

/// What somebody types in, for the clipboard and for input methods.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Writing {
    /// All of the text.
    pub text: String,
    /// What is selected, in bytes. Where nothing is, that is the caret.
    pub picked: Range<usize>,
    /// Whether the caret is at the start of what is selected.
    pub is_back: bool,
    /// What an input method is still putting together.
    pub marked: Option<Range<usize>>,
}

/// Where the caret can go from where it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// One character to the left.
    Left,
    /// One to the right.
    Right,
    /// To the line above.
    Up,
    /// To the line below.
    Down,
    /// To the start of a word.
    WordLeft,
    /// To the end of a word.
    WordRight,
    /// To the start of the line.
    LineStart,
    /// To its end.
    LineEnd,
    /// To the start of all the text.
    Start,
    /// To the end of it.
    End,
}

/// How much one takes in at once while selecting.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Unit {
    Letter,
    Word,
    Line,
}

/// Text that is being selected with the pointer.
#[derive(Clone, Debug)]
pub(crate) struct Marking {
    unit: Unit,
    /// What was taken in by the press.
    first: Range<usize>,
}

/// Text as it is laid out in a layer.
struct Sheet {
    words: Words,
    set: Arc<SetText>,
    /// From the space of the words to the page's.
    way: Affine,
    /// The size of the box they are in.
    size: (f64, f64),
    rich: Rich,
}

/// Where a byte of a text is in UTF-16.
fn to_utf16(text: &str, place: usize) -> usize {
    text.get(..place).map_or_else(
        || text.encode_utf16().count(),
        |own| own.encode_utf16().count(),
    )
}

/// The other way.
fn from_utf16(text: &str, unit: usize) -> usize {
    let mut units = 0;
    for (at, letter) in text.char_indices() {
        if units >= unit {
            return at;
        }
        units += letter.len_utf16();
    }
    text.len()
}

impl Writing {
    /// The words that are selected.
    #[must_use]
    pub fn picked_text(&self) -> &str {
        self.text.get(self.picked.clone()).unwrap_or_default()
    }

    /// A range of bytes, in UTF-16.
    #[must_use]
    pub fn in_utf16(&self, range: &Range<usize>) -> Range<usize> {
        to_utf16(&self.text, range.start)..to_utf16(&self.text, range.end)
    }

    /// A range in UTF-16, in bytes.
    #[must_use]
    pub fn in_bytes(&self, range: &Range<usize>) -> Range<usize> {
        let start = from_utf16(&self.text, range.start);
        start..from_utf16(&self.text, range.end).max(start)
    }
}

/// The closest place between two characters, at or before this one.
fn settle(text: &str, place: usize) -> usize {
    let place = place.min(text.len());
    text.grapheme_indices(true)
        .map(|(at, _)| at)
        .chain([text.len()])
        .take_while(|at| *at <= place)
        .last()
        .unwrap_or_default()
}

fn before(text: &str, place: usize) -> usize {
    let own = text.get(..place).unwrap_or_default();
    own.grapheme_indices(true)
        .next_back()
        .map_or(0, |(at, _)| at)
}

fn after(text: &str, place: usize) -> usize {
    let rest = text.get(place..).unwrap_or_default();
    let next = rest.graphemes(true).next().map_or(0, str::len);
    place + next
}

fn is_word(piece: &str) -> bool {
    piece.chars().any(char::is_alphanumeric)
}

fn word_before(text: &str, place: usize) -> usize {
    let own = text.get(..place).unwrap_or_default();
    let words = own.split_word_bound_indices().rev();
    words
        .filter(|(_, piece)| is_word(piece))
        .map(|(at, _)| at)
        .next()
        .unwrap_or_default()
}

fn word_after(text: &str, place: usize) -> usize {
    let rest = text.get(place..).unwrap_or_default();
    let mut words = rest.split_word_bound_indices();
    words
        .find(|(_, piece)| is_word(piece))
        .map_or(text.len(), |(at, piece)| place + at + piece.len())
}

/// The word, or the space between two, that a place is in.
fn word_around(text: &str, place: usize) -> Range<usize> {
    let mut last = 0..0;
    for (at, piece) in text.split_word_bound_indices() {
        last = at..at + piece.len();
        if place < last.end {
            return last;
        }
    }
    last
}

/// The line that somebody ended with ↩ and that a place is in.
fn line_around(text: &str, place: usize) -> Range<usize> {
    let start = text
        .get(..place)
        .and_then(|own| own.rfind('\n'))
        .map_or(0, |at| at + 1);
    let end = text
        .get(place..)
        .and_then(|own| own.find('\n'))
        .map_or(text.len(), |at| place + at + 1);
    start..end
}

/// Whether the arrows go the other way in this text.
fn is_back(text: &str) -> bool {
    let first = text.chars().find(|letter| letter.is_alphabetic());
    matches!(
        first,
        Some('\u{0590}'..='\u{08FF}' | '\u{FB1D}'..='\u{FEFF}')
    )
}

impl Typing {
    pub fn new(path: Path, group: Arc<str>, is_new: bool) -> Self {
        Self {
            path,
            caret: 0,
            anchor: 0,
            leans: false,
            aim: None,
            marked: None,
            next: None,
            group,
            is_new,
        }
    }

    /// A name for all changes while somebody types.
    pub fn group() -> Arc<str> {
        new_group("typing")
    }

    fn picked(&self) -> Range<usize> {
        self.caret.min(self.anchor)..self.caret.max(self.anchor)
    }

    fn put(&mut self, caret: usize, leans: bool, selects: bool) {
        self.caret = caret;
        self.leans = leans;
        if !selects {
            self.anchor = caret;
        }
        self.next = None;
    }
}

/// The words of a layer, and where in it they are.
pub(crate) struct Written {
    pub words: Words,
    pub at: (f64, f64),
    pub size: (f64, f64),
}

/// What is written in a layer, when it has any words.
pub(crate) fn words_in(node: &Node) -> Option<Written> {
    let Rect { w, h, .. } = node.rect;
    match &node.shape {
        Shape::Text(words) => Some(Written {
            words: words.clone(),
            at: (0.0, 0.0),
            size: (w, h),
        }),
        Shape::Note { text } => {
            let inner = |side: f64| NOTE_PADDING.mul_add(-2.0, side).max(0.0);
            Some(Written {
                words: note_words(text),
                at: (NOTE_PADDING, NOTE_PADDING),
                size: (inner(w), inner(h)),
            })
        }
        _ => None,
    }
}

/// Where a step leads: a place, whether it is at the end of a line, and
/// how far across to go on up or down from there.
fn led(page: &Sheet, typing: &Typing, step: Step, selects: bool) -> (usize, bool, Option<f64>) {
    let text = page.rich.text();
    let picked = typing.picked();
    let at = typing.caret.min(text.len());
    let backwards = is_back(&text);
    let step = match step {
        Step::Left if backwards => Step::Right,
        Step::Right if backwards => Step::Left,
        Step::WordLeft if backwards => Step::WordRight,
        Step::WordRight if backwards => Step::WordLeft,
        other => other,
    };
    let shown = |place: usize| page.rich.shown(place, &page.words);
    let stored = |place: usize| page.rich.stored(place, &page.words);
    let line = page.set.line_of(shown(at), typing.leans);
    let plain = |place| (place, false, None);
    match step {
        // Without ⇧ the arrows go to the ends of what is selected.
        Step::Left if !selects && !picked.is_empty() => plain(picked.start),
        Step::Right if !selects && !picked.is_empty() => plain(picked.end),
        Step::Left => plain(before(&text, at)),
        Step::Right => plain(after(&text, at)),
        Step::WordLeft => plain(word_before(&text, at)),
        Step::WordRight => plain(word_after(&text, at)),
        Step::Start => plain(0),
        Step::End => plain(text.len()),
        Step::LineStart => plain(stored(page.set.ends(&page.words, line).start)),
        Step::LineEnd => {
            let end = page.set.ends(&page.words, line).end;
            let is_broken = page.set.lines.get(line + 1);
            let leans = is_broken.is_some_and(|next| next.bytes.start == end);
            (stored(end), leans, None)
        }
        Step::Up | Step::Down => {
            let caret = page
                .set
                .caret(&page.words, page.size, shown(at), typing.leans);
            let aim = typing.aim.unwrap_or(caret.x);
            let next = if step == Step::Up {
                line.checked_sub(1)
            } else {
                Some(line + 1).filter(|next| *next < page.set.lines.len())
            };
            match next {
                Some(next) => {
                    let found = page.set.place_in_line(&page.words, page.size, next, aim);
                    (stored(found.0), found.1, Some(aim))
                }
                None if step == Step::Up => (0, false, Some(aim)),
                None => (text.len(), false, Some(aim)),
            }
        }
    }
}

/// The same words with every line ended in the same way.
fn with_plain_breaks(text: &str) -> String {
    text.replace("\r\n", "\n").replace('\r', "\n")
}

impl Hand {
    /// Whether somebody is typing on the canvas, so that letters are letters
    /// and not shortcuts.
    #[must_use]
    pub const fn is_typing(&self) -> bool {
        self.typing.is_some()
    }

    /// Starts typing in a text, with all of it selected. Says whether it is a
    /// text at all.
    pub fn write_in(&mut self, path: &Path) -> bool {
        self.stop_typing();
        self.cancel();
        self.typing = Some(Typing::new(path.clone(), Typing::group(), false));
        let Some(page) = self.sheet() else {
            self.typing = None;
            return false;
        };
        self.picked = vec![path.clone()];
        self.hovered = None;
        if let Some(typing) = &mut self.typing {
            typing.caret = page.rich.len();
        }
        true
    }

    /// Stops typing. The text stays selected, unless it was made for typing
    /// and nothing was typed.
    pub fn stop_typing(&mut self) {
        let Some(page) = self.sheet() else {
            self.typing = None;
            return;
        };
        let Some(typing) = self.typing.take() else {
            return;
        };
        if typing.is_new && page.rich.len() == 0 {
            let group = Some(typing.group);
            self.change_in("Left a text empty", group, |draft, _| {
                draft.remove(&typing.path, Users::Refuse)
            });
        }
    }

    /// The text somebody types in, as it is laid out.
    fn sheet(&mut self) -> Option<Sheet> {
        let path = self.typing.as_ref()?.path.clone();
        let view = Arc::clone(self.view());
        let laid = view.holder(&path)?;
        let placed = laid.find(&path)?;
        let Written {
            words,
            at: (dx, dy),
            size,
        } = words_in(placed.node)?;
        let draft = Draft::new(view.doc());
        let layer = draft.part(&path).ok()?.layer.to_json();
        let set = self.artist.set(&words, Some(size.0));
        Some(Sheet {
            rich: Rich::of(&layer, &words),
            way: placed.way.after(&Affine::moved(dx, dy)),
            words,
            set,
            size,
        })
    }

    /// What somebody types in.
    pub fn writing(&mut self) -> Option<Writing> {
        let page = self.sheet()?;
        let typing = self.typing.as_ref()?;
        Some(Writing {
            text: page.rich.text(),
            picked: typing.picked(),
            is_back: typing.caret < typing.anchor,
            marked: typing.marked.clone(),
        })
    }

    /// Types something, instead of what is selected.
    pub fn write(&mut self, text: &str) {
        self.put_text(None, text);
    }

    /// Puts words where others were, or where the caret is. An input method
    /// that isn't done yet also says what of them is selected, in UTF-16.
    pub fn compose(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        selected: Option<Range<usize>>,
    ) {
        let range = range.and_then(|range| Some(self.writing()?.in_bytes(&range)));
        let Some(start) = self.put_text(range, text) else {
            return;
        };
        let text = with_plain_breaks(text);
        if let Some(typing) = &mut self.typing {
            if !text.is_empty() {
                typing.marked = Some(start..start + text.len());
            }
            if let Some(selected) = selected {
                typing.anchor = start + from_utf16(&text, selected.start);
                typing.caret = start + from_utf16(&text, selected.end);
            }
        }
    }

    /// An input method is done with what it has put together.
    pub fn composed(&mut self) {
        if let Some(typing) = &mut self.typing {
            typing.marked = None;
        }
    }

    /// Puts words where others were. Gives back where they start.
    fn put_text(&mut self, range: Option<Range<usize>>, text: &str) -> Option<usize> {
        let page = self.sheet()?;
        let typing = self.typing.clone()?;
        let all = page.rich.text();
        let range = range
            .or_else(|| typing.marked.clone())
            .unwrap_or_else(|| typing.picked());
        let range = settle(&all, range.start)..settle(&all, range.end).max(range.start);
        let text = with_plain_breaks(text);
        let mut rich = page.rich;
        rich.replace(range.clone(), &text, typing.next.as_ref());
        self.rewrite(&rich);
        let end = range.start + text.len();
        let typing = self.typing.as_mut()?;
        typing.aim = None;
        typing.leans = false;
        (typing.caret, typing.anchor) = (end, end);
        typing.marked = None;
        // After nothing, what is typed next looks like what was there.
        if !text.is_empty() {
            typing.next = None;
        }
        Some(range.start)
    }

    /// Writes the text down, as one more change of the same kind.
    fn rewrite(&mut self, rich: &Rich) {
        let Some(typing) = self.typing.clone() else {
            return;
        };
        let keys = rich.keys();
        let group = Some(typing.group);
        self.change_in("Typed", group, |draft, _| draft.update(&typing.path, &keys));
    }

    /// Moves the caret. `selects` leaves the other end of what is selected
    /// where it is.
    pub fn step(&mut self, step: Step, selects: bool) {
        let Some(page) = self.sheet() else { return };
        let Some(typing) = self.typing.clone() else {
            return;
        };
        let (place, leans, aim) = led(&page, &typing, step, selects);
        if let Some(typing) = &mut self.typing {
            typing.put(place, leans, selects);
            typing.aim = aim;
            typing.marked = None;
        }
    }

    /// Takes away what is selected, or everything up to where a step leads.
    pub fn rub_out(&mut self, step: Step) {
        let Some(page) = self.sheet() else { return };
        let Some(typing) = self.typing.clone() else {
            return;
        };
        let mut range = typing.picked();
        if range.is_empty() {
            let (place, ..) = led(&page, &typing, step, true);
            range = place.min(typing.caret)..place.max(typing.caret);
        }
        if range.is_empty() {
            return;
        }
        let style = page.rich.shared(&(range.end..range.end));
        self.put_text(Some(range), "");
        if let Some(typing) = &mut self.typing {
            typing.next = Some(style).filter(|style| !style.is_empty());
        }
    }

    /// Selects all of the text.
    pub fn select_text(&mut self) {
        let Some(page) = self.sheet() else { return };
        if let Some(typing) = &mut self.typing {
            typing.put(page.rich.len(), false, true);
            typing.anchor = 0;
        }
    }

    /// The style of what is selected in the text, where it isn't what the
    /// layer says: what all of it has in common, and `null` where it differs.
    pub fn text_style(&mut self) -> Option<JsonMap> {
        let page = self.sheet()?;
        let typing = self.typing.as_ref()?;
        let next = typing.next.clone().filter(|_| typing.picked().is_empty());
        Some(next.unwrap_or_else(|| page.rich.shared(&typing.picked())))
    }

    /// Changes the style of what is selected in the text, or of what is typed
    /// next. `null` goes back to what the layer says.
    pub fn style_text(&mut self, what: &str, keys: &JsonMap) {
        if let Some((path, own)) = self.styled(keys) {
            self.change_in(what, None, |draft, _| draft.update(&path, &own));
        }
    }

    /// The text somebody types in, and the keys that give what is selected of
    /// it a style. `None` when nothing is, and the style is for what is typed
    /// next.
    pub(crate) fn styled(&mut self, keys: &JsonMap) -> Option<(Path, JsonMap)> {
        let page = self.sheet()?;
        let typing = self.typing.clone()?;
        let range = typing.picked();
        let all = page.rich.len();
        if range.is_empty() && all > 0 {
            let mut next = typing
                .next
                .unwrap_or_else(|| page.rich.style_at(range.start));
            for (key, value) in keys {
                next.insert(key.clone(), value.clone());
            }
            next.retain(|_, value| !value.is_null());
            if let Some(typing) = &mut self.typing {
                typing.next = Some(next);
            }
            return None;
        }
        let mut rich = page.rich;
        let mut own = keys.clone();
        if range.len() == all {
            // All of it: that is what the layer says, and no part of it.
            let none = keys.iter().map(|(key, _)| (key.clone(), Json::Null));
            rich.restyle(0..all, &none.collect(), &JsonMap::new());
        } else {
            let layer = self.layer_keys(&typing.path);
            rich.restyle(range, keys, &layer);
            own = JsonMap::new();
        }
        own.extend(rich.keys());
        Some((typing.path, own))
    }

    /// How large the letters are where somebody types.
    pub(crate) fn size_here(&mut self) -> f64 {
        let next = self.typing.as_ref().and_then(|typing| {
            let next = typing.next.as_ref()?;
            next.get("size")?.as_f64()
        });
        let Some(page) = self.sheet() else {
            return f64::from(FONT_SIZE);
        };
        let place = self.typing.as_ref().map_or(0, |typing| {
            let picked = typing.picked();
            if picked.is_empty() {
                picked.start
            } else {
                picked.start + 1
            }
        });
        let mut start = 0;
        let shown = page.rich.shown(place, &page.words);
        let run = page.words.runs.iter().find(|run| {
            start += run.text.len();
            shown <= start
        });
        let run = run.or(page.words.runs.last());
        let size = run.map_or(FONT_SIZE, |run| run.style.size);
        next.unwrap_or_else(|| f64::from(size))
    }

    /// What a layer or part says itself.
    pub(crate) fn layer_keys(&self, path: &Path) -> JsonMap {
        let draft = Draft::new(self.view().doc());
        draft
            .part(path)
            .map_or_else(|_| JsonMap::new(), |part| part.layer.to_json())
    }

    /// A button goes down while somebody types. Says whether it was in the
    /// text.
    pub(crate) fn press_text(&mut self, press: Press) -> Option<Marking> {
        let page = self.sheet()?;
        let place = self.place_at(&page, press.at, true)?;
        let text = page.rich.text();
        let (unit, first) = match press.clicks {
            0 | 1 => (Unit::Letter, place.0..place.0),
            2 => (Unit::Word, word_around(&text, place.0)),
            _ => (Unit::Line, line_around(&text, place.0)),
        };
        let typing = self.typing.as_mut()?;
        typing.marked = None;
        typing.aim = None;
        if unit == Unit::Letter {
            typing.put(place.0, place.1, press.keys.shift);
            let first = typing.anchor..typing.anchor;
            return Some(Marking { unit, first });
        }
        typing.put(first.end, false, true);
        typing.anchor = first.start;
        Some(Marking { unit, first })
    }

    /// The place in the text at a point of the canvas. With `has_to_hit`, only
    /// when that is in the text or right beside it.
    fn place_at(&self, page: &Sheet, at: (f64, f64), has_to_hit: bool) -> Option<(usize, bool)> {
        let at = self.camera.page(at);
        let (x, y) = page.way.back()?.apply(at.0, at.1);
        let beside = BESIDE / self.camera.zoom;
        let own = Rect::new(0.0, 0.0, page.size.0, page.size.1).grown(beside);
        if has_to_hit && !own.holds(x, y) {
            return None;
        }
        let (place, leans) = page.set.place_at(&page.words, page.size, (x, y));
        Some((page.rich.stored(place, &page.words), leans))
    }

    /// The pointer moves while text is being selected.
    pub(crate) fn mark_text(&mut self, marking: &Marking, to: (f64, f64)) {
        let Some(page) = self.sheet() else { return };
        let Some((place, leans)) = self.place_at(&page, to, false) else {
            return;
        };
        let text = page.rich.text();
        let there = match marking.unit {
            Unit::Letter => place..place,
            Unit::Word => word_around(&text, place),
            Unit::Line => line_around(&text, place),
        };
        let Some(typing) = &mut self.typing else {
            return;
        };
        if there.start < marking.first.start {
            typing.put(there.start, leans, true);
            typing.anchor = marking.first.end;
        } else {
            typing.put(there.end.max(marking.first.end), leans, true);
            typing.anchor = marking.first.start;
        }
    }

    /// Where some of the text is on the canvas, given in UTF-16. An input
    /// method shows its choices there.
    pub fn text_place(&mut self, range: &Range<usize>) -> Option<Rect> {
        let range = self.writing()?.in_bytes(range);
        let page = self.sheet()?;
        let from = page.rich.shown(range.start, &page.words);
        let to = page.rich.shown(range.end, &page.words);
        let marked = page.set.marked(&page.words, page.size, from..to);
        let own = marked.first().copied().unwrap_or_else(|| {
            let caret = page.set.caret(&page.words, page.size, from, false);
            Rect::new(caret.x, caret.top, 0.0, caret.height)
        });
        Some(self.camera.way().after(&page.way).around(&own))
    }

    /// The place in the text under a point of the canvas, in UTF-16.
    pub fn text_at(&mut self, at: (f64, f64)) -> Option<usize> {
        let page = self.sheet()?;
        let (place, _) = self.place_at(&page, at, true)?;
        Some(to_utf16(&page.rich.text(), place))
    }

    /// Others may have changed the text.
    pub(crate) fn settle_typing(&mut self) {
        let Some(page) = self.sheet() else {
            self.typing = None;
            return;
        };
        let text = page.rich.text();
        if let Some(typing) = &mut self.typing {
            typing.caret = settle(&text, typing.caret);
            typing.anchor = settle(&text, typing.anchor);
            typing.marked = typing
                .marked
                .take()
                .filter(|marked| text.get(marked.clone()).is_some());
        }
    }

    /// Draws the caret and what is selected in the text.
    pub(crate) fn draw_typing(&mut self, easel: &Easel<'_>, inks: &Inks, has_caret: bool) {
        let Some(page) = self.sheet() else { return };
        let Some(typing) = self.typing.clone() else {
            return;
        };
        let way = self.camera.way().after(&page.way);
        let own = Rect::new(0.0, 0.0, page.size.0, page.size.1);
        let line = Pen::new(inks.pick.with_alpha(150), 1.0);
        easel.quad(&way.corners(&own), line, None);
        let shown = |place: usize| page.rich.shown(place, &page.words);
        let picked = typing.picked();
        easel.canvas.save();
        easel.canvas.concat(&way.matrix());
        if !picked.is_empty() {
            let range = shown(picked.start)..shown(picked.end);
            for area in page.set.marked(&page.words, page.size, range) {
                let shade = fill(inks.pick.with_alpha(70));
                easel.canvas.draw_rect(boxed(&area), &shade);
            }
        }
        if let Some(marked) = &typing.marked {
            let range = shown(marked.start)..shown(marked.end);
            for area in page.set.marked(&page.words, page.size, range) {
                let thick = 1.5 / way.scale();
                let under = Rect::new(area.x, area.bottom() - thick, area.w, thick);
                easel.canvas.draw_rect(boxed(&under), &fill(inks.pick));
            }
        }
        easel.canvas.restore();
        if has_caret && picked.is_empty() {
            let place = shown(typing.caret);
            let Caret { x, top, height, .. } =
                page.set.caret(&page.words, page.size, place, typing.leans);
            let (from, to) = (way.apply(x, top), way.apply(x, top + height));
            easel.line(from, to, Pen::new(inks.pick, 1.5));
        }
    }
}

#[cfg(test)]
#[path = "typing_tests.rs"]
mod tests;
