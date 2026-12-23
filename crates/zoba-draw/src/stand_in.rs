//
//  Zoba
//  stand_in.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Draws web pages, and what is seen in the place of something that can't be
//! shown.

use skia_safe::{
    Canvas, ClipOp, FilterMode, MipmapMode, Paint, PaintStyle, PathEffect, Rect as SkRect,
    SamplingOptions,
};
use zoba_doc::{Fill, Icon, Node, TextStyle, Words};
use zoba_file::{Color, Pack, TextAlign, VAlign};

use crate::{
    icons::Sketch,
    look::Look,
    num::{px, sk_color},
    scene::Artist,
    shape::Outline,
    text::TextBox,
};

/// The colours of something that isn't there: its edge, its ground, its words.
pub(crate) const EDGE: Color = Color::rgb(0xD9, 0x6C, 0x5F);
const GROUND: Color = Color::rgb(0xFD, 0xF1, 0xEF);
const WORDS: Color = Color::rgb(0xA8, 0x43, 0x37);

/// The colours of a web page that hasn't been opened.
const PAPER: Color = Color::rgb(0xF4, 0xF4, 0xF5);
const QUIET: Color = Color::rgb(0xA1, 0xA1, 0xAA);
const ADDRESS: Color = Color::rgb(0x71, 0x71, 0x7A);

/// Room between words and the sides of the box they are in.
const ROOM: f64 = 12.0;

impl Artist {
    /// Draws a web page, or a card with its address until there is a picture
    /// of it.
    pub(crate) fn web(
        &mut self,
        canvas: &Canvas,
        node: &Node,
        url: &str,
        look: &Look<'_>,
        outline: &Outline,
    ) {
        let area = SkRect::from_wh(px(node.rect.w), px(node.rect.h));
        canvas.save();
        outline.clip(canvas, ClipOp::Intersect);
        if let Some(page) = (look.live)(node) {
            canvas.draw_image_rect_with_sampling_options(
                &page,
                None,
                area,
                SamplingOptions::new(FilterMode::Linear, MipmapMode::Linear),
                &Paint::default(),
            );
        } else {
            if node.fills.is_empty() {
                canvas.draw_rect(area, &flat(PAPER));
            }
            self.address(canvas, node, url);
        }
        canvas.restore();
    }

    /// A globe, and where the page is.
    fn address(&mut self, canvas: &Canvas, node: &Node, url: &str) {
        let side = (node.rect.w.min(node.rect.h) / 4.0).clamp(12.0, 32.0);
        let has_words = node.rect.h > side + 40.0 && node.rect.w > 80.0;
        let top = (node.rect.h - side) / 2.0 - if has_words { 14.0 } else { 0.0 };
        let globe = Icon {
            pack: Pack::Lucide,
            name: "globe".into(),
            weight: 300.0,
        };
        if let Sketch::Ready(drawing) = self.icons.sketch(&globe, self.setter.fonts()) {
            canvas.save();
            canvas.translate((px((node.rect.w - side) / 2.0), px(top)));
            let path = drawing.outline(side, side).path();
            canvas.draw_path(&path, &flat(QUIET));
            canvas.restore();
        }
        if has_words {
            let shown = url
                .trim_start_matches("https://")
                .trim_start_matches("http://")
                .trim_end_matches('/');
            let mut words = caption(shown, 13.0, ADDRESS);
            words.lines = Some(1);
            words.v_align = VAlign::Top;
            canvas.save();
            canvas.translate((0.0, px(top + side + 12.0)));
            self.caption(canvas, &words, node.rect.w, 20.0);
            canvas.restore();
        }
    }

    /// Says why something isn't there, in the box it would have been in.
    pub(crate) fn absent(&mut self, canvas: &Canvas, node: &Node, why: &str, outline: &Outline) {
        outline.draw(canvas, &flat(GROUND));
        let mut pen = flat(EDGE);
        pen.set_style(PaintStyle::Stroke)
            .set_stroke_width(2.0)
            .set_path_effect(PathEffect::dash(&[5.0, 4.0], 0.0));
        canvas.save();
        outline.clip(canvas, ClipOp::Intersect);
        canvas.draw_path(&outline.path(), &pen);
        if node.rect.w > 60.0 && node.rect.h > 24.0 {
            let words = caption(why, 12.0, WORDS);
            self.caption(canvas, &words, node.rect.w, node.rect.h);
        }
        canvas.restore();
    }

    fn caption(&mut self, canvas: &Canvas, words: &Words, w: f64, h: f64) {
        let w = w - ROOM * 2.0;
        let text = self.setter.set(words, Some(w));
        canvas.save();
        canvas.translate((px(ROOM), 0.0));
        text.draw(canvas, words, TextBox::new(words, w, h), &mut |style| {
            let paints = style.fills.iter().filter_map(|fill| match fill.kind {
                zoba_doc::FillKind::Solid(color) => Some(flat(color)),
                _ => None,
            });
            paints.collect()
        });
        canvas.restore();
    }
}

/// Words in the middle of a box, in one colour.
fn caption(text: &str, size: f32, color: Color) -> Words {
    let style = TextStyle {
        size,
        line_height: Some(1.4),
        fills: [Fill::from(color)].into(),
        ..TextStyle::default()
    };
    Words {
        align: TextAlign::Center,
        v_align: VAlign::Middle,
        ..Words::plain(text.into(), style)
    }
}

fn flat(color: Color) -> Paint {
    let mut paint = Paint::default();
    paint
        .set_anti_alias(true)
        .set_color4f(sk_color(color), None);
    paint
}

#[cfg(test)]
#[path = "stand_in_tests.rs"]
mod tests;
