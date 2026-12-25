//
//  Zoba
//  scale.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Makes layers larger and smaller. Stretching gives what is in a group more
//! or less room, and leaves borders and letters as they are. Scaling makes all
//! of it so many times as large, as if one came closer.

use serde_json::Value as Json;
use zoba_doc::{
    Document, Draft, EditError, FONT_SIZE, Node, Part, Shape, Sizing, VarTable, Why, expand,
};
use zoba_file::{
    Bind, Corners, Edges, Effect, EffectKind, Gap, JsonMap, Key, Kind, LayoutMode, Path, Pin, Real,
    Run, Size, Stroke, Theme, Track, Tracks, Value,
};
use zoba_layout::stretches;

use crate::{
    Views,
    arrange::{neat, share},
};

/// How many times as large something can be made at once, either way.
const MOST: f64 = 1000.0;

/// Stretches everything in a group, which is as big as what is in it.
///
/// # Errors
///
/// Says when something in it can't be changed.
pub fn stretch(draft: &mut Draft, group: &Node, by: (f64, f64)) -> Result<(), EditError> {
    for child in &group.children {
        // One that lies on its side gets wider where the group gets higher.
        let is_on_its_side = child.rotate.to_radians().sin().abs() > 0.707;
        let mut own = if is_on_its_side { (by.1, by.0) } else { by };
        // Words that are as wide as they are stay that way.
        let is_text = matches!(child.shape, Shape::Text(_));
        if is_text && child.w == Sizing::Hug {
            own.0 = 1.0;
        }
        if is_text && child.h == Sizing::Hug {
            own.1 = 1.0;
        }
        let (w, h) = (child.rect.w * own.0, child.rect.h * own.1);
        let (x, y) = child.rect.center();
        let (x, y) = (x * by.0 - w / 2.0, y * by.1 - h / 2.0);
        let mut keys = JsonMap::new();
        let mut origin = (0.0, 0.0);
        if is_group(child) {
            origin = (child.origin.0 * own.0, child.origin.1 * own.1);
            stretch(draft, child, own)?;
        } else {
            if (own.0 - 1.0).abs() > 1e-9 {
                keys.insert("w".into(), neat(w));
            }
            if (own.1 - 1.0).abs() > 1e-9 {
                keys.insert("h".into(), neat(h));
            }
        }
        keys.insert("x".into(), neat(x + origin.0));
        keys.insert("y".into(), neat(y + origin.1));
        keys.insert("pin".into(), Json::Null);
        draft.update(&child.path, &keys)?;
    }
    Ok(())
}

impl Views {
    /// Gives a group another size by stretching what is in it. Its top left
    /// corner stays where it is.
    ///
    /// # Errors
    ///
    /// Says when it is hidden, or when something in it can't be changed.
    pub fn stretch(
        &self,
        draft: &mut Draft,
        path: &Path,
        (w, h): (Option<f64>, Option<f64>),
    ) -> Result<(), EditError> {
        let found = self.look_up(draft, path)?;
        let Some(node) = found.node() else {
            return Ok(());
        };
        let by = |wanted: Option<f64>, now: f64| wanted.map_or(1.0, |wanted| share(wanted, now));
        let by = (by(w, node.rect.w), by(h, node.rect.h));
        if by == (1.0, 1.0) {
            return Ok(());
        }
        stretch(draft, node, by)?;
        keep_corner(draft, node, by)
    }

    /// Makes a layer so many times as large, with everything in it: sizes and
    /// gaps, letters, borders, corners and shadows. Its top left corner stays
    /// where it is. Lengths that followed a variable become numbers.
    ///
    /// # Errors
    ///
    /// Says when `by` makes no sense or the layer is hidden.
    pub fn scale(&self, draft: &mut Draft, path: &Path, by: f64) -> Result<(), EditError> {
        if !(1.0 / MOST..=MOST).contains(&by) {
            return Err(EditError::new(
                Why::Value,
                format!("something can be made 0.001 to {MOST} times as large, not {by}"),
            ));
        }
        let found = self.look_up(draft, path)?;
        // What it was like before anything changes says how it will be.
        let before = draft.doc().clone();
        let whole = expand(&before, path.first());
        let (Some(node), Some(whole)) = (found.node(), &whole) else {
            return Ok(());
        };
        let around: Vec<_> = before.above(path.first()).collect();
        let themes = around.iter().rev().filter_map(|layer| layer.theme());
        let mut theme = themes.fold(Theme::default(), |all, own| all.with(own));
        let mut part = whole;
        while part.path != *path {
            if let Some(own) = part.layer.theme() {
                theme = theme.with(own);
            }
            let next = part
                .children
                .iter()
                .find(|child| child.find(path).is_some());
            let Some(next) = next else { return Ok(()) };
            part = next;
        }
        let scaler = Scaler { by };
        for (key, value) in scaler.given(node, found.parent()) {
            draft.set(path, key, Some(value))?;
        }
        let stands = Stands {
            is_first: true,
            has_room: found.parent().is_some_and(|parent| !is_group(parent)),
        };
        scaler.whole(draft, part, node, &theme, stands)?;
        if is_group(node) {
            keep_corner(draft, node, (by, by))?;
        }
        Ok(())
    }
}

