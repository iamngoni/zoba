//
//  Zoba
//  words.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Turns the words of an SVG into text layers.

use std::{collections::BTreeMap, str, sync::Arc};

use resvg::{
    tiny_skia::{Point, Rect, Transform},
    usvg::{
        BaselineShift, Fill, FontFamily, FontStretch, FontStyle, Paint, Text, TextAnchor,
        TextChunk, TextFlow, TextSpan, WritingMode, layout,
    },
};
use serde_json::{Value as Json, json};
use zoba_doc::{TextRun, TextStyle, Words};
use zoba_draw::has_font;
use zoba_file::{Real, TextAlign, VAlign};
use zoba_layout::TextSize;

use super::{Reader, name, number, shape::even, small, tidy};

/// Words that look the same.
struct Run<'a> {
    text: String,
    style: Arc<TextStyle>,
    fill: &'a Fill,
}

/// Words that stand on one line.
struct Line<'a> {
    runs: Vec<Run<'a>>,
    anchor: TextAnchor,
    /// Where it starts, ends or has its middle, whatever holds it.
    x: f32,
    /// How far down it stands.
    y: f32,
    /// How wide it is.
    width: f32,
}

/// Lines that belong together.
struct Block<'a> {
    lines: Vec<Line<'a>>,
    /// How far one is below another.
    step: Option<f32>,
}

impl Reader<'_> {
    /// Text as layers, or as the shapes of its letters when no layer can have
    /// them where they are.
    pub(super) fn text(&mut self, text: &Text) -> Vec<Json> {
        self.words(text).unwrap_or_else(|| {
            let letters = text.flattened();
            let mut layers = self.within(letters.transform(), |own| own.children(letters));
            if let ([only], Some(name)) = (layers.as_mut_slice(), name(text.id())) {
                only["name"] = json!(name);
            }
            layers
        })
    }

    fn words(&mut self, text: &Text) -> Option<Vec<Json>> {
        let to = self.at;
        let scale = even(to).filter(|_| to.sx * to.sy > to.kx * to.ky)?;
        let mut lines = lines(text, scale)?;
        for line in &mut lines {
            line.width = small(self.size(&line.runs, line.anchor).w);
        }
        let name = name(text.id());
        let blocks = stacked(joined(lines)).into_iter();
        blocks
            .map(|block| {
                let mut layer = self.block(&block, to, scale)?;
                if let Some(name) = &name {
                    layer["name"] = json!(name);
                }
                Some(layer)
            })
            .collect()
    }

    fn size(&mut self, runs: &[Run<'_>], anchor: TextAnchor) -> TextSize {
        let run = |run: &Run<'_>| TextRun {
            text: run.text.as_str().into(),
            style: Arc::clone(&run.style),
        };
        let words = Words {
            runs: runs.iter().map(run).collect(),
            align: align(anchor),
            v_align: VAlign::Top,
            lines: None,
        };
        self.measure.text(&words, None)
    }

    fn block(&mut self, block: &Block<'_>, to: Transform, scale: f32) -> Option<Json> {
        let first = block.lines.first()?;
        let mut runs: Vec<Run<'_>> = Vec::new();
        for line in &block.lines {
            if let Some(last) = runs.last_mut() {
                last.text.push('\n');
            }
            for run in &line.runs {
                push(&mut runs, run.again());
            }
        }
        let height = block.step.map(|step| step / first.size());
        for run in &mut runs {
            Arc::make_mut(&mut run.style).line_height = height;
        }
        let size = self.size(&runs, first.anchor);
        let (wide, high) = (small(size.w), small(size.h));
        let left = match first.anchor {
            TextAnchor::Start => first.x,
            TextAnchor::Middle => first.x - wide / 2.0,
            TextAnchor::End => first.x - wide,
        };
        let top = first.y - small(size.baseline);
        // Layers turn about their middle.
        let mut middle = Point::from_xy((left + wide / 2.0) / scale, (top + high / 2.0) / scale);
        to.map_point(&mut middle);
        let bounds = Rect::from_xywh(middle.x - wide / 2.0, middle.y - high / 2.0, wide, high)?;
        let turn = to.ky.atan2(to.sx).to_degrees();
        let is_level = turn.abs() < 0.001;
        let mut inked = Vec::new();
        for run in &runs {
            let paint = run.fill.paint();
            if !is_level && !matches!(paint, Paint::Color(_)) {
                return None;
            }
            let fill = self.paint(paint, run.fill.opacity(), to, bounds)?;
            inked.push(run.json(&fill));
        }
        let mut layer = if inked.len() == 1 {
            inked.remove(0)
        } else {
            json!({"runs": inked})
        };
        layer["type"] = json!("text");
        layer["x"] = number(bounds.x());
        layer["y"] = number(bounds.y());
        if !is_level {
            layer["rotate"] = number(turn);
        }
        if let Some(height) = height {
            layer["lineHeight"] = number(height);
        }
        if first.anchor != TextAnchor::Start {
            layer["textAlign"] = json!(align(first.anchor).word());
        }
        Some(layer)
    }
}

