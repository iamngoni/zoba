//
//  Zoba
//  text.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Sets text: turns words into lines of glyphs.
//!
//! Setting text is the slowest part of opening a design, so what comes out is
//! kept, knows nothing about colours, and is shared by every thread. Changing a
//! fill never sets text again.

use std::{
    collections::{BTreeMap, HashMap},
    ops::Range,
    sync::{Arc, Mutex, PoisonError},
};

use skia_safe::{
    Canvas, Color, Font, FontHinting, FontStyle, GlyphId, Paint, Path, PathBuilder, Point,
    Rect as SkRect, TextBlob, TextBlobBuilder, Vector,
    font::Edging,
    font_style::{Slant, Weight, Width},
    textlayout::{
        FontCollection, Paragraph, ParagraphBuilder, ParagraphStyle, RectHeightStyle,
        RectWidthStyle, TextAlign as SkAlign, TextDirection, TextStyle as SkTextStyle,
        TypefaceFontProvider,
    },
};
use zoba_doc::{TextStyle, Words};
use zoba_file::{Real, TextAlign, VAlign};
use zoba_layout::TextSize;

use crate::{
    fonts::{Fonts, system},
    num::px,
    spacing::Spacing,
};

/// How far text may stick out before it breaks, to forgive rounding.
const SLACK: f64 = 0.05;

/// How many pieces of text are kept before the ones unused for longest go.
const KEPT: usize = 30_000;

/// One line of text that has been set.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    /// How far down it starts.
    pub top: f32,
    /// How tall it is.
    pub height: f32,
    /// How far down its letters sit.
    pub baseline: f32,
    /// How wide it is, without spaces at its end.
    pub width: f32,
    /// How wide the spaces at its end are.
    pub trail: f32,
    /// The bytes of the text in it.
    pub bytes: Range<usize>,
}

/// Neighbouring glyphs in one font and one style.
#[derive(Debug)]
pub struct Glyphs {
    /// The line they are in.
    pub line: usize,
    /// Which of the words' runs they come from.
    pub run: usize,
    /// The font they are in, which isn't the one asked for when that lacks
    /// them.
    pub font: Font,
    /// The glyphs.
    pub ids: Vec<GlyphId>,
    /// Where each one is, from the top left of the text.
    pub at: Vec<Point>,
    /// The byte of the text each one starts at.
    pub starts: Vec<usize>,
    /// How far across the last one ends.
    pub end: f32,
    blob: Option<TextBlob>,
}

impl Glyphs {
    /// Whether they are pictures without an outline, as emoji are.
    pub(crate) fn are_pictures(&self) -> bool {
        let mut bounds = vec![SkRect::default(); self.ids.len()];
        self.font.get_bounds(&self.ids, &mut bounds, None);
        // A space has no outline either, and nothing to see.
        let mut seen = self.ids.iter().zip(&bounds);
        seen.any(|(id, bounds)| !bounds.is_empty() && self.font.get_path(*id).is_none())
    }

    /// How far they reach, before alignment.
    pub(crate) fn bounds(&self) -> SkRect {
        self.blob.as_ref().map_or_default(|blob| *blob.bounds())
    }

    /// Draws them in one paint.
    pub(crate) fn draw(&self, canvas: &Canvas, shift: Vector, paint: &Paint) {
        if let Some(blob) = &self.blob {
            canvas.draw_text_blob(blob, shift, paint);
        }
    }
}

/// Text that has been set. Lines start at the left: alignment is added when it
/// is drawn, so one setting serves them all.
#[derive(Debug, Default)]
pub struct SetText {
    /// How big it is.
    pub size: TextSize,
    /// Its lines.
    pub lines: Vec<Line>,
    /// Its glyphs, line by line.
    pub glyphs: Vec<Glyphs>,
}

/// The box text is drawn in, and where the text goes in it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct TextBox {
    pub w: f32,
    pub h: f32,
    pub align: TextAlign,
    pub v_align: VAlign,
}

impl TextBox {
    pub fn new(words: &Words, w: f64, h: f64) -> Self {
        Self {
            w: px(w),
            h: px(h),
            align: words.align,
            v_align: words.v_align,
        }
    }
}

