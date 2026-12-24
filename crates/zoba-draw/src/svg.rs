//
//  Zoba
//  svg.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Writes SVGs. Shapes stay shapes, layers keep their names, and a group in
//! the design is a group in the file.
//!
//! It goes through a design the way drawing does, and leaves the few things an
//! SVG has no words for as pictures: meshes, shaders, and glass with what is
//! behind it.

mod ink;
mod line;
mod tag;
mod words;

use skia_safe::{Matrix, PathBuilder, PathFillType, Point, RRect, Rect as SkRect};
use zoba_doc::{Border, Fx, Icon, Node, Shape};
use zoba_file::{Blend, Cap, Flip, Join, Kind, StrokeAlign};
use zoba_layout::{NOTE_PADDING, note_words};

pub use self::ink::css_name;
pub(crate) use self::line::{Fine, data};
use self::{
    ink::{Ink, boxed, clip, mixed},
    tag::{Defs, Tag, matrix, number, url},
};
use crate::{
    behind::{Back, Backs},
    border,
    export::{CantExport, Shot, on_white},
    icons::{FAINT, Sketch, unknown},
    lean::is_ground,
    look::Look,
    num::px,
    pdf::Page,
    png::{Hides, hides},
    scene::{Artist, Cover, stand},
    shadow::{self, sigma},
    shape::Outline,
    stand_in,
};

/// What becomes of text in an SVG.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Letters {
    /// The outlines of its letters, which look the same everywhere.
    #[default]
    Outlines,
    /// Words, which can be changed and searched. They need their fonts
    /// wherever the file is opened.
    Words,
}

/// Writes one SVG.
struct Pen<'a, 'l> {
    artist: &'a mut Artist,
    look: Look<'l>,
    letters: Letters,
    defs: Defs,
    backs: Backs,
    /// From where it is writing to the page.
    way: Matrix,
}

impl Artist {
    /// Writes layers as an SVG.
    ///
    /// # Errors
    ///
    /// When the page has no size.
    pub fn svg(
        &mut self,
        page: &Page<'_>,
        letters: Letters,
        look: &Look<'_>,
    ) -> Result<String, CantExport> {
        let area = page.area;
        if !(area.w > 0.0 && area.h > 0.0) {
            return Err(CantExport::Empty);
        }
        let look = Look {
            snap: false,
            ..*look
        };
        let shot = Shot {
            area,
            scale: 1.0,
            background: page.background,
        };
        let backs = self.look_behind(page.nodes, &shot, &look)?;
        let own = page.nodes.first().map(|node| node.path.to_string());
        let mut pen = Pen {
            artist: self,
            look,
            letters,
            defs: Defs::new(&own.unwrap_or_default()),
            backs,
            way: Matrix::translate((px(area.x), px(area.y))),
        };
        let (w, h) = (px(area.w), px(area.h));
        let mut inside = Vec::new();
        if let Some(color) = page.background {
            let paper = boxed(Tag::new("rect"), SkRect::from_wh(w, h));
            inside.push(Ink::from(color).fill(small(paper)));
        }
        for node in page.nodes {
            inside.extend(pen.layer(node, (-area.x, -area.y)));
        }
        let defs = pen.defs.tags;
        if !defs.is_empty() {
            inside.insert(0, Tag::new("defs").holding(defs));
        }
        let whole = Tag::new("svg")
            .with("xmlns", "http://www.w3.org/2000/svg")
            .at("width", w)
            .at("height", h)
            .with("viewBox", format!("0 0 {} {}", number(w), number(h)))
            .with("fill", "none")
            .holding(inside);
        let mut out = String::new();
        whole.write(&mut out, 0);
        Ok(out)
    }

    /// The outline of a layer in the space of its parent, as path data, and
    /// whether what it goes round twice is outside.
    pub fn edge_data(&mut self, node: &Node) -> Option<(String, bool)> {
        let edge = self.outline(node)?.path().with_transform(&stand(node));
        let is_even_odd = edge.fill_type() == PathFillType::EvenOdd;
        Some((data(&edge, Fine::Enough), is_even_odd))
    }
}

