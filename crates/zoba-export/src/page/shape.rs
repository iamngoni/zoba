//
//  Zoba
//  shape.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What each layer becomes, and everything that isn't a box or words:
//! drawings, icons, photos, lines and web pages.

use zoba_doc::{Border, Fill, FillKind, Fx, Node, Rect, Shape};
use zoba_draw::{Letters, Page, Shot, icon, icon_paths};
use zoba_file::{Blend, Cap, Color, Fit, Key, Paints, StrokeAlign, Value};
use zoba_layout::screen;

use super::{
    Parts, Writer, called,
    element::{Element, Inside},
    ink::{Written, squares},
    is_free,
    names::own_name,
    paint::{self, strokes},
    size::{Extent, Side, is_photo, is_whole},
    style::{Style, number, px},
    text::{address, is_plain},
    vars::Said,
};

/// Sides shorter than this have no inside.
const THIN: f64 = 0.01;

/// What a layer becomes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Form {
    /// Anything with a fill, borders and layers in it.
    Box,
    Words,
    /// A picture and nothing else.
    Photo,
    Icon,
    /// A straight line, which is a box as thick as its border.
    Line,
    /// Any other shape.
    Drawing,
    /// A live web page.
    Web,
    /// Nothing anybody sees. It may still take room.
    Gap,
}

impl Form {
    /// What a class is called when the layer has no name.
    pub const fn word(self, node: &Node) -> &'static str {
        use zoba_file::LayoutMode::{Column, Free, Grid, Row};
        match self {
            Self::Box if node.children.is_empty() => "box",
            Self::Box => match node.layout.mode {
                Free => "group",
                Row => "row",
                Column => "stack",
                Grid => "grid",
            },
            Self::Words => "text",
            Self::Photo => "image",
            Self::Icon => "icon",
            Self::Line => "line",
            Self::Drawing => "shape",
            Self::Web => "page",
            Self::Gap => "gap",
        }
    }
}

/// Whether a layer is a line across or down with one plain border.
fn is_straight(node: &Node) -> bool {
    let [border] = &node.borders[..] else {
        return false;
    };
    let is_flat = node.rect.w.min(node.rect.h) < THIN && node.rect.w.max(node.rect.h) >= THIN;
    let is_plain = matches!(
        &border.fills[..],
        [Fill {
            kind: FillKind::Solid(_),
            blend: Blend::Normal,
            ..
        }]
    );
    is_flat
        && is_plain
        && matches!(node.shape, Shape::Path { .. })
        && border.cap == Cap::Butt
        && border.dash.is_empty()
        && node.effects.is_empty()
}

/// Whether there is nothing but shapes in a layer.
fn has_only_shapes(node: &Node) -> bool {
    node.children.iter().all(|child| {
        let is_shape = match child.shape {
            Shape::Rect | Shape::Ellipse { .. } | Shape::Polygon { .. } | Shape::Path { .. } => {
                true
            }
            Shape::Group { .. } | Shape::Frame => is_free(child),
            _ => false,
        };
        // Photos are better as files of their own.
        let has_photo = child
            .fills
            .iter()
            .any(|fill| matches!(fill.kind, FillKind::Image { .. } | FillKind::Missing(_)));
        is_shape && !has_photo && has_only_shapes(child)
    })
}

/// How many shapes in a layer no box can show.
fn curves(node: &Node) -> usize {
    let own = match node.shape {
        Shape::Path { .. } => !is_straight(node),
        Shape::Polygon { .. } | Shape::Group { combine: Some(_) } => true,
        Shape::Ellipse { .. } => !is_whole(node),
        _ => false,
    };
    usize::from(own) + node.children.iter().map(curves).sum::<usize>()
}

/// Whether a picture is all there is to see of a layer, so that it can be an
/// element of its own.
fn is_only_photo(node: &Node) -> bool {
    let has_plain_border = match &node.borders[..] {
        [] => true,
        [border] => {
            border.width.is_even()
                && border.dash.is_empty()
                && matches!(
                    &border.fills[..],
                    [Fill {
                        kind: FillKind::Solid(_),
                        blend: Blend::Normal,
                        ..
                    }]
                )
        }
        _ => false,
    };
    let is_plain = |effect: &Fx| matches!(effect, Fx::Shadow { inner: false, .. } | Fx::Blur(_));
    is_photo(node) && has_plain_border && node.effects.iter().all(is_plain)
}

