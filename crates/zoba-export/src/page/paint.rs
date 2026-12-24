//
//  Zoba
//  paint.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! The fills, borders and shadows of a box.
//!
//! In a design a border takes no room. Browsers give one some, so here a
//! border is mostly a shadow without a blur, which looks the same and moves
//! nothing.

use zoba_doc::{Border, Fx, Node, Rect, Shape, Sides};
use zoba_draw::{Cover, css_name};
use zoba_file::{Bind, Blend, Cap, Effect, EffectKind, Key, Paints, Real, Stroke, Value};

use super::{
    Writer, called,
    element::{Element, Place, Sheet},
    ink::Written,
    shape::{outside, written_fill},
    size::SLACK,
    style::{Style, number, percent, px, sides},
    vars::{Said, number_in},
};
use crate::vars::uses::Use;

/// The shadows of a box, with the topmost first.
#[derive(Debug, Default)]
struct Shadows {
    inside: Vec<String>,
    outside: Vec<String>,
}

/// A shadow as a style sheet has it.
pub(crate) struct Shadow {
    /// How far it falls across and down, and how soft it is.
    pub lengths: [String; 3],
    /// How much bigger it is than what it falls from.
    spread: Option<String>,
    pub color: String,
}

impl Shadow {
    /// The shadow of a box.
    fn of_box(&self) -> String {
        let [x, y, blur] = &self.lengths;
        let spread = self.spread.as_ref();
        let spread = spread.map_or_else(String::new, |spread| format!(" {spread}"));
        format!("{x} {y} {blur}{spread} {}", self.color)
    }

    /// The shadow of whatever has been drawn.
    fn of_drawing(&self) -> String {
        let [x, y, blur] = &self.lengths;
        // This blur counts from the middle, and that of a box all of it.
        format!("drop-shadow({x} {y} {} {})", times(blur, 0.5), self.color)
    }
}

/// A border that is as thick as this on each side, half of it on either side
/// of the edge or all of it on one.
struct Line<'p> {
    border: &'p Border,
    /// What was written for it.
    stroke: Option<&'p Stroke>,
}

impl Line<'_> {
    fn widths(&self) -> [f64; 4] {
        let Sides {
            top,
            right,
            bottom,
            left,
        } = self.border.width;
        [top, right, bottom, left]
    }

    fn binds(&self) -> [Option<&Bind<Real>>; 4] {
        let edges = self.stroke.map(|stroke| &stroke.width);
        [
            edges.map(|edges| &edges.top),
            edges.map(|edges| &edges.right),
            edges.map(|edges| &edges.bottom),
            edges.map(|edges| &edges.left),
        ]
    }

    fn paints(&self) -> Option<&Paints> {
        self.stroke.map(|stroke| &stroke.paint)
    }
}

/// How a line is drawn, in the words of a style sheet.
fn kind_of(border: &Border) -> &'static str {
    match border.dash.first() {
        None => "solid",
        Some(first) if border.cap == Cap::Round && *first <= 0.1 => "dotted",
        Some(_) => "dashed",
    }
}

/// The other way round.
pub(crate) fn minus(length: &str) -> String {
    if length == "0" {
        "0".to_owned()
    } else if length.starts_with(|first: char| first.is_ascii_digit()) {
        format!("-{length}")
    } else if let Some(length) = length.strip_prefix('-') {
        length.to_owned()
    } else {
        format!("calc({length} * -1)")
    }
}

/// A part of a length.
pub(crate) fn times(length: &str, by: f64) -> String {
    if (by - 1.0).abs() < SLACK {
        return length.to_owned();
    }
    let digits = length
        .strip_suffix("px")
        .and_then(|own| own.parse::<f64>().ok());
    digits.map_or_else(
        || format!("calc({length} * {})", number(by)),
        |own| px(own * by),
    )
}

/// What was written for each border. Those without a width or paint were left
/// out.
pub(crate) fn strokes<'p>(part: Said<'p, '_>, count: usize) -> Vec<Option<&'p Stroke>> {
    let all = match part.and_then(|part| part.layer.get(Key::Stroke)) {
        Some(Value::Strokes(strokes)) => strokes.iter().map(Some).collect(),
        _ => Vec::new(),
    };
    if all.len() == count {
        all
    } else {
        vec![None; count]
    }
}