impl Pen<'_, '_> {
    /// A layer and everything in it. `shift` is where its parent's 0, 0 is.
    fn layer(&mut self, node: &Node, shift: (f64, f64)) -> Option<Tag> {
        if node.opacity <= 0.0 {
            return None;
        }
        let before = self.way;
        let to_parent = Matrix::translate((px(shift.0), px(shift.1)));
        self.way = before * to_parent * stand(node);
        let tag = self.placed(node, shift);
        self.way = before;
        tag
    }

    fn placed(&mut self, node: &Node, shift: (f64, f64)) -> Option<Tag> {
        let back = self.backs.get(node).cloned();
        let mut inside = Vec::new();
        let mut is_picture = false;
        if let Some(back) = &back {
            inside.extend(self.behind(node, back));
            is_picture = back.is_whole;
        }
        let has_shader = node
            .effects
            .iter()
            .any(|effect| matches!(effect, Fx::Shader { .. }));
        if !is_picture && has_shader {
            let reach = self.artist.extent(node, true);
            let look = self.look;
            inside.extend(self.picture(reach, &mut |artist, canvas| {
                artist.layer(canvas, node, &look);
            }));
            // Everything but how it mixes is in the picture.
            return self.grouped(node, shift, inside, true);
        }
        if !is_picture {
            inside.extend(self.body(node));
        }
        self.grouped(node, shift, inside, is_picture)
    }

    /// What was drawn of a layer, with what is done to all of it.
    fn grouped(
        &mut self,
        node: &Node,
        shift: (f64, f64),
        mut inside: Vec<Tag>,
        is_picture: bool,
    ) -> Option<Tag> {
        let own = inside.len();
        let mut group = Tag::new("g");
        if own == 0 {
            return None;
        }
        if let Some(name) = own_name(node) {
            group.put("id", self.defs.name(name));
        }
        let place = place(node, shift);
        if !place.is_empty() {
            group.put("transform", place);
        }
        if !is_picture {
            group = group.unless(1.0, "opacity", node.opacity.min(1.0));
            if let Some(filter) = self.blurred(node) {
                group.put("filter", filter);
            }
        }
        group = mixed(group, node.blend);
        if own == 1
            && let Some(tag) = merged(&group, &inside[0])
        {
            return Some(tag);
        }
        joined(&mut inside);
        Some(group.holding(inside))
    }

    /// The blur of a whole layer.
    fn blurred(&mut self, node: &Node) -> Option<String> {
        let blurs = node.effects.iter().filter_map(|effect| match effect {
            Fx::Blur(radius) if *radius > 0.0 => Some(radius * radius),
            _ => None,
        });
        // Two blurs after each other are one bigger one.
        let radius = blurs.sum::<f32>().sqrt();
        (radius > 0.0).then(|| {
            let reach = self.artist.extent(node, true);
            self.soften(reach, radius)
        })
    }

    /// A filter that blurs something that reaches this far.
    fn soften(&mut self, reach: SkRect, by: f32) -> String {
        let blur = Tag::new("feGaussianBlur").at("stdDeviation", by);
        self.filter(reach, by, vec![blur])
    }

    fn filter(&mut self, reach: SkRect, blur: f32, steps: Vec<Tag>) -> String {
        let more = blur * 3.0 + 1.0;
        let tag = boxed(Tag::new("filter"), reach.with_outset((more, more)))
            .with("filterUnits", "userSpaceOnUse")
            .with("color-interpolation-filters", "sRGB")
            .holding(steps);
        url(&self.defs.add("filter", tag))
    }