const fn is_group(node: &Node) -> bool {
    matches!(node.shape, Shape::Group { .. })
}

/// Puts the box of a group that was stretched back where it was. What is in a
/// group is placed from a point that needn't be the corner of its box.
fn keep_corner(draft: &mut Draft, group: &Node, by: (f64, f64)) -> Result<(), EditError> {
    if group.pin != Pin::TOP_LEFT || group.origin == (0.0, 0.0) {
        return Ok(());
    }
    let keys = JsonMap::from_iter([
        ("x".to_owned(), neat(group.rect.x + group.origin.0 * by.0)),
        ("y".to_owned(), neat(group.rect.y + group.origin.1 * by.1)),
    ]);
    draft.update(&group.path, &keys)
}

/// Makes everything so many times as large.
struct Scaler {
    by: f64,
}

/// Where a layer that is made larger stands.
#[derive(Clone, Copy)]
struct Stands {
    /// It is the one that was asked for, which stays where it is.
    is_first: bool,
    /// What it is in has a size that it can fill. A group and a page have none.
    has_room: bool,
}

/// What the lengths of one layer follow.
struct Around<'a, 'd> {
    part: &'a Part<'d>,
    theme: &'a Theme,
}

impl Around<'_, '_> {
    /// What a length is here, whatever it follows.
    fn number(&self, key: Key, length: &Bind<Real>) -> f64 {
        let doc: &Document = self.part.doc_for(key);
        let table = VarTable::new(doc);
        let number = table.number(length, &table.theme(self.theme));
        number.unwrap_or_default()
    }
}

impl Scaler {
    fn whole(
        &self,
        draft: &mut Draft,
        part: &Part<'_>,
        node: &Node,
        theme: &Theme,
        stands: Stands,
    ) -> Result<(), EditError> {
        let own = part.layer.theme().map(|own| theme.with(own));
        let theme = own.as_ref().unwrap_or(theme);
        let around = Around { part, theme };
        for (key, value) in part.layer.props().iter() {
            if stands.is_first && matches!(key, Key::X | Key::Y) {
                continue;
            }
            if let Some(value) = self.value(&around, key, value) {
                draft.set(&part.path, key, Some(value))?;
            }
        }
        for (key, value) in self.unsaid(part, node, stands) {
            draft.set(&part.path, key, Some(value))?;
        }
        let inside = Stands {
            is_first: false,
            has_room: !is_group(node),
        };
        for child in &part.children {
            let node = node.children.iter().find(|node| node.path == child.path);
            if let Some(node) = node {
                self.whole(draft, child, node, theme, inside)?;
            }
        }
        Ok(())
    }

    fn size(&self, now: f64) -> Value {
        Value::Size(Size::Is(self.length(now).into()))
    }

    /// The sizes that a layer gets from the frame it is in, which stays as it
    /// is.
    fn given(&self, node: &Node, parent: Option<&Node>) -> Vec<(Key, Value)> {
        let Some(parent) = parent.filter(|parent| !is_group(parent) && !is_group(node)) else {
            return Vec::new();
        };
        let is_down = parent.layout.mode == LayoutMode::Column;
        let sides = [
            (Key::W, node.w, node.rect.w, is_down),
            (Key::H, node.h, node.rect.h, !is_down),
        ];
        let given = sides.into_iter().filter(|(_, sizing, _, is_across)| {
            *sizing == Sizing::Fill || *is_across && stretches(parent, node, *sizing)
        });
        given
            .map(|(key, _, now, _)| (key, self.size(now)))
            .collect()
    }

    fn length(&self, length: f64) -> Real {
        let length = (length * self.by * 1000.0).round() / 1000.0;
        Real::new(length + 0.0).unwrap_or(Real::ZERO)
    }

