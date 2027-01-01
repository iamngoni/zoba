//
//  Zoba
//  refs.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Finds what values refer to, and can put something else in its place.
//!
//! One walk serves renaming a variable, copying layers between files,
//! swapping a picture and finding what nothing uses any more.

use std::sync::Arc;

use serde_json::Value as Json;

use crate::{
    AssetId, Bind, Corners, Edges, Effect, EffectKind, Gap, Go, Id, Input, Inputs, Key, Layer,
    Name, Overrides, Paint, PaintKind, Paints, Props, Ref, Run, Size, Stop, Stroke, TextValue,
    Theme, Track, Tracks, Value, VarValue, key::SetValues,
};

/// Is shown each thing a value refers to. Giving something back puts it in
/// the old one's place.
///
/// Values a use sets by name are only known to be a colour or plain words once
/// its component is. They are shown whenever they could be a reference, so
/// check that a name exists before acting on it.
pub trait Refs {
    /// Sees a variable, by name.
    fn var(&mut self, _name: &Name) -> Option<Name> {
        None
    }

    /// Sees a picture, script or shader.
    fn asset(&mut self, _id: &AssetId) -> Option<AssetId> {
        None
    }

    /// Sees a component.
    fn component(&mut self, _of: &Ref) -> Option<Ref> {
        None
    }

    /// Sees a screen that a click leads to.
    fn screen(&mut self, _id: Id) -> Option<Id> {
        None
    }

    /// Sees the theme that something is shown in.
    fn theme(&mut self, _theme: &Theme) -> Option<Theme> {
        None
    }
}

/// The items with some changed, or `None` when none did.
fn map_all<T: Clone>(items: &[T], mut map: impl FnMut(&T) -> Option<T>) -> Option<Vec<T>> {
    let mut mapped: Option<Vec<T>> = None;
    for (at, item) in items.iter().enumerate() {
        if let Some(new) = map(item) {
            mapped.get_or_insert_with(|| items.to_vec())[at] = new;
        }
    }
    mapped
}

fn bind<T>(value: &Bind<T>, refs: &mut dyn Refs) -> Option<Bind<T>> {
    refs.var(value.variable()?).map(Bind::Var)
}

/// Changes one field of a clone when its new value is known.
macro_rules! change {
    ($from:expr, $refs:expr, { $($field:ident = $map:expr),+ $(,)? }) => {{
        let mut new = None;
        $(if let Some(value) = $map(&$from.$field, $refs) {
            new.get_or_insert_with(|| $from.clone()).$field = value;
        })+
        new
    }};
}

fn edges(edges: &Edges, refs: &mut dyn Refs) -> Option<Edges> {
    change!(edges, refs, { top = bind, right = bind, bottom = bind, left = bind })
}

fn corners(corners: &Corners, refs: &mut dyn Refs) -> Option<Corners> {
    change!(corners, refs, { top_left = bind, top_right = bind, bottom_right = bind, bottom_left = bind })
}

fn gap(gap: &Gap, refs: &mut dyn Refs) -> Option<Gap> {
    change!(gap, refs, { row = bind, column = bind })
}

fn stops(stops: &[Stop], refs: &mut dyn Refs) -> Option<Vec<Stop>> {
    map_all(
        stops,
        |stop| change!(stop, refs, { color = bind, at = bind }),
    )
}

fn input(input: &Input, refs: &mut dyn Refs) -> Option<Input> {
    match input {
        Input::Var(name) => refs.var(name).map(Input::Var),
        Input::Text(words) => refs
            .asset(&words.parse().ok()?)
            .map(|id| Input::Text(id.as_str().into())),
        _ => None,
    }
}

fn inputs(inputs: &Inputs, refs: &mut dyn Refs) -> Option<Inputs> {
    let mut new = None;
    for (name, value) in inputs {
        if let Some(value) = input(value, refs) {
            new.get_or_insert_with(|| inputs.clone())
                .insert(name.clone(), value);
        }
    }
    new
}