    /// What is behind a layer that changes it, as a picture.
    fn behind(&mut self, node: &Node, back: &Back) -> Option<Tag> {
        let way = self.way.invert()?;
        let image = match hides(&back.image) {
            _ if back.is_whole => back.image.clone(),
            Hides::Nothing => return None,
            // What it was made of is still there, and would show through.
            Hides::Some => on_white(&back.image),
            Hides::Everything => back.image.clone(),
        };
        let mut image = ink::image_tag(&image, back.at)?;
        if way.is_translate() {
            let at = back.at.with_offset((way.translate_x(), way.translate_y()));
            image = boxed(image, at);
        } else {
            image.put("transform", matrix(&way));
        }
        if back.is_whole {
            return Some(image);
        }
        let outline = self.artist.outline(node)?;
        let edge = self.edge(&outline);
        Some(Tag::new("g").with("clip-path", edge).holding(vec![image]))
    }

    /// What cuts along an outline.
    fn edge(&mut self, outline: &Outline) -> String {
        url(&self.defs.add("clip", clip(shape(outline))))
    }

    /// A layer without what is done to all of it.
    fn body(&mut self, node: &Node) -> Vec<Tag> {
        let is_soft = matches!(&node.shape, Shape::Text(_) | Shape::Icon(_));
        let outline = if is_soft {
            None
        } else {
            self.artist.outline(node)
        };
        let cover = self.artist.cover(node, &self.look);
        let mut tags = Vec::new();
        let mut soft = Vec::new();
        for effect in node.effects.iter() {
            let Fx::Shadow { inner: false, .. } = effect else {
                continue;
            };
            match &outline {
                Some(outline) if cover != Cover::Uneven => {
                    let outline = border::around(outline, &node.borders);
                    tags.extend(self.cast(&outline, effect, cover == Cover::Clear));
                }
                _ => soft.push(effect),
            }
        }
        let mut paint = self.paint(node, outline.as_ref());
        if paint.is_empty() || soft.is_empty() {
            tags.extend(paint);
            return tags;
        }
        // The shadow of something without a clear edge comes from whatever
        // was drawn.
        let id = self.defs.new_id("body");
        let reach = self.artist.extent(node, true);
        for effect in soft {
            tags.extend(self.silhouette(&id, effect, reach));
        }
        if paint.len() == 1 && !paint[0].has("id") {
            paint[0].put_first("id", id);
            tags.extend(paint);
        } else {
            tags.push(Tag::new("g").with("id", id).holding(paint));
        }
        tags
    }

    /// The shadow an outline casts. With `is_cut`, none of it is left under
    /// the outline itself.
    fn cast(&mut self, outline: &Outline, effect: &Fx, is_cut: bool) -> Option<Tag> {
        let Fx::Shadow {
            x,
            y,
            blur,
            spread,
            color,
            blend,
            ..
        } = effect
        else {
            return None;
        };
        if color.a == 0 {
            return None;
        }
        let grown = shadow::resized(outline, *spread);
        let mut tag = Ink::from(*color).fill(moved(shape(&grown), *x, *y));
        if *blur > 0.0 {
            let at = grown.bounds().with_offset((*x, *y));
            let reach = if tag.has("transform") {
                grown.bounds()
            } else {
                at
            };
            tag.put("filter", self.soften(reach, sigma(*blur)));
        }
        if is_cut {
            let away = sigma(*blur) * 3.0 + x.abs() + y.abs() + spread.abs() + 1.0;
            let mut around = PathBuilder::new();
            around.add_rect(
                outline.bounds().with_outset((away * 2.0, away * 2.0)),
                None,
                None,
            );
            around.add_path(&outline.path().with_fill_type(PathFillType::Winding), None);
            around.set_fill_type(PathFillType::EvenOdd);
            let edge = self.edge(&around.detach().into());
            tag = Tag::new("g").with("clip-path", edge).holding(vec![tag]);
        }
        Some(mixed(tag, *blend))
    }