impl SetText {
    /// How far a line moves for the alignment asked for.
    pub(crate) fn shift(&self, line: usize, frame: TextBox) -> Vector {
        let spare = self
            .lines
            .get(line)
            .map_or(0.0, |line| (frame.w - line.width).max(0.0));
        let x = match frame.align {
            TextAlign::Left | TextAlign::Justify => 0.0,
            TextAlign::Center => spare / 2.0,
            TextAlign::Right => spare,
        };
        let spare = frame.h - px(self.size.h);
        let y = match frame.v_align {
            VAlign::Top => 0.0,
            VAlign::Middle => spare / 2.0,
            VAlign::Bottom => spare,
        };
        Vector::new(x, y)
    }

    /// Draws it, asking which paints each run of the words wants.
    pub(crate) fn draw(
        &self,
        canvas: &Canvas,
        words: &Words,
        frame: TextBox,
        paints: &mut dyn FnMut(&TextStyle) -> Arc<[Paint]>,
    ) {
        let mut known: Vec<Option<Arc<[Paint]>>> = vec![None; words.runs.len()];
        for glyphs in &self.glyphs {
            let (Some(run), Some(blob)) = (words.runs.get(glyphs.run), &glyphs.blob) else {
                continue;
            };
            let paints = known[glyphs.run]
                .get_or_insert_with(|| paints(&run.style))
                .clone();
            let at = self.shift(glyphs.line, frame);
            for paint in paints.iter() {
                for bar in self.bars(glyphs, &run.style) {
                    canvas.draw_rect(bar.with_offset(at), paint);
                }
                canvas.draw_text_blob(blob, at, paint);
            }
        }
    }

    /// Draws it in one paint, with its top left at a point.
    pub fn draw_plain(&self, canvas: &Canvas, at: (f32, f32), paint: &Paint) {
        for blob in self.glyphs.iter().filter_map(|glyphs| glyphs.blob.as_ref()) {
            canvas.draw_text_blob(blob, at, paint);
        }
    }

    /// How far its glyphs reach. Letters can stick out of the lines they are
    /// in.
    pub(crate) fn ink(&self, frame: TextBox) -> SkRect {
        self.glyphs
            .iter()
            .filter_map(|glyphs| {
                let blob = glyphs.blob.as_ref()?;
                Some(blob.bounds().with_offset(self.shift(glyphs.line, frame)))
            })
            .reduce(SkRect::join2)
            .unwrap_or_default()
    }

    /// The outlines of all its glyphs, as one path. Emoji have none.
    #[must_use]
    pub(crate) fn path(&self, words: &Words, frame: TextBox) -> Path {
        self.path_where(words, frame, |_| true)
    }

    /// The outlines of the glyphs of one of the words' runs.
    pub(crate) fn path_of(&self, words: &Words, frame: TextBox, run: usize) -> Path {
        self.path_where(words, frame, |glyphs| glyphs.run == run)
    }

    fn path_where(
        &self,
        words: &Words,
        frame: TextBox,
        is_wanted: impl Fn(&Glyphs) -> bool,
    ) -> Path {
        let mut path = PathBuilder::new();
        for glyphs in self.glyphs.iter().filter(|glyphs| is_wanted(glyphs)) {
            let shift = self.shift(glyphs.line, frame);
            for (id, at) in glyphs.ids.iter().zip(&glyphs.at) {
                if let Some(outline) = glyphs.font.get_path(*id) {
                    path.add_path_with_offset(&outline, *at + shift, None);
                }
            }
            if let Some(run) = words.runs.get(glyphs.run) {
                for bar in self.bars(glyphs, &run.style) {
                    path.add_rect(bar.with_offset(shift), None, None);
                }
            }
        }
        path.detach()
    }