/// What is between the outermost tags of an SVG.
fn inside_of(svg: &str) -> String {
    let start = svg.find('>').map_or(0, |at| at + 1);
    let end = svg.rfind("</svg>").unwrap_or(svg.len());
    let lines = svg.get(start..end).unwrap_or_default().lines();
    let lines = lines.filter(|line| !line.is_empty());
    let lines: Vec<&str> = lines
        .map(|line| line.strip_prefix("  ").unwrap_or(line))
        .collect();
    lines.join("\n")
}

/// Colours that stand for variables while a layer is drawn.
#[derive(Default)]
struct StandIns(Vec<(Color, String)>);

impl StandIns {
    /// A colour that is in no design.
    fn add(&mut self, variable: String) -> Color {
        if let Some((color, _)) = self.0.iter().find(|(_, own)| *own == variable) {
            return *color;
        }
        #[expect(clippy::cast_possible_truncation, reason = "only what fits is kept")]
        let number = self.0.len() as u16;
        let [high, low] = number.to_be_bytes();
        let color = Color::rgb(0xF1, 0x5E ^ high, low);
        self.0.push((color, variable));
        color
    }

    fn undo(&self, mut drawing: String) -> String {
        for (color, variable) in &self.0 {
            drawing = drawing.replace(&color.to_string(), variable);
        }
        drawing
    }
}