    /// The shadow of an element, whatever its shape.
    fn silhouette(&mut self, of: &str, effect: &Fx, reach: SkRect) -> Option<Tag> {
        let Fx::Shadow {
            x,
            y,
            blur,
            spread,
            color,
            blend,
            ..
        } = effect
        else {
            return None;
        };
        if color.a == 0 {
            return None;
        }
        let mut steps = Vec::new();
        if *spread != 0.0 {
            let how = if *spread > 0.0 { "dilate" } else { "erode" };
            steps.push(
                Tag::new("feMorphology")
                    .with("operator", how)
                    .at("radius", spread.abs()),
            );
        }
        if *blur > 0.0 {
            steps.push(Tag::new("feGaussianBlur").at("stdDeviation", sigma(*blur)));
        }
        let shift = Tag::new("feOffset")
            .at("dx", *x)
            .at("dy", *y)
            .with("result", "shadow");
        let paint = Tag::new("feFlood")
            .with("flood-color", ink::hex(*color))
            .unless(1.0, "flood-opacity", color.alpha());
        let cut = Tag::new("feComposite")
            .with("in2", "shadow")
            .with("operator", "in");
        steps.extend([shift, paint, cut]);
        let filter = self.filter(reach, sigma(*blur), steps);
        let tag = Tag::new("use")
            .with("href", format!("#{of}"))
            .with("filter", filter);
        Some(mixed(tag, *blend))
    }

    /// A shadow inside an outline, as if it were a hole.
    fn hollow(&mut self, outline: &Outline, effect: &Fx) -> Option<Tag> {
        let Fx::Shadow {
            x,
            y,
            blur,
            spread,
            color,
            blend,
            ..
        } = effect
        else {
            return None;
        };
        if color.a == 0 {
            return None;
        }
        let around = Outline::from(shadow::around_hole(outline, (*x, *y), *blur, *spread));
        let mut tag = Ink::from(*color).fill(shape(&around));
        if *blur > 0.0 {
            tag.put("filter", self.soften(around.bounds(), sigma(*blur)));
        }
        let edge = self.edge(outline);
        let tag = Tag::new("g").with("clip-path", edge).holding(vec![tag]);
        Some(mixed(tag, *blend))
    }

    /// A layer without its outer shadows.
    fn paint(&mut self, node: &Node, outline: Option<&Outline>) -> Vec<Tag> {
        let area = SkRect::from_wh(px(node.rect.w), px(node.rect.h));
        let mut tags = match (&node.shape, outline) {
            (Shape::Text(words), _) => self.words(words, node.rect.w, node.rect.h),
            (Shape::Icon(icon), _) => self.icon(node, icon, area),
            (_, Some(outline)) => self.painted(&shape(outline), &node.fills, area, outline),
            (_, None) => Vec::new(),
        };
        let edge = match (outline, &node.shape) {
            (Some(outline), _) => Some(outline.clone()),
            (None, _) if node.borders.is_empty() && node.effects.is_empty() => None,
            (None, _) => self.artist.outline(node),
        };
        for effect in node.effects.iter() {
            if let (Fx::Shadow { inner: true, .. }, Some(edge)) = (effect, &edge) {
                tags.extend(self.hollow(edge, effect));
            }
        }
        // Children lie over the border, unless the layer clips them: then it
        // frames them.
        let is_framed = node.clip || !matches!(node.shape, Shape::Frame | Shape::Group { .. });
        if is_framed {
            self.content(node, outline, &mut tags);
        }
        if let Some(edge) = &edge {
            for border in node.borders.iter() {
                tags.extend(self.border(edge, border, area));
            }
        }
        if !is_framed {
            self.content(node, outline, &mut tags);
        }
        tags
    }

    fn icon(&mut self, node: &Node, icon: &Icon, area: SkRect) -> Vec<Tag> {
        let (w, h) = (node.rect.w, node.rect.h);
        let fonts = self.artist.setter.fonts().clone();
        let drawing = match self.artist.icons.sketch(icon, &fonts) {
            Sketch::Ready(drawing) => drawing,
            Sketch::Coming => return Vec::new(),
            Sketch::Unknown => {
                let (square, line) = unknown(w, h);
                let tag = boxed(Tag::new("rect"), square)
                    .at("rx", line * 2.0)
                    .at("stroke-width", line)
                    .with(
                        "stroke-dasharray",
                        format!("{} {}", number(line * 2.0), number(line * 1.5)),
                    );
                return vec![Ink::from(stand_in::EDGE).stroke(small(tag))];
            }
        };
        let place = drawing.place(w, h);
        let whole = drawing.outline(w, h);
        let part = |path: &skia_safe::Path| shape(&path.with_transform(&place).into());
        let mut tags = Vec::new();
        for ink in self.inks(&node.fills, area, &whole) {
            if let Some(back) = &drawing.back {
                let faint = Ink {
                    opacity: ink.opacity * FAINT,
                    ..ink.clone()
                };
                tags.push(faint.fill(part(back)));
            }
            tags.push(ink.fill(part(&drawing.front)));
        }
        tags
    }