    /// Where words that lead somewhere are, and where they lead.
    pub(crate) fn links<'w>(&self, words: &'w Words, frame: TextBox) -> Vec<(SkRect, &'w str)> {
        let place = |glyphs: &Glyphs| {
            let to = words.runs.get(glyphs.run)?.style.link.as_deref()?;
            let line = self.lines.get(glyphs.line)?;
            let left = glyphs.at.first()?.x;
            let right = glyphs.end.min(line.width).max(left);
            let place = SkRect::new(left, line.top, right, line.top + line.height);
            Some((place.with_offset(self.shift(glyphs.line, frame)), to))
        };
        self.glyphs.iter().filter_map(place).collect()
    }

    /// The lines under and through some glyphs, before alignment. A line under
    /// text makes room for letters that hang below it.
    fn bars(&self, glyphs: &Glyphs, style: &TextStyle) -> Vec<SkRect> {
        let mut bars = Vec::new();
        if !style.underline && !style.strike {
            return bars;
        }
        let (Some(first), Some(line)) = (glyphs.at.first(), self.lines.get(glyphs.line)) else {
            return bars;
        };
        // Thickness and place come from the font that was asked for, so they
        // don't jump where another font fills in for it.
        let (_, metrics) = glyphs.font.metrics();
        let size = glyphs.font.size();
        let thickness = metrics
            .underline_thickness()
            .filter(|thick| *thick > size / 40.0)
            .unwrap_or(size / 14.0);
        let (left, right) = (first.x, glyphs.end.min(line.width));
        let baseline = line.baseline - style.raise;
        if style.strike {
            let middle = metrics.strikeout_position().unwrap_or(size * -0.3);
            bars.push(bar(left, right, baseline + middle, thickness));
        }
        if style.underline {
            let below = metrics.underline_position().unwrap_or(size / 9.0);
            let whole = bar(left, right, baseline + below, thickness);
            let holes = glyphs.font.get_intercepts(
                &glyphs.ids,
                &glyphs.at,
                (whole.top, whole.bottom),
                None,
            );
            let mut from = left;
            let holes = holes
                .as_chunks()
                .0
                .iter()
                .map(|[start, end]| (start - thickness, end + thickness))
                .chain([(right, right)]);
            for (start, end) in holes {
                // A piece shorter than it is thick would look like a speck.
                if start - from > thickness {
                    bars.push(SkRect::new(from, whole.top, start, whole.bottom));
                }
                from = from.max(end);
            }
        }
        bars
    }
}

fn bar(left: f32, right: f32, middle: f32, thickness: f32) -> SkRect {
    SkRect::new(
        left,
        middle - thickness / 2.0,
        right.max(left),
        middle + thickness / 2.0,
    )
}

/// Everything about a style that changes where glyphs go.
#[derive(PartialEq, Eq, Hash)]
struct StyleKey {
    font: Arc<str>,
    size: u32,
    weight: u32,
    italic: bool,
    line_height: Option<u32>,
    tracking: u32,
    raise: u32,
    features: Arc<[Arc<str>]>,
    axes: Arc<BTreeMap<Arc<str>, Real>>,
}

#[derive(PartialEq, Eq, Hash)]
struct Key {
    runs: Vec<(Arc<str>, StyleKey)>,
    lines: Option<usize>,
    /// The width it breaks at and whether it reaches both sides.
    broken: Option<(u64, bool)>,
}

impl Key {
    fn new(words: &Words, width: Option<f64>) -> Self {
        let runs = words.runs.iter().map(|run| {
            let style = &run.style;
            let key = StyleKey {
                font: style.font.clone(),
                size: style.size.to_bits(),
                weight: style.weight.to_bits(),
                italic: style.italic,
                line_height: style.line_height.map(f32::to_bits),
                tracking: style.tracking.to_bits(),
                raise: style.raise.to_bits(),
                features: style.features.clone(),
                axes: style.axes.clone(),
            };
            (run.text.clone(), key)
        });
        Self {
            runs: runs.collect(),
            lines: words.lines,
            broken: width.map(|width| (width.to_bits(), words.align == TextAlign::Justify)),
        }
    }
}

#[derive(Default)]
struct Shelf {
    version: u64,
    clock: u64,
    texts: HashMap<Key, (u64, Arc<SetText>)>,
}

