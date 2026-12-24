//
//  Zoba
//  shown.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What there is to see of paint while it is being changed.

use skia_safe::{ClipOp, Paint, RRect, Rect as Box, SamplingOptions, canvas::SrcRectConstraint};
use zoba_doc::{FillKind, Rect};
use zoba_draw::{Curve, Picture, Place};
use zoba_file::Color;

use super::{Knob, Swatch, crop::Cut, net_of};
use crate::{
    easel::{Easel, Pen, boxed, fill, px},
    frame::Grip,
    hand::Hand,
    show::{Inks, Showing},
};

/// How big the mark of a colour is.
const CHIP: f64 = 15.0;
/// How much of a picture shows where it is cut off.
const FAINT: f32 = 0.35;
/// How long the corners of the frame around a picture are.
const CORNER: f64 = 14.0;

/// A line that can be seen on any colour.
fn bright(easel: &Easel<'_>, line: &Curve, inks: &Inks) {
    let path = line.path();
    easel.shape(&path, Pen::new(Color::BLACK.with_alpha(70), 3.0), None);
    easel.shape(&path, Pen::new(inks.paper, 1.5), None);
}

/// A round handle that can be seen on any colour.
fn dot(easel: &Easel<'_>, at: Place, is_over: bool, inside: Color, inks: &Inks) {
    let radius = if is_over { 6.0 } else { 4.5 };
    easel.dot(
        at,
        radius + 1.0,
        Pen::new(Color::BLACK.with_alpha(60), 1.0),
        inks.paper,
    );
    easel.dot(at, radius - 1.0, Pen::new(inks.paper, 1.0), inside);
}

/// The mark of a colour: a small square of it.
fn chip(easel: &Easel<'_>, at: Place, color: Color, is_picked: bool, inks: &Inks) {
    let own = |size: f64, round: f32| {
        let rect = Rect::new(at.0 - size / 2.0, at.1 - size / 2.0, size, size);
        RRect::new_rect_xy(boxed(&rect), round, round)
    };
    let canvas = easel.canvas;
    let (edge, around) = if is_picked {
        (inks.pick, CHIP + 5.0)
    } else {
        (Color::BLACK.with_alpha(60), CHIP + 2.0)
    };
    canvas.draw_rrect(own(around, 5.0), &fill(edge));
    canvas.draw_rrect(
        own(if is_picked { CHIP + 1.0 } else { CHIP }, 4.0),
        &fill(inks.paper),
    );
    let inside = own(CHIP - 3.0, 2.5);
    if color.a < 255 {
        // Its left half shows how much of it there is.
        canvas.draw_rrect(inside, &fill(color));
        canvas.save();
        let right = Box::from_xywh(px(at.0), px(at.1 - CHIP), px(CHIP), px(CHIP * 2.0));
        canvas.clip_rect(right, ClipOp::Intersect, true);
        canvas.draw_rrect(inside, &fill(color.with_alpha(255)));
        canvas.restore();
    } else {
        canvas.draw_rrect(inside, &fill(color));
    }
}

impl Hand {
    /// Draws the handles of the paint that is being changed.
    pub(crate) fn draw_coat(&mut self, easel: &Easel<'_>, showing: &Showing<'_>) {
        let Some(swatch) = self.swatch() else { return };
        let inks = &showing.inks;
        let way = self.camera.way().after(&swatch.way());
        if let Some(cut) = swatch.cut() {
            self.draw_cut(easel, &swatch, &cut, showing);
            return;
        }
        let (w, h) = swatch.size();
        let corners = way.corners(&Rect::new(0.0, 0.0, w, h));
        easel.quad(&corners, Pen::new(inks.pick, 1.0), None);
        let own = self.painting.as_ref();
        let (stop, over) = own.map_or((0, None), |own| (own.stop, own.over));
        let on = |(x, y): Place| way.apply(x, y);
        let colors = swatch.colors();
        if let Some(ramp) = swatch.ramp() {
            if let Some(edge) = ramp.edge() {
                let edge = edge.map(on).path();
                easel.shape(&edge, Pen::new(Color::BLACK.with_alpha(40), 2.0), None);
                easel.shape(&edge, Pen::new(inks.paper.with_alpha(170), 1.0), None);
            }
            bright(easel, &ramp.line().map(on), inks);
            if let Some(Knob::Line(along)) = over.filter(|_| self.drag.is_none()) {
                // Where another colour would go.
                easel.dot(
                    on(ramp.place(along)),
                    3.0,
                    Pen::new(inks.paper, 1.0),
                    inks.pick,
                );
            }
        } else if let Some(net) = net_of(&swatch.paint.kind) {
            let on = |(x, y): Place| on((x * w, y * h));
            bright(easel, &net.lines().map(on), inks);
            if let Some(at) = net.places().nth(stop) {
                for side in 0..4 {
                    if let Some(bend) = net.bend(stop, side) {
                        easel.line(on(at), on(bend), Pen::new(inks.pick, 1.0));
                    }
                }
            }
        }
        // What comes first is over the others.
        for (knob, at) in self.knobs(&swatch).into_iter().rev() {
            let is_over = over == Some(knob);
            match knob {
                Knob::Stop(own) => {
                    let color = colors.get(own).copied().unwrap_or(Color::BLACK);
                    if swatch.places().is_empty() {
                        if own == stop {
                            easel.dot(at, 8.0, Pen::new(inks.pick, 2.0), inks.paper);
                        }
                        dot(easel, at, is_over || own == stop, color, inks);
                    } else {
                        chip(easel, at, color, own == stop, inks);
                    }
                }
                Knob::Bend(..) => {
                    let size = if is_over { 8.0 } else { 6.5 };
                    easel.knob(at, 45.0, size, Pen::new(inks.pick, 1.0), inks.paper);
                }
                _ => dot(easel, at, is_over, inks.pick, inks),
            }
        }
    }