    /// A border, once for each of its fills.
    fn border(&mut self, outline: &Outline, border: &Border, area: SkRect) -> Vec<Tag> {
        if border.width.most() <= 0.0 {
            return Vec::new();
        }
        if let Some(line) = line(outline, border) {
            let whole = border::shape(outline, border, None).map(Outline::from);
            let inks = whole.map(|whole| self.inks(&border.fills, area, &whole));
            let inks = inks.unwrap_or_default().into_iter();
            return inks.map(|ink| ink.stroke(line.clone())).collect();
        }
        let Some(whole) = border::shape(outline, border, None) else {
            return Vec::new();
        };
        let whole = Outline::from(whole);
        self.painted(&shape(&whole), &border.fills, area, &whole)
    }

    /// What is inside a layer. `tags` is what the layer has under it.
    fn content(&mut self, node: &Node, outline: Option<&Outline>, tags: &mut Vec<Tag>) {
        match &node.shape {
            Shape::Note { text } => {
                let w = node.rect.w - NOTE_PADDING * 2.0;
                let words = self.words(&note_words(text), w, node.rect.h);
                let shift = px(NOTE_PADDING);
                let place = matrix(&Matrix::translate((shift, shift)));
                tags.push(Tag::new("g").with("transform", place).holding(words));
            }
            Shape::Web { .. } | Shape::Missing(_) => {
                let area = SkRect::from_wh(px(node.rect.w), px(node.rect.h));
                let look = self.look;
                let image = self.picture(area, &mut |artist, canvas| {
                    artist.content(canvas, node, &look, outline);
                });
                tags.extend(image);
            }
            Shape::Group { combine: Some(_) } => {}
            _ if node.children.is_empty() => {}
            _ => {
                let edge = outline.filter(|outline| node.clip && self.sticks_out(node, outline));
                let inside = self.children(node);
                let Some(edge) = edge.filter(|_| !inside.is_empty()) else {
                    tags.extend(inside);
                    return;
                };
                let edge = self.edge(edge);
                let mut cut = Tag::new("g").with("clip-path", edge);
                // What is cut is put together before it goes on the rest, so
                // a layer in it that mixes needs what it mixes with in there.
                if node.children.iter().any(mixes) {
                    cut.inside = std::mem::take(tags);
                }
                cut.inside.extend(inside);
                tags.push(cut);
            }
        }
    }

    /// Whether anything in a layer reaches past its edge.
    fn sticks_out(&mut self, node: &Node, outline: &Outline) -> bool {
        let Outline::Box(shape) = outline else {
            return true;
        };
        let origin = (px(node.origin.0), px(node.origin.1));
        node.children.iter().any(|child| {
            let (reach, _) = stand(child).map_rect(self.artist.extent(child, true));
            let reach = reach.with_offset(origin);
            // Forgives the rounding of numbers with fewer digits.
            let reach = reach.with_inset((0.01, 0.01));
            !(reach.is_empty() || shape.contains(reach))
        })
    }

    /// What is in a layer. A mask hides what is outside it for those after
    /// it.
    fn children(&mut self, node: &Node) -> Vec<Tag> {
        let mut first: Vec<Tag> = Vec::new();
        let mut masked: Vec<Masked> = Vec::new();
        for child in &node.children {
            if !child.mask {
                let tag = self.layer(child, node.origin);
                let sheet = masked.last_mut().map_or(&mut first, |last| &mut last.tags);
                sheet.extend(tag);
                continue;
            }
            let (how, by) = self.mask(node, child);
            let tags = Vec::new();
            masked.push(Masked { how, by, tags });
        }
        while let Some(Masked { how, by, tags }) = masked.pop() {
            if tags.is_empty() {
                continue;
            }
            let sheet = masked.last_mut().map_or(&mut first, |last| &mut last.tags);
            sheet.push(Tag::new("g").with(how, by).holding(tags));
        }
        first
    }