impl Shelf {
    /// Once there are this many, drops the half that was used longest ago.
    fn trim(&mut self, most: usize) {
        if self.texts.len() < most || self.texts.is_empty() {
            return;
        }
        let mut used: Vec<_> = self.texts.values().map(|(used, _)| *used).collect();
        let middle = used.len() / 2;
        let (_, middle, _) = used.select_nth_unstable(middle);
        let middle = *middle;
        self.texts.retain(|_, (used, _)| *used > middle);
    }
}

/// Text that has already been set. Clones share it.
#[derive(Clone, Default)]
pub struct TextCache(Arc<Mutex<Shelf>>);

impl TextCache {
    fn get(&self, key: &Key, version: u64) -> Option<Arc<SetText>> {
        let mut shelf = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if shelf.version != version {
            shelf.version = version;
            shelf.texts.clear();
        }
        shelf.clock += 1;
        let clock = shelf.clock;
        let (used, text) = shelf.texts.get_mut(key)?;
        *used = clock;
        Some(text.clone())
    }

    fn put(&self, key: Key, version: u64, text: &Arc<SetText>) {
        let mut shelf = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if shelf.version != version {
            return;
        }
        shelf.trim(KEPT);
        let clock = shelf.clock;
        shelf.texts.insert(key, (clock, text.clone()));
    }

    /// How many pieces of text it holds.
    #[must_use]
    pub fn len(&self) -> usize {
        let shelf = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        shelf.texts.len()
    }

    /// Whether it holds nothing.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// Sets text. Each thread needs its own, and they can share a [`TextCache`].
pub struct Typesetter {
    fonts: Fonts,
    cache: TextCache,
    collection: FontCollection,
    provider: TypefaceFontProvider,
    /// The faces it has told Skia of, and the space each puts between letters.
    known: HashMap<Arc<str>, Spacing>,
}

impl Typesetter {
    /// A typesetter that uses these fonts and shares this cache.
    #[must_use]
    pub fn new(fonts: Fonts, cache: TextCache) -> Self {
        let provider = TypefaceFontProvider::new();
        let mut collection = FontCollection::new();
        collection.set_asset_font_manager(Some(provider.clone().into()));
        // The system's fonts fill in for characters a font lacks, such as emoji.
        collection.set_default_font_manager(Some(system(Clone::clone)), None);
        collection.paragraph_cache_mut().turn_on(false);
        Self {
            fonts,
            cache,
            collection,
            provider,
            known: HashMap::new(),
        }
    }

    /// The fonts it uses.
    #[must_use]
    pub const fn fonts(&self) -> &Fonts {
        &self.fonts
    }

    /// Sets words in lines at most `width` wide. Without a width they break
    /// only where they say so.
    pub fn set(&mut self, words: &Words, width: Option<f64>) -> Arc<SetText> {
        let whole = self.at(words, None);
        match width {
            Some(width) if whole.size.w > width + SLACK => self.at(words, Some(width.max(0.0))),
            _ => whole,
        }
    }

    fn at(&mut self, words: &Words, width: Option<f64>) -> Arc<SetText> {
        let version = self.fonts.version();
        let key = Key::new(words, width);
        if let Some(text) = self.cache.get(&key, version) {
            return text;
        }
        let (mut paragraph, spaced) = self.paragraph(words, words.align == TextAlign::Justify);
        paragraph.layout(width.map_or(f32::INFINITY, |width| px(width + SLACK)));
        let text = Arc::new(collect(&mut paragraph, words, spaced, width.is_none()));
        self.cache.put(key, version, &text);
        text
    }