    /// Sizes that a layer has without saying so, and that don't come from
    /// what is in it.
    fn unsaid(&self, part: &Part<'_>, node: &Node, stands: Stands) -> Vec<(Key, Value)> {
        let layer = &part.layer;
        let mut keys = Vec::new();
        if layer.kind == Kind::Text && layer.get(Key::FontSize).is_none() {
            let size = self.length(f64::from(FONT_SIZE));
            keys.push((Key::FontSize, Value::Number(size.into())));
        }
        if layer.kind == Kind::Web && layer.get(Key::Zoom).is_none() {
            keys.push((Key::Zoom, Value::Number(self.length(1.0).into())));
        }
        let fits_itself = is_group(node) || matches!(node.shape, Shape::Frame | Shape::Text(_));
        if !fits_itself {
            let sides = [(Key::W, node.w, node.rect.w), (Key::H, node.h, node.rect.h)];
            // One that should fill what has no size has the size of its own.
            let natural = sides.into_iter().filter(|(_, sizing, now)| {
                let is_own = *sizing == Sizing::Hug || *sizing == Sizing::Fill && !stands.has_room;
                is_own && *now > 0.0
            });
            keys.extend(natural.map(|(key, _, now)| (key, self.size(now))));
        }
        keys
    }

    /// A value with every length in it changed. `None` when it has none.
    fn value(&self, around: &Around<'_, '_>, key: Key, value: &Value) -> Option<Value> {
        let is = |length: &Bind<Real>| Bind::Is(self.length(around.number(key, length)));
        Some(match value {
            Value::Number(length)
                if matches!(
                    key,
                    Key::X
                        | Key::Y
                        | Key::MinW
                        | Key::MaxW
                        | Key::MinH
                        | Key::MaxH
                        | Key::FontSize
                        | Key::Tracking
                        | Key::Raise
                        | Key::Zoom
                ) =>
            {
                Value::Number(is(length))
            }
            Value::Size(Size::Is(length)) => Value::Size(Size::Is(is(length))),
            Value::Gap(gap) => {
                let (row, column) = (is(&gap.row), is(&gap.column));
                Value::Gap(Gap { row, column }.into())
            }
            Value::Edges(sides) => Value::Edges(edges(sides, &is).into()),
            Value::Corners(corners) => {
                let corners = Corners {
                    top_left: is(&corners.top_left),
                    top_right: is(&corners.top_right),
                    bottom_right: is(&corners.bottom_right),
                    bottom_left: is(&corners.bottom_left),
                };
                Value::Corners(corners.into())
            }
            Value::Strokes(strokes) => {
                let strokes = strokes.iter().map(|stroke| Stroke {
                    width: edges(&stroke.width, &is),
                    dash: stroke
                        .dash
                        .iter()
                        .map(|length| self.length(length.get()))
                        .collect(),
                    ..stroke.clone()
                });
                Value::Strokes(strokes.collect())
            }
            Value::Effects(effects) => {
                Value::Effects(effects.iter().map(|one| effect(one, &is)).collect())
            }
            Value::Tracks(tracks) => match &**tracks {
                Tracks::Count(_) => return None,
                Tracks::List(tracks) => {
                    let tracks = tracks.iter().map(|track| match track {
                        Track::Is(length) => Track::Is(is(length)),
                        other => other.clone(),
                    });
                    Value::Tracks(Tracks::List(tracks.collect()).into())
                }
            },
            Value::Runs(runs) => {
                let runs = runs.iter().map(|run| self.run(around, run));
                Value::Runs(runs.collect())
            }
            _ => return None,
        })
    }

    fn run(&self, around: &Around<'_, '_>, run: &Run) -> Run {
        let mut new = run.clone();
        for (key, value) in run.style.iter() {
            if let Some(value) = self.value(around, key, value) {
                new.style.set(key, value);
            }
        }
        new
    }
}

fn edges(sides: &Edges, is: &dyn Fn(&Bind<Real>) -> Bind<Real>) -> Edges {
    Edges {
        top: is(&sides.top),
        right: is(&sides.right),
        bottom: is(&sides.bottom),
        left: is(&sides.left),
    }
}

fn effect(effect: &Effect, is: &dyn Fn(&Bind<Real>) -> Bind<Real>) -> Effect {
    let mut new = effect.clone();
    match &mut new.kind {
        EffectKind::Shadow {
            x, y, blur, spread, ..
        } => {
            for length in [x, y, blur, spread] {
                *length = is(length);
            }
        }
        EffectKind::Blur { radius } | EffectKind::BackdropBlur { radius } => *radius = is(radius),
        EffectKind::Glass {
            refraction,
            depth,
            blur,
            ..
        } => {
            for length in [refraction, depth, blur] {
                *length = is(length);
            }
        }
        EffectKind::Shader { .. } => {}
    }
    new
}

#[cfg(test)]
#[path = "scale_tests.rs"]
mod tests;