    /// How a mask cuts what comes after it.
    fn mask(&mut self, node: &Node, mask: &Node) -> (&'static str, String) {
        let shift = Matrix::translate((px(node.origin.0), px(node.origin.1)));
        let to_parent = shift * stand(mask);
        if self.artist.cuts(mask, &self.look)
            && let Some(edge) = self.artist.outline(mask)
        {
            let edge = edge.path().with_transform(&to_parent);
            return ("clip-path", self.edge(&edge.into()));
        }
        let (reach, _) = to_parent.map_rect(self.artist.extent(mask, true));
        let tag = self.layer(mask, node.origin);
        let tag = boxed(Tag::new("mask"), reach)
            .with("maskUnits", "userSpaceOnUse")
            .with("style", "mask-type:alpha")
            .holding(tag.into_iter().collect());
        ("mask", url(&self.defs.add("mask", tag)))
    }
}

/// What a mask cuts, and by which attribute.
struct Masked {
    how: &'static str,
    by: String,
    tags: Vec<Tag>,
}

/// The name somebody gave a layer.
fn own_name(node: &Node) -> Option<&str> {
    let is_kind = !matches!(Kind::from_name(&node.name), Kind::Other(_));
    (!is_kind).then_some(&*node.name)
}

/// Whether a layer mixes with what its parent has under it.
fn mixes(node: &Node) -> bool {
    if node.blend != Blend::Normal {
        return true;
    }
    if node.opacity < 1.0
        || node.effects.iter().any(|effect| {
            matches!(effect, Fx::Blur(radius) if *radius > 0.0)
                || matches!(effect, Fx::Shader { .. })
        })
    {
        return false;
    }
    let own = node.fills.iter();
    let borders = node.borders.iter().flat_map(|border| border.fills.iter());
    let shadows = node.effects.iter().any(|effect| match effect {
        Fx::Shadow { blend, .. } => *blend != Blend::Normal,
        _ => false,
    });
    shadows
        || own.chain(borders).any(|fill| fill.blend != Blend::Normal)
        || node.children.iter().any(|child| {
            // On something it can't be seen through there is nothing else to
            // mix with.
            mixes(child) && (node.fills.is_empty() || !is_ground(node, child))
        })
}

/// How a layer is moved, turned and mirrored.
fn place(node: &Node, shift: (f64, f64)) -> String {
    let (x, y) = (px(node.rect.x + shift.0), px(node.rect.y + shift.1));
    let (w, h) = (px(node.rect.w), px(node.rect.h));
    let mut words = Vec::new();
    let moved = |x: f32, y: f32| format!("translate({} {})", number(x), number(y));
    if number(x) != "0" || number(y) != "0" {
        words.push(moved(x, y));
    }
    if node.rotate != 0.0 {
        let (middle, down) = (number(w / 2.0), number(h / 2.0));
        words.push(format!(
            "rotate({} {middle} {down})",
            number(px(node.rotate))
        ));
    }
    match node.flip {
        Some(Flip::X) => words.extend([moved(w, 0.0), "scale(-1 1)".to_owned()]),
        Some(Flip::Y) => words.extend([moved(0.0, h), "scale(1 -1)".to_owned()]),
        Some(Flip::Both) => words.extend([moved(w, h), "scale(-1 -1)".to_owned()]),
        Some(Flip::None) | None => {}
    }
    words.join(" ")
}

/// An outline as the simplest element that has it.
fn shape(outline: &Outline) -> Tag {
    match outline {
        Outline::Box(shape) => rounded(shape),
        Outline::Path { path, .. } => {
            let tag = Tag::new("path").with("d", data(path, Fine::Very));
            if path.fill_type() == PathFillType::EvenOdd {
                tag.with("fill-rule", "evenodd")
            } else {
                tag
            }
        }
    }
}