    /// Draws a picture where it is cut off as well, and the frame it is seen
    /// through.
    fn draw_cut(&mut self, easel: &Easel<'_>, swatch: &Swatch, cut: &Cut, showing: &Showing<'_>) {
        let FillKind::Image { asset, .. } = &swatch.fill.kind else {
            return;
        };
        let inks = &showing.inks;
        let way = self.camera.way().after(&swatch.way());
        let pictures = &self.view().studio().stock().pictures;
        let canvas = easel.canvas;
        if let Picture::Ready(image) = pictures.get(asset, showing.folder, false) {
            let to = boxed(&cut.whole);
            let from = Box::from(image.bounds());
            let draw = |paint: &Paint| {
                canvas.draw_image_rect_with_sampling_options(
                    &image,
                    Some((&from, SrcRectConstraint::Fast)),
                    to,
                    SamplingOptions::from(skia_safe::CubicResampler::mitchell()),
                    paint,
                );
            };
            canvas.save();
            canvas.concat(&way.matrix());
            let mut faint = Paint::default();
            faint.set_alpha_f(FAINT);
            draw(&faint);
            match self.artist.silhouette(swatch.part.node()) {
                Some(outline) => canvas.clip_path(&outline, ClipOp::Intersect, true),
                None => canvas.clip_rect(boxed(&cut.frame), ClipOp::Intersect, true),
            };
            draw(&Paint::default());
            canvas.restore();
        }
        let on = |x: f64, y: f64| way.apply(x, y);
        easel.quad(
            &way.corners(&cut.whole),
            Pen::new(inks.pick.with_alpha(150), 1.0),
            None,
        );
        let frame = &cut.frame;
        easel.quad(&way.corners(frame), Pen::new(inks.pick, 1.0), None);
        if self.drag.is_some() {
            // Thirds, to place things by.
            let pen = Pen::new(inks.paper.with_alpha(140), 1.0);
            for share in [1.0 / 3.0, 2.0 / 3.0] {
                let (x, y) = (frame.x + frame.w * share, frame.y + frame.h * share);
                easel.line(on(x, frame.y), on(x, frame.bottom()), pen);
                easel.line(on(frame.x, y), on(frame.right(), y), pen);
            }
        }
        let over = self.painting.as_ref().and_then(|own| own.over);
        for grip in Grip::CORNERS {
            let (x, y) = grip.of(cut.whole.w, cut.whole.h);
            let at = on(cut.whole.x + x, cut.whole.y + y);
            dot(easel, at, over == Some(Knob::Corner(grip)), inks.pick, inks);
        }
        self.draw_brackets(easel, swatch, frame, inks);
    }

    /// Thick corners and sides, which move the frame around a picture.
    fn draw_brackets(&self, easel: &Easel<'_>, swatch: &Swatch, frame: &Rect, inks: &Inks) {
        let way = self.camera.way().after(&swatch.way());
        let zoom = way.scale().max(1e-9);
        let (w, h) = (frame.w * zoom, frame.h * zoom);
        let on = |x: f64, y: f64| way.apply(frame.x + x / zoom, frame.y + y / zoom);
        let long = CORNER.min(w / 3.0).min(h / 3.0);
        for grip in Grip::CORNERS.into_iter().chain(Grip::SIDES) {
            let (x, y) = grip.of(w, h);
            let (across, down) = (f64::from(grip.across), f64::from(grip.down));
            let places = if grip.across == 0 {
                vec![on(x - long / 2.0, y), on(x + long / 2.0, y)]
            } else if grip.down == 0 {
                vec![on(x, y - long / 2.0), on(x, y + long / 2.0)]
            } else {
                vec![on(x - across * long, y), on(x, y), on(x, y - down * long)]
            };
            easel.trace(&places, Pen::new(Color::BLACK.with_alpha(90), 5.0));
            easel.trace(&places, Pen::new(inks.paper, 3.0));
        }
    }
}