/// How far some words stand above their line.
fn raise(span: &TextSpan) -> f32 {
    let size = span.font_size().get();
    let shifts = span.baseline_shift().iter().map(|own| match own {
        BaselineShift::Baseline => 0.0,
        // Fonts have their own idea of these, and most of them this one.
        BaselineShift::Superscript => size * 0.4,
        BaselineShift::Subscript => size * -0.2,
        BaselineShift::Number(own) => *own,
    });
    shifts.sum()
}

impl<'a> Run<'a> {
    /// None when a text layer can't look like that.
    fn new(chunk: &TextChunk, span: &'a TextSpan, scale: f32) -> Option<Self> {
        let font = span.font();
        let is_plain = span.is_visible()
            && span.stroke().is_none()
            && !span.small_caps()
            && span.word_spacing() == 0.0
            && span.text_length().is_none()
            && span.decoration().overline().is_none()
            && font.stretch() == FontStretch::Normal;
        if !is_plain {
            return None;
        }
        let mut weight = f32::from(font.weight());
        let mut axes = BTreeMap::new();
        for axis in font.variations() {
            match &axis.tag {
                b"wght" => weight = axis.value,
                // What is slanted, wide or large is known already.
                b"ital" | b"slnt" | b"wdth" | b"opsz" => {}
                tag => {
                    let tag = str::from_utf8(tag).ok()?;
                    axes.insert(Arc::from(tag), Real::new(f64::from(axis.value))?);
                }
            }
        }
        let style = TextStyle {
            font: family(font.families()).into(),
            size: rounded(span.font_size().get() * scale),
            weight,
            axes: Arc::new(axes),
            italic: font.style() != FontStyle::Normal,
            tracking: rounded(span.letter_spacing() * scale),
            raise: rounded(raise(span) * scale),
            underline: span.decoration().underline().is_some(),
            strike: span.decoration().line_through().is_some(),
            ..TextStyle::default()
        };
        Some(Self {
            text: chunk.text().get(span.start()..span.end())?.to_owned(),
            style: Arc::new(style),
            fill: span.fill()?,
        })
    }

    fn again(&self) -> Self {
        Self {
            text: self.text.clone(),
            style: Arc::clone(&self.style),
            fill: self.fill,
        }
    }

    /// Whether other words look like these.
    fn is_like(&self, other: &Self) -> bool {
        let is_same = match (self.fill.paint(), other.fill.paint()) {
            (Paint::Color(own), Paint::Color(other)) => own == other,
            (Paint::LinearGradient(own), Paint::LinearGradient(other)) => own.id() == other.id(),
            (Paint::RadialGradient(own), Paint::RadialGradient(other)) => own.id() == other.id(),
            _ => false,
        };
        is_same && self.fill.opacity() == other.fill.opacity() && self.style == other.style
    }

    fn json(&self, fill: &Json) -> Json {
        let style = &self.style;
        let mut run = json!({
            "text": self.text,
            "font": &*style.font,
            "size": number(style.size),
            "fill": fill,
        });
        if (style.weight - 400.0).abs() > 0.5 {
            run["weight"] = number(style.weight);
        }
        if style.raise != 0.0 {
            run["raise"] = number(style.raise);
        }
        if style.tracking != 0.0 {
            run["tracking"] = number(style.tracking);
        }
        if !style.axes.is_empty() {
            let axes = style.axes.iter();
            run["axes"] = axes
                .map(|(tag, value)| (tag.to_string(), json!(value.get())))
                .collect();
        }
        for (key, is_on) in [
            ("italic", style.italic),
            ("underline", style.underline),
            ("strike", style.strike),
        ] {
            if is_on {
                run[key] = json!(true);
            }
        }
        run
    }
}

impl Line<'_> {
    /// How large its letters are.
    fn size(&self) -> f32 {
        self.runs.first().map_or(1.0, |run| run.style.size)
    }
}