fn rounded(shape: &RRect) -> Tag {
    let rect = shape.rect();
    if shape.is_oval() && !rect.is_empty() {
        let tag = |name| {
            Tag::new(name)
                .at("cx", rect.center_x())
                .at("cy", rect.center_y())
        };
        let (x, y) = (rect.width() / 2.0, rect.height() / 2.0);
        return if number(x) == number(y) {
            tag("circle").at("r", x)
        } else {
            tag("ellipse").at("rx", x).at("ry", y)
        };
    }
    let radii = shape.radii_ref();
    let first = Point::new(radii[0].x, radii[0].x);
    if radii.iter().all(|radius| *radius == first) || shape.is_rect() {
        let tag = small(boxed(Tag::new("rect"), *rect));
        return tag.unless(0.0, "rx", first.x);
    }
    let path = skia_safe::Path::rrect(shape, None);
    Tag::new("path").with("d", data(&path, Fine::Very))
}

/// The same without saying that it starts at 0, 0.
fn small(mut tag: Tag) -> Tag {
    tag.attrs
        .retain(|(name, value)| !(matches!(*name, "x" | "y") && value == "0"));
    tag
}

/// The same shape somewhere else.
fn moved(mut tag: Tag, x: f32, y: f32) -> Tag {
    if number(x) == "0" && number(y) == "0" {
        return tag;
    }
    let (across, down) = match tag.name {
        "rect" | "image" => ("x", "y"),
        "circle" | "ellipse" => ("cx", "cy"),
        _ => {
            return tag.with("transform", matrix(&Matrix::translate((x, y))));
        }
    };
    let now = |tag: &Tag, name: &str| -> f32 {
        let said = tag.get(name).and_then(|value| value.parse().ok());
        said.unwrap_or_default()
    };
    let (left, top) = (now(&tag, across) + x, now(&tag, down) + y);
    tag.attrs
        .retain(|(name, _)| *name != across && *name != down);
    tag.attrs.insert(0, (down, number(top)));
    tag.attrs.insert(0, (across, number(left)));
    small(tag)
}

/// The line a border is drawn along, when an SVG draws the same border along
/// it.
fn line(outline: &Outline, border: &Border) -> Option<Tag> {
    let width = px(border.width.most());
    // How far the middle of the line is outside the shape.
    let out = match border.align {
        StrokeAlign::Inside => -width / 2.0,
        StrokeAlign::Center => 0.0,
        StrokeAlign::Outside => width / 2.0,
    };
    match outline {
        Outline::Box(shape) if shape.is_oval() && border.width.is_even() => {
            let place = shape.rect().with_outset((out, out));
            let has_room = place.width() > width && place.height() > width;
            if !has_room || border.align != StrokeAlign::Center && !border::is_circle(shape) {
                return None;
            }
            let tag = rounded(&RRect::new_oval(place));
            Some(drawn_along(tag, &border::oval(place), border, true))
        }
        Outline::Box(shape) => {
            if !border.dash.is_empty() || !border.width.is_even() {
                return None;
            }
            let rect = shape.rect();
            let radius = shape.radii_ref()[0];
            let is_even = shape.radii_ref().iter().all(|own| *own == radius);
            let is_round = (radius.x - radius.y).abs() < 0.001;
            let turn = radius.x + out;
            let has_room = rect.width() + out * 2.0 > width && rect.height() + out * 2.0 > width;
            if !(is_even && is_round && has_room) || radius.x > 0.0 && turn < width / 2.0 {
                return None;
            }
            let rect = rect.with_outset((out, out));
            let radius = if radius.x > 0.0 { turn } else { 0.0 };
            let line = RRect::new_rect_xy(rect, radius, radius);
            Some(rounded(&line).unless(1.0, "stroke-width", width))
        }
        Outline::Path { path, open } => {
            if border.align != StrokeAlign::Center && !open {
                return None;
            }
            let tag = Tag::new("path").with("d", data(path, Fine::Very));
            Some(drawn_along(tag, path, border, !open))
        }
    }
}