impl<'a> Writer<'a, '_> {
    /// Decides what a layer becomes.
    pub fn form(&mut self, node: &Node, parent: Option<&Node>) -> Form {
        if node.mask && parent.is_some() {
            return Form::Gap;
        }
        match &node.shape {
            Shape::Text(words) if is_plain(node, words) => Form::Words,
            Shape::Icon(own) => {
                let is_plain = matches!(
                    &node.fills[..],
                    [Fill {
                        kind: FillKind::Solid(_),
                        blend: Blend::Normal,
                        ..
                    }]
                );
                let has_plain_effects = node
                    .effects
                    .iter()
                    .all(|effect| matches!(effect, Fx::Shadow { inner: false, .. } | Fx::Blur(_)));
                if icon(own.pack, &own.name).is_none() {
                    self.note(format!("There is no icon called `{}`", own.name));
                    Form::Gap
                } else if is_plain && node.borders.is_empty() && has_plain_effects {
                    Form::Icon
                } else {
                    Form::Drawing
                }
            }
            Shape::Note { .. } => Form::Gap,
            Shape::Missing(why) => {
                self.note(format!("{} is left out: {why}", called(node)));
                Form::Gap
            }
            Shape::Web { .. } => Form::Web,
            Shape::Path { .. } if is_straight(node) => Form::Line,
            Shape::Text(_)
            | Shape::Script { .. }
            | Shape::Polygon { .. }
            | Shape::Path { .. }
            | Shape::Group { combine: Some(_) } => Form::Drawing,
            Shape::Ellipse { .. } if !is_whole(node) => Form::Drawing,
            Shape::Group { .. } | Shape::Frame if self.is_drawing(node, parent) => Form::Drawing,
            _ if is_only_photo(node) => Form::Photo,
            _ => Form::Box,
        }
    }

    /// Whether a layer with others in it is better as one drawing.
    fn is_drawing(&mut self, node: &Node, parent: Option<&Node>) -> bool {
        is_free(node)
            && has_only_shapes(node)
            && curves(node) > 0
            && [Side::Wide, Side::Tall]
                .iter()
                .all(|side| self.extent(parent, node, *side) == Extent::Said)
    }

    /// A picture by itself.
    pub fn framed(
        &mut self,
        element: &mut Element,
        node: &Node,
        part: Said<'_, 'a>,
        parent: Option<&Node>,
    ) {
        let Some(FillKind::Image { asset, fit, crop }) = node.fills.last().map(|fill| &fill.kind)
        else {
            return;
        };
        let Some(url) = self.photo(asset, *crop) else {
            element.tag = "div";
            self.paint(element, node, part, true);
            element.style.put("background", squares(1.0));
            return;
        };
        element.put("src", url);
        element.put("alt", own_name(&node.name).unwrap_or_default());
        match fit {
            Fit::Cover => element.style.put("object-fit", "cover"),
            Fit::Contain => element.style.put("object-fit", "contain"),
            Fit::Stretch | Fit::Tile => {}
        }
        // Some style sheets keep pictures from being wider than what they are
        // in, which for one alone is the window.
        if parent.is_none_or(|parent| Side::Wide.room(parent) < node.rect.w - THIN) {
            element.style.put("max-width", "none");
        }
        self.paint(element, node, part, true);
    }

    /// A straight line.
    pub fn line_as_box(&mut self, element: &mut Element, node: &Node, part: Said<'_, 'a>) {
        let Some((width, color)) = self.border_of(node, part, 0) else {
            return;
        };
        let side = if node.rect.w < THIN {
            Side::Wide
        } else {
            Side::Tall
        };
        let style = &mut element.style;
        style.put("background", color);
        style.put(side.of("width", "height"), width.as_str());
        // It takes no room, and lies in the middle of where it is.
        let half = paint::minus(&paint::times(&width, 0.5));
        let is_in_middle = style.get("translate").is_some();
        if !is_in_middle && !style.has("margin") {
            let margin = match side {
                Side::Wide => format!("0 {half}"),
                Side::Tall => format!("{half} 0"),
            };
            style.put("margin", margin);
        }
    }

    /// An icon, which takes the colour of the words around it.
    pub fn icon(&mut self, element: &mut Element, node: &Node, part: Said<'_, 'a>) {
        let Shape::Icon(own) = &node.shape else {
            return;
        };
        let fonts = self.artist.fonts();
        let Some(paths) = icon_paths(own.pack, &own.name, own.weight, fonts) else {
            self.note(format!("The icon `{}` couldn't be loaded", own.name));
            return;
        };
        for (name, value) in paths.attributes("currentColor") {
            element.put(name, value);
        }
        let drawing = paths.elements().join("\n");
        element.inside.push(Inside::Drawing(drawing));
        element.put("aria-hidden", "true");
        element.put("data-icon", format!("{}:{}", own.pack.word(), own.name));
        // What draws lines says how thick they are, and Zoba reads this again.
        if (own.weight - 400.0).abs() > 0.5 && paths.line.is_none() {
            element.put("data-weight", own.weight.to_string());
        }
        let written = written_fill(part);
        if let Some(color) = self.plain(&node.fills, written) {
            element.style.put("color", color);
        }
        self.cast(&mut element.style, node, part);
    }

    /// A shape as a drawing.
    pub fn drawing(&mut self, element: &mut Element, node: &Node, part: Said<'_, 'a>) {
        let mut alone = node.clone();
        // A drawing without any height isn't shown.
        let (w, h) = (node.rect.w.max(1.0), node.rect.h.max(1.0));
        alone.rect = Rect::new(0.0, 0.0, node.rect.w, node.rect.h);
        (alone.rotate, alone.flip) = (0.0, None);
        (alone.opacity, alone.blend, alone.mask) = (1.0, Blend::Normal, false);
        nameless(&mut alone);
        self.see_fonts(&alone);
        let letters = if matches!(node.shape, Shape::Text(_)) {
            Letters::Outlines
        } else {
            Letters::Words
        };
        let area = Rect::new(0.0, 0.0, w, h);
        let Some(mut drawing) = self.svg_of(&alone, area, letters) else {
            self.note(format!("{} couldn't be drawn", called(node)));
            return;
        };
        // Pictures in it would keep the stand-ins.
        if !drawing.contains("data:image") {
            let mut followed = alone.clone();
            let mut stand_ins = StandIns::default();
            self.follow(&mut followed, part, &mut stand_ins);
            let is_free = |(color, _): &(Color, String)| !drawing.contains(&color.to_string());
            if !stand_ins.0.is_empty()
                && stand_ins.0.iter().all(is_free)
                && let Some(own) = self.svg_of(&followed, area, letters)
            {
                drawing = stand_ins.undo(own);
            }
        }
        element.put("viewBox", format!("0 0 {} {}", number(w), number(h)));
        element.put("fill", "none");
        match own_name(&node.name) {
            Some(name) if matches!(node.shape, Shape::Script { .. }) => {
                element.put("role", "img");
                element.put("aria-label", name);
            }
            _ => {
                if let Shape::Text(words) = &node.shape {
                    element.put("role", "img");
                    element.put("aria-label", words.text());
                } else {
                    element.put("aria-hidden", "true");
                }
            }
        }
        element.inside.push(Inside::Drawing(drawing));
        let style = &mut element.style;
        for (side, is, least) in [("width", node.rect.w, w), ("height", node.rect.h, h)] {
            if is < least {
                style.put(side, px(least));
            }
        }
        let reach = self.artist.reach(&alone);
        let sticks_out = reach.x < -THIN
            || reach.y < -THIN
            || reach.right() > w + THIN
            || reach.bottom() > h + THIN;
        if sticks_out {
            style.put("overflow", "visible");
        }
    }

    /// What is in the SVG of a layer.
    fn svg_of(&mut self, node: &Node, area: Rect, letters: Letters) -> Option<String> {
        let page = Page {
            nodes: &[node],
            area,
            background: None,
        };
        let look = self.look;
        let svg = self.artist.svg(&page, letters, &look).ok()?;
        Some(inside_of(&svg))
    }

    /// Puts stand-ins where a layer follows variables.
    fn follow(&mut self, node: &mut Node, part: Said<'_, 'a>, stand_ins: &mut StandIns) {
        let fills = self.follow_fills(&node.fills, written_fill(part), stand_ins);
        node.fills = fills.into();
        let strokes = strokes(part, node.borders.len());
        let borders = node.borders.iter().zip(strokes).map(|(border, stroke)| {
            let written = Written {
                part,
                key: Key::Stroke,
                paints: stroke.map(|stroke| &stroke.paint),
            };
            Border {
                fills: self.follow_fills(&border.fills, written, stand_ins),
                ..border.clone()
            }
        });
        node.borders = borders.collect();
        let mut parts = Parts::of(part);
        for child in &mut node.children {
            let own = parts.next(child);
            self.follow(child, own, stand_ins);
        }
    }

    fn follow_fills(
        &mut self,
        fills: &[Fill],
        written: Written<'_, 'a>,
        stand_ins: &mut StandIns,
    ) -> Vec<Fill> {
        let mut out = fills.to_vec();
        let names = self.followed(fills, written);
        for (fill, names) in out.iter_mut().zip(names) {
            let mut names = names.into_iter();
            let mut swap = |color: &mut Color| {
                if let Some(Some(name)) = names.next() {
                    *color = stand_ins.add(name);
                }
            };
            match &mut fill.kind {
                FillKind::Solid(color) => swap(color),
                FillKind::Linear { stops, .. }
                | FillKind::Radial { stops, .. }
                | FillKind::Angular { stops, .. } => {
                    for stop in stops.iter_mut() {
                        swap(&mut stop.color);
                    }
                }
                _ => {}
            }
        }
        out
    }

    /// Remembers the fonts of the words in a drawing.
    fn see_fonts(&mut self, node: &Node) {
        if let Shape::Text(words) = &node.shape {
            words.runs.iter().for_each(|run| self.faces.see(&run.style));
        }
        node.children.iter().for_each(|child| self.see_fonts(child));
    }

    /// A live web page, which is shown as big as on its device and then
    /// scaled to its box.
    pub fn web(&mut self, element: &mut Element, node: &Node, part: Said<'_, 'a>) {
        let Shape::Web {
            url,
            device,
            zoom,
            scroll,
        } = &node.shape
        else {
            return;
        };
        self.paint(element, node, part, false);
        element.style.put("overflow", "hidden");
        let scale = node.rect.w / screen(*device).0 * f64::from(*zoom);
        let Some(address) = address(url).filter(|_| scale > 0.0) else {
            self.note(format!("{} shows no page", called(node)));
            return;
        };
        let mut page = Element::new("iframe", format!("{}-frame", element.name));
        page.put("src", address);
        page.put("title", own_name(&node.name).unwrap_or(url));
        page.put("loading", "lazy");
        let (w, h) = (node.rect.w / scale, node.rect.h / scale);
        let mut style = Style::default()
            .with("display", "block")
            .with("border", "0")
            .with("width", px(w))
            .with("height", px(h));
        if (scale - 1.0).abs() > 0.001 {
            style.put("scale", number(scale));
            style.put("transform-origin", "0 0");
        }
        page.style = style;
        element.inside.push(Inside::Element(page));
        if scroll.iter().any(|by| *by > 0.0) {
            self.note(format!("{} starts at its top on a page", called(node)));
        }
    }

    /// What holds everything that a mask cuts, in a layer that places nothing
    /// itself.
    pub fn holder(&mut self, parent: &Node, mask: &Node, name: &str) -> Element {
        let mut element = Element::new("div", format!("{name}-cut"));
        element.style.put("position", "absolute");
        element.style.put("inset", "0");
        let over = Rect::new(
            -parent.origin.0,
            -parent.origin.1,
            parent.rect.w,
            parent.rect.h,
        );
        self.cut_box(&mut element.style, mask, &over);
        element
    }

    /// Cuts off what a mask doesn't let through of a layer beside it.
    pub fn cut(&mut self, style: &mut Style, mask: &Node, node: &Node) {
        if node.rotate != 0.0 || style.has("clip-path") || style.has("mask") {
            self.note(format!("{} isn't cut by its mask", called(node)));
            return;
        }
        self.cut_box(style, mask, &node.rect);
    }

    /// Cuts a box off where a mask ends.
    fn cut_box(&mut self, style: &mut Style, mask: &Node, over: &Rect) {
        let look = self.look;
        if !self.artist.cuts(mask, &look) {
            let shot = Shot {
                area: *over,
                scale: 2.0,
                background: None,
            };
            if let Some(url) = self.shade(mask, &shot) {
                style.put("mask", format!("url(\"{url}\") 0 0 / 100% 100% no-repeat"));
            }
            return;
        }
        let is_box = mask.rotate == 0.0 && mask.flip.is_none();
        let clip = match mask.shape {
            Shape::Frame | Shape::Rect if is_box => paint::cut(&mask.rect, mask.radius, over),
            Shape::Ellipse { .. } if is_box && is_whole(mask) => paint::cut_round(&mask.rect, over),
            _ => {
                let mut moved = mask.clone();
                moved.rect = mask.rect.moved(-over.x, -over.y);
                let Some((data, is_even_odd)) = self.artist.edge_data(&moved) else {
                    return;
                };
                let rule = if is_even_odd { "evenodd, " } else { "" };
                format!("path({rule}\"{data}\")")
            }
        };
        style.put("clip-path", clip);
    }

    /// The width and colour of a border that has only one of each.
    pub fn border_of(
        &mut self,
        node: &Node,
        part: Said<'_, 'a>,
        at: usize,
    ) -> Option<(String, String)> {
        let border = node.borders.get(at)?;
        let stroke = strokes(part, node.borders.len())[at];
        let written = Written {
            part,
            key: Key::Stroke,
            paints: stroke.map(|stroke| &stroke.paint),
        };
        let color = self.plain(&border.fills, written)?;
        Some((self.width_of(part, border, stroke), color))
    }
}

/// Where the fill of a layer is written.
pub(crate) fn written_fill<'p, 'a>(part: Said<'p, 'a>) -> Written<'p, 'a> {
    let paints: Option<&'p Paints> = match part.and_then(|part| part.layer.get(Key::Fill)) {
        Some(Value::Paints(paints)) => Some(paints),
        _ => None,
    };
    Written {
        part,
        key: Key::Fill,
        paints,
    }
}

/// Takes the names off, which would become IDs. Those have to be the only
/// ones on a page.
fn nameless(node: &mut Node) {
    node.name = "path".into();
    node.children.iter_mut().for_each(nameless);
}

/// How much of a border is outside the edge, from 0 to 1.
pub(crate) const fn outside(border: &Border) -> f64 {
    match border.align {
        StrokeAlign::Inside => 0.0,
        StrokeAlign::Center => 0.5,
        StrokeAlign::Outside => 1.0,
    }
}

#[cfg(test)]
#[path = "shape_tests.rs"]
mod tests;