fn effects<'p>(part: Said<'p, '_>, count: usize) -> Vec<Option<&'p Effect>> {
    let all: Vec<_> = match part.and_then(|part| part.layer.get(Key::Effects)) {
        Some(Value::Effects(effects)) => effects.iter().map(Some).collect(),
        _ => Vec::new(),
    };
    if all.len() == count {
        all
    } else {
        vec![None; count]
    }
}

impl<'a> Writer<'a, '_> {
    /// How round the corners of a box are.
    pub fn corners(&mut self, node: &Node, part: Said<'_, 'a>) -> Option<String> {
        if matches!(node.shape, Shape::Ellipse { .. }) {
            return Some("50%".to_owned());
        }
        if node.radius.iter().all(|radius| *radius <= 0.0) {
            return None;
        }
        let corners = match part.and_then(|part| part.layer.get(Key::Radius)) {
            Some(Value::Corners(corners)) => Some(&**corners),
            _ => None,
        };
        let binds = [
            corners.map(|corners| &corners.top_left),
            corners.map(|corners| &corners.top_right),
            corners.map(|corners| &corners.bottom_right),
            corners.map(|corners| &corners.bottom_left),
        ];
        let mut own = binds.into_iter().zip(node.radius);
        let own = [(); 4].map(|()| {
            let (bind, is) = own.next().unwrap_or_default();
            self.vars
                .length(part, Key::Radius, bind, Use::Radius, f64::from(is))
        });
        Some(sides(own))
    }

    /// Paints a box: its fills, borders, shadows and what it does to the
    /// things behind it. `is_photo` is one that shows a picture by itself.
    pub fn paint(
        &mut self,
        element: &mut Element,
        node: &Node,
        part: Said<'_, 'a>,
        is_photo: bool,
    ) {
        if let Some(radius) = self.corners(node, part) {
            element.style.put("border-radius", radius);
        }
        let fills = if is_photo {
            node.fills.split_last().map_or(&[][..], |(_, rest)| rest)
        } else {
            &node.fills[..]
        };
        let mut written = written_fill(part);
        if is_photo {
            // They are counted without the photo.
            written.paints = None;
        }
        let glass = self.see_through(&mut element.style, node);
        if let Some((background, modes)) = self.background(node, fills, written, glass) {
            element.style.put("background", background);
            if let Some(modes) = modes {
                element.style.put("background-blend-mode", modes);
            }
        }
        if let [only] = fills
            && only.blend != Blend::Normal
        {
            match css_name(only.blend).filter(|_| node.children.is_empty()) {
                Some(mode) => element.style.put("mix-blend-mode", mode),
                None => self.note(format!(
                    "How the fill of {} mixes with what is behind it is left out",
                    called(node)
                )),
            }
        }
        let mut shadows = Shadows::default();
        self.borders(element, node, part, is_photo, &mut shadows);
        self.shadows(&mut element.style, node, part, &mut shadows);
        shadows.inside.append(&mut shadows.outside);
        if !shadows.inside.is_empty() {
            element.style.put("box-shadow", shadows.inside.join(", "));
        }
    }

    /// What a layer does to the things behind it. Gives the colour of glass.
    fn see_through(&mut self, style: &mut Style, node: &Node) -> Option<String> {
        let mut tint = None;
        for effect in node.effects.iter() {
            let radius = match effect {
                Fx::BackdropBlur(radius) => *radius,
                Fx::Glass {
                    blur, tint: own, ..
                } => {
                    tint = (own.a > 0).then(|| own.to_string());
                    self.note(
                        "Glass bends what is behind it. A page can only blur that".to_owned(),
                    );
                    *blur
                }
                _ => continue,
            };
            if radius > 0.0 {
                let blur = format!("blur({})", px(f64::from(radius)));
                style.put("backdrop-filter", blur);
            }
        }
        tint
    }

    fn borders(
        &mut self,
        element: &mut Element,
        node: &Node,
        part: Said<'_, 'a>,
        is_photo: bool,
        shadows: &mut Shadows,
    ) {
        let written = strokes(part, node.borders.len());
        if self.asked.has(node) && self.only_border(&mut element.style, node, part, &written) {
            return;
        }
        let is_over = node.clip && touches_its_edge(node);
        for (border, stroke) in node.borders.iter().zip(written).rev() {
            let line = Line { border, stroke };
            let paint = Written {
                part,
                key: Key::Stroke,
                paints: line.paints(),
            };
            let color = self.plain(&border.fills, paint);
            let is_sharp = node.radius.iter().all(|radius| *radius <= 0.0)
                && !matches!(node.shape, Shape::Ellipse { .. });
            let widths = line.widths().iter().filter(|width| **width > 0.0).count();
            let is_ring =
                border.dash.is_empty() && (border.width.is_even() || (is_sharp && widths == 1));
            match color {
                Some(color) if is_photo && border.dash.is_empty() && border.width.is_even() => {
                    // A shadow inside would be under the photo.
                    let width = self.border_width(part, &line, 0);
                    let by = minus(&times(&width, 1.0 - outside(line.border)));
                    element
                        .style
                        .put("outline", format!("{width} solid {color}"));
                    if by != "0" {
                        element.style.put("outline-offset", by);
                    }
                }
                Some(color) if is_ring => {
                    let mut own = Shadows::default();
                    self.ring(part, &line, &color, &mut own);
                    if is_over && !own.inside.is_empty() {
                        let style = Style::default()
                            .with("content", "\"\"")
                            .with("position", "absolute")
                            .with("inset", "0")
                            .with("border-radius", "inherit")
                            .with("box-shadow", own.inside.join(", "))
                            .with("pointer-events", "none");
                        self.add_sheet(element, node, Place::After, style);
                    } else {
                        shadows.inside.append(&mut own.inside);
                    }
                    shadows.outside.append(&mut own.outside);
                }
                color => {
                    let style = self.frame(node, part, &line, color, paint);
                    let place = if is_over { Place::After } else { Place::Before };
                    self.add_sheet(element, node, place, style);
                }
            }
        }
    }

    /// Writes the only border of a box as one, when it is of one colour. Says
    /// whether it is.
    fn only_border(
        &mut self,
        style: &mut Style,
        node: &Node,
        part: Said<'_, 'a>,
        written: &[Option<&Stroke>],
    ) -> bool {
        let ([border], [stroke]) = (&node.borders[..], written) else {
            return false;
        };
        let line = Line {
            border,
            stroke: *stroke,
        };
        let paint = Written {
            part,
            key: Key::Stroke,
            paints: line.paints(),
        };
        let Some(color) = self.plain(&border.fills, paint) else {
            return false;
        };
        let kind = kind_of(border);
        let own = [0, 1, 2, 3].map(|side| self.border_width(part, &line, side));
        let sides_with_one = line.widths().map(|width| width > 0.0);
        if border.width.is_even() {
            // One that is outside takes no room, and neither does an outline.
            let is_outside = outside(border) >= 1.0;
            let property = if is_outside { "outline" } else { "border" };
            style.put(property, format!("{} {kind} {color}", own[0]));
        } else if sides_with_one.iter().filter(|own| **own).count() == 1 {
            let only = ["border-top", "border-right", "border-bottom", "border-left"];
            for ((property, width), is_there) in only.into_iter().zip(own).zip(sides_with_one) {
                if is_there {
                    style.put(property, format!("{width} {kind} {color}"));
                }
            }
        } else {
            style.put("border", format!("0 {kind} {color}"));
            style.put("border-width", sides(own));
        }
        true
    }

    /// Adds something that lies over a box. Each has to lie under those that
    /// were added before it.
    fn add_sheet(&mut self, element: &mut Element, node: &Node, place: Place, style: Style) {
        match &mut element.sheets[..] {
            [] => element.sheets.push(Sheet { place, style }),
            [above] => {
                above.place = Place::After;
                let place = Place::Before;
                element.sheets.insert(0, Sheet { place, style });
            }
            _ => self.note(format!(
                "{} has more borders than a page can show",
                called(node)
            )),
        }
    }

    /// How thick a side of a border is, in the order of a style sheet.
    fn border_width(&mut self, part: Said<'_, 'a>, line: &Line<'_>, side: usize) -> String {
        let (bind, is) = (line.binds()[side], line.widths()[side]);
        self.vars.length(part, Key::Stroke, bind, Use::Border, is)
    }

    /// How thick a border is that is the same all round.
    pub fn width_of(
        &mut self,
        part: Said<'_, 'a>,
        border: &Border,
        stroke: Option<&Stroke>,
    ) -> String {
        self.border_width(part, &Line { border, stroke }, 0)
    }

    /// A border as shadows: one all round, or one on a single side.
    fn ring(&mut self, part: Said<'_, 'a>, line: &Line<'_>, color: &str, shadows: &mut Shadows) {
        let out = outside(line.border);
        let side = line.widths().iter().position(|width| *width > 0.0);
        let Some(side) = side else { return };
        let width = self.border_width(part, line, side);
        let shape = |width: &str, is_inside: bool| {
            if line.border.width.is_even() {
                return format!("0 0 0 {width}");
            }
            // A shadow that falls down shows at the bottom of the outside, or
            // at the top of the inside.
            let forth = matches!(side, 0 | 3) == is_inside;
            let by = if forth {
                width.to_owned()
            } else {
                minus(width)
            };
            if matches!(side, 0 | 2) {
                format!("0 {by} 0")
            } else {
                format!("{by} 0 0")
            }
        };
        if out < 1.0 {
            let own = shape(&times(&width, 1.0 - out), true);
            shadows.inside.push(format!("inset {own} {color}"));
        }
        if out > 0.0 {
            let own = shape(&times(&width, out), false);
            shadows.outside.push(format!("{own} {color}"));
        }
    }

    /// A border as something that lies over the box: with dashes, a gradient,
    /// or sides that differ.
    fn frame(
        &mut self,
        node: &Node,
        part: Said<'_, 'a>,
        line: &Line<'_>,
        color: Option<String>,
        paint: Written<'_, 'a>,
    ) -> Style {
        let border = line.border;
        let out = outside(line.border);
        let own = [0, 1, 2, 3].map(|side| self.border_width(part, line, side));
        let mut style = Style::default()
            .with("content", "\"\"")
            .with("position", "absolute")
            .with("pointer-events", "none");
        let outside = line.widths().map(|width| px(-width * out));
        style.put("inset", sides(outside));
        if matches!(node.shape, Shape::Ellipse { .. }) {
            style.put("border-radius", "50%");
        } else if out <= 0.0 && node.radius.iter().any(|radius| *radius > 0.0) {
            style.put("border-radius", "inherit");
        } else if node.radius.iter().any(|radius| *radius > 0.0) {
            let more = border.width.most() * out;
            let corner = |radius: f32| {
                if radius > 0.0 {
                    px(f64::from(radius) + more)
                } else {
                    "0".to_owned()
                }
            };
            style.put("border-radius", sides(node.radius.map(corner)));
        }
        let Some(color) = color else {
            // The middle of a sheet with a gradient is cut out.
            style.put("padding", sides(own));
            if let Some((background, _)) = self.background(node, &border.fills, paint, None) {
                style.put("background", background);
            }
            style.put(
                "mask",
                "linear-gradient(#000 0 0) content-box exclude, linear-gradient(#000 0 0)",
            );
            if !border.dash.is_empty() {
                self.note("A border can't have both dashes and a gradient on a page".to_owned());
            }
            return style;
        };
        let kind = kind_of(border);
        if !border.dash.is_empty() {
            self.note("Browsers choose for themselves how long dashes are".to_owned());
        }
        if border.width.is_even() {
            style.put("border", format!("{} {kind} {color}", own[0]));
        } else {
            style.put("border", format!("0 {kind} {color}"));
            style.put("border-width", sides(own));
        }
        style
    }

    /// The shadows of a box, or of what is drawn of it when it has no clear
    /// edge.
    fn shadows(
        &mut self,
        style: &mut Style,
        node: &Node,
        part: Said<'_, 'a>,
        shadows: &mut Shadows,
    ) {
        let written = effects(part, node.effects.len());
        let look = self.look;
        let has_edge = self.artist.cover(node, &look) != Cover::Uneven;
        // A shadow is that of the box and its borders.
        let more = node.borders.iter();
        let more = more.map(|border| border.width.most() * outside(border));
        let more = more.fold(0.0, f64::max);
        for (effect, written) in node.effects.iter().zip(written).rev() {
            let Fx::Shadow { inner, .. } = effect else {
                continue;
            };
            if *inner {
                let own = self.shadow(part, effect, written, 0.0);
                shadows
                    .inside
                    .extend(own.map(|own| format!("inset {}", own.of_box())));
            } else if has_edge {
                let own = self.shadow(part, effect, written, more);
                shadows.outside.extend(own.map(|own| own.of_box()));
            }
        }
        if !has_edge {
            self.cast(style, node, part);
        }
    }

    /// One shadow. `more` is added to how much bigger than the box it is.
    fn shadow(
        &mut self,
        part: Said<'_, 'a>,
        effect: &Fx,
        written: Option<&Effect>,
        more: f64,
    ) -> Option<Shadow> {
        let Fx::Shadow {
            x,
            y,
            blur,
            spread,
            color,
            ..
        } = effect
        else {
            return None;
        };
        if color.a == 0 {
            return None;
        }
        let binds = match written.map(|written| &written.kind) {
            Some(EffectKind::Shadow {
                x,
                y,
                blur,
                spread,
                color,
                ..
            }) => Some((x, y, blur, spread, color)),
            _ => None,
        };
        let key = Key::Effects;
        let mut length = |bind, own, is: f32| self.vars.length(part, key, bind, own, f64::from(is));
        let lengths = [
            length(binds.map(|binds| binds.0), Use::Shift, *x),
            length(binds.map(|binds| binds.1), Use::Shift, *y),
            length(binds.map(|binds| binds.2), Use::Blur, *blur),
        ];
        #[expect(clippy::cast_possible_truncation, reason = "borders are thin")]
        let whole = *spread + more as f32;
        let spread = (whole != 0.0).then(|| {
            let bind = binds.map(|binds| binds.3).filter(|_| more == 0.0);
            length(bind, Use::Shift, whole)
        });
        let bind = binds.map(|binds| binds.4);
        let color = self.vars.color(part, key, bind, *color, 1.0);
        Some(Shadow {
            lengths,
            spread,
            color,
        })
    }

    /// The shadows that fall from a layer, in the order they are drawn in.
    pub fn outer_shadows(&mut self, node: &Node, part: Said<'_, 'a>) -> Vec<Shadow> {
        let written = effects(part, node.effects.len());
        let all = node.effects.iter().zip(written);
        let all = all.filter(|(effect, _)| matches!(effect, Fx::Shadow { inner: false, .. }));
        all.filter_map(|(effect, written)| self.shadow(part, effect, written, 0.0))
            .collect()
    }

    /// Has shadows fall from whatever is drawn of a layer.
    pub fn cast(&mut self, style: &mut Style, node: &Node, part: Said<'_, 'a>) {
        // Each of these falls behind what was drawn before it.
        let all = self.outer_shadows(node, part);
        let all: Vec<String> = all.iter().rev().map(Shadow::of_drawing).collect();
        if !all.is_empty() {
            style.put("filter", all.join(" "));
        }
    }

    /// How solid a layer is, and how it mixes with what is behind it.
    pub fn mix(&mut self, style: &mut Style, node: &Node, part: Said<'_, 'a>) {
        if node.opacity < 1.0 {
            let bind = number_in(part.map(|part| part.layer.props()), Key::Opacity);
            let own = self.vars.number(part, Key::Opacity, bind);
            style.put(
                "opacity",
                own.unwrap_or_else(|| number(f64::from(node.opacity.max(0.0)))),
            );
        }
        match node.blend {
            Blend::Normal => {}
            Blend::LinearDodge => style.put("mix-blend-mode", "plus-lighter"),
            blend => match css_name(blend) {
                Some(mode) => style.put("mix-blend-mode", mode),
                None => self.note(format!(
                    "Pages can't mix the way {} does, so it lies plainly over what is behind it",
                    called(node)
                )),
            },
        }
    }

    /// What else is done to a layer once all of it is drawn.
    pub fn soften(&mut self, style: &mut Style, node: &Node) {
        let blurs = node.effects.iter().filter_map(|effect| match effect {
            Fx::Blur(radius) => Some(f64::from(*radius).powi(2)),
            _ => None,
        });
        // Two blurs after each other are one bigger one.
        let radius = blurs.sum::<f64>().sqrt();
        if radius > 0.0 {
            let blur = format!("blur({})", px(radius));
            let before = style.take("filter");
            style.put(
                "filter",
                before.map_or_else(|| blur.clone(), |before| format!("{before} {blur}")),
            );
        }
        let has_shader = |effect: &Fx| matches!(effect, Fx::Shader { .. });
        if node.effects.iter().any(has_shader) {
            self.note(format!("The shader over {} is left out", called(node)));
        }
    }
}