/// How a border is drawn along a line that a tag has.
fn drawn_along(tag: Tag, line: &skia_safe::Path, border: &Border, fit: bool) -> Tag {
    let mut tag = tag.unless(1.0, "stroke-width", px(border.width.most()));
    match border.cap {
        Cap::Butt => {}
        Cap::Round => tag.put("stroke-linecap", "round"),
        Cap::Square => tag.put("stroke-linecap", "square"),
    }
    match border.join {
        Join::Miter => {}
        Join::Round => tag.put("stroke-linejoin", "round"),
        Join::Bevel => tag.put("stroke-linejoin", "bevel"),
    }
    if let Some((dashes, start)) = border::dashes_along(line, border, fit) {
        let dashes: Vec<String> = dashes.into_iter().map(number).collect();
        tag.put("stroke-dasharray", dashes.join(" "));
        tag = tag.unless(0.0, "stroke-dashoffset", start);
    }
    tag
}

/// A group with one element in it as only that element, unless that would
/// change what is seen.
fn merged(group: &Tag, inside: &Tag) -> Option<Tag> {
    // What a filter, clip or mask does depends on the order.
    let changes = ["filter", "clip-path", "mask"];
    let both_change =
        changes.iter().any(|name| group.has(name)) && changes.iter().any(|name| inside.has(name));
    let both_say = group
        .attrs
        .iter()
        .any(|(name, _)| *name != "transform" && inside.has(name));
    if both_change || both_say || inside.name == "use" {
        return None;
    }
    let mut tag = inside.clone();
    let refers = tag.attrs.iter().any(|(_, value)| value.starts_with("url("))
        || group
            .attrs
            .iter()
            .any(|(_, value)| value.starts_with("url("));
    for (name, value) in &group.attrs {
        if *name != "transform" {
            tag.put(name, value.clone());
            continue;
        }
        if let Some(inner) = tag.get("transform") {
            // A clip around both would move with the outer one only.
            if refers {
                return None;
            }
            let both = format!("{value} {inner}");
            tag.put("transform", both);
            continue;
        }
        // Something that is only moved can say where it is by itself.
        let shift = value
            .strip_prefix("translate(")
            .and_then(|rest| rest.strip_suffix(')'))
            .and_then(|rest| rest.split_once(' '))
            .and_then(|(x, y)| Some((x.parse().ok()?, y.parse().ok()?)));
        match shift {
            Some((x, y)) if !refers => tag = moved(tag, x, y),
            _ => tag.put("transform", value.clone()),
        }
    }
    if let Some(id) = tag.get("id").map(str::to_owned) {
        tag.put_first("id", id);
    }
    Some(tag)
}

/// Puts a line along a shape on the shape itself, when nothing is between
/// them.
fn joined(tags: &mut Vec<Tag>) {
    let geometry = |tag: &Tag| -> Vec<(&'static str, String)> {
        let own = tag.attrs.iter().filter(|(name, _)| {
            matches!(
                *name,
                "d" | "x" | "y" | "width" | "height" | "rx" | "ry" | "cx" | "cy" | "r"
            )
        });
        own.cloned().collect()
    };
    let is_plain = |tag: &Tag| {
        !["style", "filter", "clip-path", "transform", "id"]
            .iter()
            .any(|name| tag.has(name))
    };
    let mut at = 1;
    while at < tags.len() {
        let (under, over) = (&tags[at - 1], &tags[at]);
        let is_same = under.name == over.name
            && under.inside.is_empty()
            && under.has("fill")
            && !under.has("stroke")
            && over.has("stroke")
            && !over.has("fill")
            && is_plain(under)
            && is_plain(over)
            && geometry(under) == geometry(over);
        if !is_same {
            at += 1;
            continue;
        }
        let over = tags.remove(at);
        for (name, value) in over.attrs {
            tags[at - 1].put(name, value);
        }
    }
}

#[cfg(test)]
#[path = "svg_tests.rs"]
mod tests;