/// The lines of a text, where its letters have ended up. None when they
/// aren't where letters are on their own.
fn lines(text: &Text, scale: f32) -> Option<Vec<Line<'_>>> {
    let spans = text.chunks().iter().map(|chunk| chunk.spans().len());
    let is_plain = text.writing_mode() == WritingMode::LeftToRight
        && text.rotate().iter().all(|turn| *turn == 0.0)
        // Words without letters in any font were left out.
        && spans.sum::<usize>() == text.layouted().len();
    if !is_plain {
        return None;
    }
    let mut set = text.layouted().iter();
    let mut letters = 0;
    let mut lines = Vec::new();
    for chunk in text.chunks() {
        let count = chunk.text().chars().count();
        // Only the first letter may be moved, and the others with it.
        let is_moved = |moves: &[f32]| {
            let mut others = moves.iter().skip(letters + 1).take(count.saturating_sub(1));
            others.any(|by| *by != 0.0)
        };
        let is_plain = matches!(chunk.text_flow(), TextFlow::Linear);
        if !is_plain || is_moved(text.dx()) || is_moved(text.dy()) {
            return None;
        }
        let shift = text.dx().get(letters).copied().unwrap_or(0.0);
        letters += count;
        let mut line: Option<Line<'_>> = None;
        for span in chunk.spans() {
            let run = Run::new(chunk, span, scale)?;
            let (start, y) = stand(set.next()?)?;
            if let Some(line) = &mut line {
                // Letters that stand higher than others need a line of their
                // own.
                if (line.y - y * scale).abs() > 0.01 * line.size() {
                    return None;
                }
                push(&mut line.runs, run);
                continue;
            }
            let (anchor, x) = match (chunk.anchor(), chunk.x()) {
                (TextAnchor::Start, _) | (_, None) => (TextAnchor::Start, start),
                (anchor, Some(x)) => (anchor, x + shift),
            };
            line = Some(Line {
                runs: vec![run],
                anchor,
                x: x * scale,
                y: y * scale,
                width: 0.0,
            });
        }
        let has_words = |line: &Line<'_>| line.runs.iter().any(|run| !run.text.trim().is_empty());
        lines.extend(line.filter(has_words));
    }
    Some(lines)
}

/// Where the first of some letters starts, and how far down it stands.
fn stand(set: &layout::Span) -> Option<(f32, f32)> {
    let places = set
        .positioned_glyphs
        .iter()
        .map(layout::PositionedGlyph::transform);
    let first = places.min_by(|a, b| a.tx.total_cmp(&b.tx))?;
    Some((first.tx, first.ty))
}

/// Adds words to others, as one when they look alike.
fn push<'a>(runs: &mut Vec<Run<'a>>, run: Run<'a>) {
    match runs.last_mut() {
        Some(last) if last.is_like(&run) => last.text.push_str(&run.text),
        _ => runs.push(run),
    }
}

/// Puts words together that follow each other on a line.
fn joined(lines: Vec<Line<'_>>) -> Vec<Line<'_>> {
    let mut all: Vec<Line<'_>> = Vec::new();
    for line in lines {
        let last = all.last_mut().filter(|last| {
            let size = last.size();
            [last.anchor, line.anchor] == [TextAnchor::Start; 2]
                && (last.y - line.y).abs() < 0.02 * size
                && (last.x + last.width - line.x).abs() < 0.12 * size
        });
        if let Some(last) = last {
            last.width = line.x + line.width - last.x;
            for run in line.runs {
                push(&mut last.runs, run);
            }
        } else {
            all.push(line);
        }
    }
    all
}

/// Puts lines together that are evenly below each other.
fn stacked(lines: Vec<Line<'_>>) -> Vec<Block<'_>> {
    let mut all: Vec<Block<'_>> = Vec::new();
    for line in lines {
        let next = all.last_mut().and_then(|block| {
            let last = block.lines.last()?;
            let size = last.size();
            let step = line.y - last.y;
            let is_next = last.anchor == line.anchor
                && (last.x - line.x).abs() < 0.02 * size
                && (0.8..3.0).contains(&(step / size))
                && block
                    .step
                    .is_none_or(|own| (own - step).abs() < 0.02 * size)
                && last.runs.iter().chain(&line.runs).all(|run| {
                    let own = run.style.size;
                    (own - size).abs() < 0.01 * size
                });
            is_next.then_some((block, step))
        });
        if let Some((block, step)) = next {
            block.step.get_or_insert(step);
            block.lines.push(line);
        } else {
            all.push(Block {
                lines: vec![line],
                step: None,
            });
        }
    }
    all
}

/// The first family that is there, else the first that was asked for.
fn family(families: &[FontFamily]) -> String {
    let has = |name: &str| has_font(name) || zoba_fonts::known(name).is_some();
    let word = |family: &FontFamily| match family {
        FontFamily::Named(name) => name.clone(),
        FontFamily::Serif => "Times".to_owned(),
        FontFamily::Monospace => "Menlo".to_owned(),
        FontFamily::SansSerif | FontFamily::Cursive | FontFamily::Fantasy => "Helvetica".to_owned(),
    };
    let there = families.iter().map(word).find(|name| has(name));
    let first = || families.first().map(word);
    there.or_else(first).unwrap_or_else(|| "Inter".to_owned())
}

fn align(anchor: TextAnchor) -> TextAlign {
    match anchor {
        TextAnchor::Start => TextAlign::Left,
        TextAnchor::Middle => TextAlign::Center,
        TextAnchor::End => TextAlign::Right,
    }
}

fn rounded(value: f32) -> f32 {
    small(tidy(f64::from(value)))
}