    /// Words ready to be set, and the most space between two of its letters.
    fn paragraph(&mut self, words: &Words, justify: bool) -> (Paragraph, f32) {
        let raised = words.raised();
        let styles: Vec<_> = words
            .runs
            .iter()
            .enumerate()
            .map(|(at, run)| {
                let mut style = self.style(&run.style, at);
                // Whole units keep lines whole. The letters themselves are put
                // where they belong afterwards.
                style.set_baseline_shift((raised - run.style.raise).round());
                style
            })
            .collect();
        let text = words.text();
        let mut style = ParagraphStyle::new();
        style
            .set_text_align(if justify {
                SkAlign::Justify
            } else {
                SkAlign::Left
            })
            .set_text_direction(direction(&text))
            .set_apply_rounding_hack(false)
            .set_replace_tab_characters(true)
            .turn_hinting_off();
        if let Some(first) = styles.first() {
            style.set_text_style(first);
        }
        if let Some(lines) = words.lines {
            style.set_max_lines(lines.max(1)).set_ellipsis("\u{2026}");
        }
        let spaced = styles.iter().map(|own| own.letter_spacing().abs());
        let spaced = spaced.fold(0.0, f32::max);
        let mut builder = ParagraphBuilder::new(&style, self.collection.clone());
        for (run, style) in words.runs.iter().zip(&styles) {
            builder.push_style(style);
            builder.add_text(&*run.text);
            builder.pop();
        }
        (builder.build(), spaced)
    }