fn paint_kind(kind: &PaintKind, refs: &mut dyn Refs) -> Option<PaintKind> {
    let mut new = kind.clone();
    let changed = match &mut new {
        PaintKind::Solid(color) => bind(color, refs).map(|value| *color = value).is_some(),
        PaintKind::Linear { stops: all, .. }
        | PaintKind::Radial { stops: all, .. }
        | PaintKind::Angular { stops: all, .. } => {
            stops(all, refs).map(|value| *all = value).is_some()
        }
        PaintKind::Mesh { colors, .. } => map_all(colors, |color| bind(color, refs))
            .map(|value| *colors = value)
            .is_some(),
        PaintKind::Image { asset, .. } => refs.asset(asset).map(|value| *asset = value).is_some(),
        PaintKind::Shader { asset, inputs: all } => {
            let asset = refs.asset(asset).map(|value| *asset = value).is_some();
            inputs(all, refs).map(|value| *all = value).is_some() || asset
        }
    };
    changed.then_some(new)
}

fn paint(paint: &Paint, refs: &mut dyn Refs) -> Option<Paint> {
    change!(paint, refs, { kind = paint_kind, opacity = bind, hidden = bind })
}

fn paints(paints: &Paints, refs: &mut dyn Refs) -> Option<Paints> {
    map_all(&paints.0, |one| paint(one, refs)).map(|all| Paints(all.into()))
}

fn stroke(stroke: &Stroke, refs: &mut dyn Refs) -> Option<Stroke> {
    change!(stroke, refs, { paint = paints, width = edges })
}

fn effect_kind(kind: &EffectKind, refs: &mut dyn Refs) -> Option<EffectKind> {
    let mut new = kind.clone();
    let mut changed = false;
    let mut follow = |value: &mut Bind<crate::Real>, refs: &mut dyn Refs| {
        if let Some(found) = bind(value, refs) {
            *value = found;
            changed = true;
        }
    };
    match &mut new {
        EffectKind::Shadow {
            x,
            y,
            blur,
            spread,
            color,
            ..
        } => {
            for length in [x, y, blur, spread] {
                follow(length, refs);
            }
            if let Some(found) = bind(color, refs) {
                *color = found;
                changed = true;
            }
        }
        EffectKind::Blur { radius } | EffectKind::BackdropBlur { radius } => follow(radius, refs),
        EffectKind::Glass {
            refraction,
            depth,
            blur,
            tint,
        } => {
            for length in [refraction, depth, blur] {
                follow(length, refs);
            }
            if let Some(found) = bind(tint, refs) {
                *tint = found;
                changed = true;
            }
        }
        EffectKind::Shader { asset, inputs: all } => {
            if let Some(found) = refs.asset(asset) {
                *asset = found;
                changed = true;
            }
            if let Some(found) = inputs(all, refs) {
                *all = found;
                changed = true;
            }
        }
    }
    changed.then_some(new)
}

fn effect(effect: &Effect, refs: &mut dyn Refs) -> Option<Effect> {
    change!(effect, refs, { kind = effect_kind, hidden = bind })
}

/// A value set by name, which could be anything.
fn json(value: &Json, refs: &mut dyn Refs) -> Option<Json> {
    match value {
        Json::String(words) => {
            if let Some(name) = words.strip_prefix('$').filter(|name| !name.is_empty()) {
                return refs
                    .var(&name.into())
                    .map(|name| Json::String(format!("${name}")));
            }
            if let Some(of) = words.parse().ok().and_then(|of| refs.component(&of)) {
                return Some(Json::String(of.to_string()));
            }
            if let Some(to) = words.parse().ok().and_then(|id| refs.screen(id)) {
                return Some(Json::String(to.to_string()));
            }
            words
                .parse()
                .ok()
                .and_then(|id| refs.asset(&id))
                .map(|id| Json::String(id.to_string()))
        }
        Json::Array(items) => map_all(items, |item| json(item, refs)).map(Json::Array),
        Json::Object(map) => {
            if let (Some(name), 1) = (map.get("var").and_then(Json::as_str), map.len()) {
                return refs
                    .var(&name.into())
                    .map(|name| serde_json::json!({"var": *name}));
            }
            let mut new = None;
            for (key, item) in map {
                if let Some(item) = json(item, refs) {
                    new.get_or_insert_with(|| map.clone())[key] = item;
                }
            }
            new.map(Json::Object)
        }
        _ => None,
    }
}