/// A box without the borders that lie on it, in the space of what is in it.
fn inner(node: &Node) -> Rect {
    let mut most = Sides::default();
    for border in node.borders.iter() {
        let (width, share) = (&border.width, 1.0 - outside(border));
        most.top = most.top.max(width.top * share);
        most.right = most.right.max(width.right * share);
        most.bottom = most.bottom.max(width.bottom * share);
        most.left = most.left.max(width.left * share);
    }
    Rect::new(
        most.left - node.origin.0,
        most.top - node.origin.1,
        node.rect.w - most.left - most.right,
        node.rect.h - most.top - most.bottom,
    )
}

/// Where the borders of a box lie, as four strips.
pub(crate) fn edges(node: &Node) -> [Rect; 4] {
    let inner = inner(node);
    let (x, y) = (-node.origin.0, -node.origin.1);
    let (w, h) = (node.rect.w, node.rect.h);
    [
        Rect::new(x, y, w, inner.y - y),
        Rect::new(inner.right(), y, x + w - inner.right(), h),
        Rect::new(x, inner.bottom(), w, y + h - inner.bottom()),
        Rect::new(x, y, inner.x - x, h),
    ]
}

/// Whether something in a box reaches its borders.
fn touches_its_edge(node: &Node) -> bool {
    let inner = inner(node);
    let corner = node.radius.iter().copied().fold(0.0, f32::max);
    // How far the inner edge of a round corner is from a sharp one.
    let cut = f64::from(corner) * (1.0 - std::f64::consts::FRAC_1_SQRT_2);
    node.children.iter().any(|child| {
        let bounds = child.bounds();
        let is_in = |inner: &Rect| {
            bounds.x >= inner.x - SLACK
                && bounds.y >= inner.y - SLACK
                && bounds.right() <= inner.right() + SLACK
                && bounds.bottom() <= inner.bottom() + SLACK
        };
        let is_painted = !child.fills.is_empty() && !matches!(child.shape, Shape::Text(_));
        !(is_in(&inner) && (!is_painted || corner <= 0.0 || is_in(&inner.grown(-cut))))
    })
}

/// The part of a box that is inside a mask, for one that is a box itself.
pub(crate) fn cut(mask: &Rect, radius: [f32; 4], node: &Rect) -> String {
    let own = [
        mask.y - node.y,
        node.right() - mask.right(),
        node.bottom() - mask.bottom(),
        mask.x - node.x,
    ];
    let own = sides(own.map(px));
    if radius.iter().any(|radius| *radius > 0.0) {
        let round = sides(radius.map(|radius| px(f64::from(radius))));
        format!("inset({own} round {round})")
    } else {
        format!("inset({own})")
    }
}

/// The part of a box that is inside an ellipse.
pub(crate) fn cut_round(mask: &Rect, node: &Rect) -> String {
    let (x, y) = mask.center();
    let place = |own: f64, all: f64| {
        if all > 0.0 {
            percent(own / all)
        } else {
            px(own)
        }
    };
    let (across, down) = (place(mask.w / 2.0, node.w), place(mask.h / 2.0, node.h));
    let (x, y) = (place(x - node.x, node.w), place(y - node.y, node.h));
    format!("ellipse({across} {down} at {x} {y})")
}

#[cfg(test)]
#[path = "paint_tests.rs"]
mod tests;