    fn style(&mut self, style: &TextStyle, run: usize) -> SkTextStyle {
        let pick = self.fonts.pick(style);
        let provider = &mut self.provider;
        let spacing = self.known.entry(pick.alias.clone()).or_insert_with(|| {
            provider.register_typeface(pick.typeface.clone(), Some(&*pick.alias));
            Spacing::of(&pick.typeface)
        });
        let space = style.tracking + spacing.at(style.size);
        // Skia thickens and slants a face when it is asked for more than the
        // face has, so ask for exactly what it has unless that is wanted.
        let own = pick.typeface.font_style();
        let weight = if pick.fake_bold {
            Weight::from((*own.weight() + 200).max(*Weight::SEMI_BOLD))
        } else {
            own.weight()
        };
        let slant = if pick.fake_italic {
            Slant::Italic
        } else {
            own.slant()
        };
        let mut out = SkTextStyle::new();
        out.set_font_families(&[&*pick.alias])
            .set_font_style(FontStyle::new(weight, Width::NORMAL, slant))
            .set_font_size(style.size)
            .set_letter_spacing(space)
            .set_font_edging(Edging::AntiAlias)
            .set_font_hinting(FontHinting::None)
            .set_subpixel(true);
        if let Some(lines) = style.line_height {
            out.set_height_override(true)
                .set_height(whole_lines(style.size, lines))
                .set_half_leading(true);
        }
        for (feature, value) in style.features.iter().filter_map(|text| font_feature(text)) {
            out.add_font_feature(feature, value);
        }
        // The colour carries the run's number, so glyphs can be told apart
        // when they come back.
        let mut paint = Paint::default();
        paint.set_color(run_color(run));
        out.set_foreground_paint(&paint);
        out
    }
}

/// How much wider letters are to `FreeType` than to the Mac. It scales a font by
/// a rounded number, so letters that should be 22 wide may be 22.0003.
///
/// That is far too little to see. But a width is rounded up, so without it a
/// layout could come out a whole unit apart from the same one elsewhere.
#[expect(clippy::cast_possible_truncation, reason = "drawing works in f32")]
fn wider(glyphs: &Glyphs) -> f32 {
    let units = glyphs.font.typeface().units_per_em().unwrap_or(1000);
    let scale = f64::from(glyphs.font.size()) * 64.0 * 65536.0 / f64::from(units);
    let start = glyphs.at.first().map_or(0.0, |at| at.x);
    (f64::from(glyphs.end - start) * (scale.round() / scale - 1.0)) as f32
}

/// How tall the lines of some letters are: a multiple of their size, but always
/// a whole number of units.
#[must_use]
pub fn line_height(size: f32, lines: f32) -> f64 {
    // Four decimals bring back what was written, such as 1.05.
    let written = (f64::from(lines) * 1e4).round() / 1e4;
    (f64::from(size) * written).round()
}

/// The line height that makes each line a whole number of units tall. Skia
/// rounds the height itself, but only after it has placed the letters in the
/// height it was given.
#[expect(clippy::cast_possible_truncation, reason = "drawing works in f32")]
fn whole_lines(size: f32, lines: f32) -> f32 {
    (line_height(size, lines) / f64::from(size)) as f32
}

/// A colour no other run of the text has.
fn run_color(run: usize) -> Color {
    let number = u32::try_from(run).unwrap_or(u32::MAX) & 0x00FF_FFFF;
    Color::new(0xFF00_0000 | number)
}

/// An OpenType feature as people write it: `tnum`, `ss01=2`, `liga=0` or
/// `-liga`.
#[must_use]
pub fn font_feature(text: &str) -> Option<(&str, i32)> {
    let text = text.trim().trim_matches(['"', '\'']);
    let (name, value) = match text.split_once(['=', ' ']) {
        Some((name, "on")) => (name, 1),
        Some((name, "off")) => (name, 0),
        Some((name, value)) => (name, value.trim().parse().ok()?),
        None => text
            .strip_prefix('-')
            .map_or((text.trim_start_matches('+'), 1), |name| (name, 0)),
    };
    let name = name.trim_matches(['"', '\'']);
    (name.len() == 4 && name.is_ascii()).then_some((name, value))
}

/// The direction of a text, which its first letter decides.
fn direction(text: &str) -> TextDirection {
    let strong = text.chars().find(|letter| letter.is_alphabetic());
    match strong {
        Some('\u{0590}'..='\u{08FF}' | '\u{FB1D}'..='\u{FDFF}' | '\u{FE70}'..='\u{FEFF}') => {
            TextDirection::RTL
        }
        _ => TextDirection::LTR,
    }
}

/// Turns Skia's paragraph into lines and glyphs of our own. Spaces at the end
/// of a line hang over the side of a box, but make room in text that is as wide
/// as it likes.
fn collect(paragraph: &mut Paragraph, words: &Words, spaced: f32, is_free: bool) -> SetText {
    let text = words.text();
    if text.is_empty() {
        return empty(paragraph);
    }
    let mut lines = lines(paragraph, &text);
    let mut glyphs = glyphs(paragraph, words);
    let raised = words.raised();
    // Skia starts a line half a letter space in. CSS starts it at the edge,
    // where it lines up with text that has no tracking.
    let half = spaced / 2.0;
    for (at, line) in lines.iter_mut().enumerate() {
        let here = |glyphs: &&mut Glyphs| glyphs.line == at;
        let first = glyphs
            .iter_mut()
            .filter(here)
            .flat_map(|glyphs| glyphs.at.iter().map(|at| at.x))
            .reduce(f32::min);
        let shift = first.map_or(0.0, |first| first.clamp(-half, half));
        let is_level =
            |own: &&Glyphs| own.line == at && raise(words, own).to_bits() == raised.to_bits();
        if let Some(level) = glyphs.iter().find(is_level).and_then(|own| own.at.first()) {
            line.baseline = level.y;
        }
        for glyphs in glyphs.iter_mut().filter(here) {
            let raise = raise(words, glyphs);
            if raise != 0.0 {
                let y = line.baseline - raise;
                glyphs.at.iter_mut().for_each(|at| at.y = y);
            }
            glyphs.at.iter_mut().for_each(|at| at.x -= shift);
            glyphs.end -= shift;
            glyphs.blob = blob(&glyphs.font, &glyphs.ids, &glyphs.at);
        }
    }
    let width = lines
        .iter()
        .enumerate()
        .map(|(at, line)| {
            let here = glyphs.iter().filter(|glyphs| glyphs.line == at);
            let trail = if is_free { line.trail } else { 0.0 };
            // On Linux it is FreeType that has measured them.
            let wider = if cfg!(target_os = "linux") {
                0.0
            } else {
                here.map(wider).sum()
            };
            line.width + wider + trail
        })
        .fold(0.0, f32::max);
    let height: f32 = lines.iter().map(|line| line.height).sum();
    SetText {
        size: TextSize {
            // A whole number, so that what comes after it is sharp.
            w: f64::from(width).ceil(),
            h: f64::from(height),
            baseline: lines.first().map_or(0.0, |line| f64::from(line.baseline)),
        },
        lines,
        glyphs,
    }
}

/// How far some letters stand above their line.
fn raise(words: &Words, glyphs: &Glyphs) -> f32 {
    let run = words.runs.get(glyphs.run);
    run.map_or(0.0, |run| run.style.raise)
}

/// Text without words is as tall as a line of them.
fn empty(paragraph: &Paragraph) -> SetText {
    let line = Line {
        top: 0.0,
        height: paragraph.height(),
        baseline: paragraph.alphabetic_baseline().round(),
        width: 0.0,
        trail: 0.0,
        bytes: 0..0,
    };
    SetText {
        size: TextSize {
            w: 0.0,
            h: f64::from(line.height),
            baseline: f64::from(line.baseline),
        },
        lines: vec![line],
        glyphs: Vec::new(),
    }
}

fn lines(paragraph: &Paragraph, text: &str) -> Vec<Line> {
    let bytes = Utf16::new(text);
    let (mut top, mut from) = (0.0, 0);
    paragraph
        .get_line_metrics()
        .iter()
        .map(|line| {
            let spaces = line.end_excluding_whitespaces..line.end_index;
            let line = Line {
                top,
                height: px(line.height),
                baseline: px(line.baseline).round(),
                width: px(line.width),
                trail: wide(paragraph, spaces),
                bytes: from..bytes.at(line.end_including_newline).max(from),
            };
            top += line.height;
            from = line.bytes.end;
            line
        })
        .collect()
}

/// How wide a stretch of a line is, counted in UTF-16.
fn wide(paragraph: &Paragraph, stretch: Range<usize>) -> f32 {
    if stretch.is_empty() {
        return 0.0;
    }
    let (height, width) = (RectHeightStyle::Tight, RectWidthStyle::Tight);
    let places = paragraph.get_rects_for_range(stretch, height, width);
    places.iter().map(|place| place.rect.width()).sum()
}

fn glyphs(paragraph: &mut Paragraph, words: &Words) -> Vec<Glyphs> {
    // Where each run's bytes end, to tell which one a glyph belongs to.
    let ends: Vec<_> = words
        .runs
        .iter()
        .scan(0, |end, run| {
            *end += run.text.len();
            Some(*end)
        })
        .collect();
    let mut glyphs = Vec::new();
    paragraph.visit(|line, info| {
        let Some(info) = info.filter(|info| info.count() > 0) else {
            return;
        };
        let origin = info.origin();
        let starts: Vec<_> = info.utf8_starts()[..info.count()]
            .iter()
            .map(|start| *start as usize)
            .collect();
        // The ellipsis comes from the end of the line it closes.
        let first = starts.first().map_or(0, |start| *start);
        let last = words.runs.len().saturating_sub(1);
        glyphs.push(Glyphs {
            line,
            run: ends.partition_point(|end| *end <= first).min(last),
            font: info.font().clone(),
            ids: info.glyphs().to_vec(),
            at: info.positions().iter().map(|at| *at + origin).collect(),
            starts,
            end: info.advance_x(),
            blob: None,
        });
    });
    glyphs
}

fn blob(font: &Font, ids: &[GlyphId], at: &[Point]) -> Option<TextBlob> {
    let mut builder = TextBlobBuilder::new();
    let (to, places) = builder.alloc_run_pos(font, ids.len(), None);
    to.copy_from_slice(ids);
    places.copy_from_slice(at);
    builder.make()
}

/// Turns places counted in UTF-16, as Skia gives them, into bytes.
struct Utf16 {
    /// The byte each UTF-16 unit starts at. Empty when they are the same.
    bytes: Vec<usize>,
    len: usize,
}

impl Utf16 {
    fn new(text: &str) -> Self {
        let mut bytes = Vec::new();
        if !text.is_ascii() {
            for (at, letter) in text.char_indices() {
                bytes.resize(bytes.len() + letter.len_utf16(), at);
            }
            bytes.push(text.len());
        }
        Self {
            bytes,
            len: text.len(),
        }
    }

    fn at(&self, unit: usize) -> usize {
        if self.bytes.is_empty() {
            unit.min(self.len)
        } else {
            self.bytes.get(unit).copied().unwrap_or(self.len)
        }
    }
}

#[cfg(test)]
#[path = "text_tests.rs"]
mod tests;