impl Value {
    /// Shows `refs` everything this value refers to. Gives the new value back
    /// when that changed something.
    pub fn map_refs(&self, refs: &mut dyn Refs) -> Option<Self> {
        match self {
            Self::Number(value) => bind(value, refs).map(Self::Number),
            Self::Toggle(value) => bind(value, refs).map(Self::Toggle),
            Self::Name(value) => bind(value, refs).map(Self::Name),
            Self::Text(TextValue::Var(name)) => {
                refs.var(name).map(|name| Self::Text(TextValue::Var(name)))
            }
            Self::Runs(runs) => map_all(runs, |run| {
                run.style.map_refs(refs).map(|style| Run {
                    style,
                    ..run.clone()
                })
            })
            .map(|runs| Self::Runs(runs.into())),
            Self::Size(Size::Is(value)) => {
                bind(value, refs).map(|value| Self::Size(Size::Is(value)))
            }
            Self::Gap(value) => gap(value, refs).map(|value| Self::Gap(value.into())),
            Self::Edges(value) => edges(value, refs).map(|value| Self::Edges(value.into())),
            Self::Corners(value) => corners(value, refs).map(|value| Self::Corners(value.into())),
            Self::Paints(value) => paints(value, refs).map(Self::Paints),
            Self::Strokes(value) => {
                map_all(value, |one| stroke(one, refs)).map(|all| Self::Strokes(all.into()))
            }
            Self::Effects(value) => {
                map_all(value, |one| effect(one, refs)).map(|all| Self::Effects(all.into()))
            }
            Self::Ref(of) => refs.component(of).map(|of| Self::Ref(of.into())),
            Self::Asset(id) => refs.asset(id).map(Self::Asset),
            Self::Go(go) => {
                let to = refs.screen(go.screen()?)?;
                Some(Self::Go(Go::leading_to(go, to).into()))
            }
            Self::Set(set) => {
                let mut new = None;
                for (name, value) in &set.0 {
                    if let Some(value) = json(value, refs) {
                        new.get_or_insert_with(|| SetValues(set.0.clone()))
                            .0
                            .insert(Arc::clone(name), value);
                    }
                }
                new.map(|set| Self::Set(set.into()))
            }
            Self::Overrides(all) => {
                let mut new = None;
                for (path, props) in &all.0 {
                    if let Some(props) = props.map_refs(refs) {
                        new.get_or_insert_with(|| Overrides(all.0.clone()))
                            .0
                            .insert(path.clone(), props);
                    }
                }
                new.map(|all| Self::Overrides(all.into()))
            }
            Self::Inputs(all) => inputs(all, refs).map(|all| Self::Inputs(all.into())),
            Self::Tracks(tracks) => match &**tracks {
                Tracks::Count(_) => None,
                Tracks::List(list) => map_all(list, |track| match track {
                    Track::Is(width) => bind(width, refs).map(Track::Is),
                    _ => None,
                })
                .map(|list| Self::Tracks(Tracks::List(list).into())),
            },
            _ => None,
        }
    }
}

impl Props {
    /// Shows `refs` everything these keys refer to. Gives new ones back when
    /// that changed something.
    pub fn map_refs(&self, refs: &mut dyn Refs) -> Option<Self> {
        let mut new = None;
        for (key, value) in self.iter() {
            let changed = match value {
                // What a variant is looks the same, and isn't about a theme.
                Value::Theme(theme) if key == Key::Theme => {
                    refs.theme(theme).map(|theme| Value::Theme(theme.into()))
                }
                value => value.map_refs(refs),
            };
            if let Some(value) = changed {
                new.get_or_insert_with(|| self.clone()).set(key, value);
            }
        }
        new
    }
}

impl Layer {
    /// Shows `refs` everything the layer refers to. Gives a new layer back
    /// when that changed something.
    pub fn map_refs(&self, refs: &mut dyn Refs) -> Option<Self> {
        self.props().map_refs(refs).map(|props| {
            let mut layer = self.clone();
            for (key, value) in props.iter() {
                layer.set(key, value.clone());
            }
            layer
        })
    }
}

impl VarValue {
    /// Shows `refs` the variable this one follows, if it does.
    pub fn map_refs(&self, refs: &mut dyn Refs) -> Option<Self> {
        match self {
            Self::Color(value) => bind(value, refs).map(Self::Color),
            Self::Number(value) => bind(value, refs).map(Self::Number),
            Self::Toggle(value) => bind(value, refs).map(Self::Toggle),
            Self::Text(TextValue::Var(name)) => {
                refs.var(name).map(|name| Self::Text(TextValue::Var(name)))
            }
            Self::Text(TextValue::Is(_)) => None,
        }
    }
}

#[cfg(test)]
#[path = "refs_tests.rs"]
mod tests;
