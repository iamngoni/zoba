//
//  Zoba
//  uses.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What a design uses its variables for. A number alone doesn't say whether
//! it is a length, but the layers that follow it do.

use std::collections::{BTreeSet, HashMap};

use zoba_doc::Document;
use zoba_file::{
    Bind, Edges, Effect, EffectKind, Key, Name, Paint, PaintKind, Props, Real, Size, TextValue,
    Track, Tracks, Value, Var, VarValue,
};

use crate::names::Case;

/// Something a number or words can be for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum Use {
    /// The space between and around things.
    Space,
    /// How big something is, or where.
    Size,
    /// How round corners are.
    Radius,
    /// The size of letters.
    Letters,
    /// The space between letters.
    Tracking,
    /// How thick a border is.
    Border,
    /// How soft something is.
    Blur,
    /// How far a shadow falls.
    Shift,
    /// How heavy letters are.
    Weight,
    /// The height of a line, as a multiple of its letters.
    Leading,
    /// How solid something is.
    Opacity,
    /// A turn, in degrees.
    Turn,
    /// Any other number.
    Count,
    /// The name of a font.
    Font,
    /// Any other words.
    Words,
}

impl Use {
    /// Whether it is a length, which has a unit in style sheets.
    pub const fn is_length(self) -> bool {
        matches!(
            self,
            Self::Space
                | Self::Size
                | Self::Radius
                | Self::Letters
                | Self::Tracking
                | Self::Border
                | Self::Blur
                | Self::Shift
        )
    }

    /// What a number is for, by the key that has it.
    pub const fn of(key: Key) -> Self {
        match key {
            Key::X | Key::Y | Key::W | Key::H | Key::MinW | Key::MaxW | Key::MinH | Key::MaxH => {
                Self::Size
            }
            Key::FontSize => Self::Letters,
            Key::Tracking => Self::Tracking,
            Key::Raise => Self::Shift,
            Key::Weight => Self::Weight,
            Key::LineHeight => Self::Leading,
            Key::Opacity => Self::Opacity,
            Key::Rotate => Self::Turn,
            Key::Font => Self::Font,
            Key::Icon => Self::Words,
            _ => Self::Count,
        }
    }

    /// What a variable that nothing follows is for, going by its name.
    fn guessed(var: &Var) -> Self {
        // Whole words, or `context` would be about text.
        let name = format!("-{}-", Case::Kebab.of(&var.name));
        let has = |words: &[&str]| {
            let mut words = words.iter();
            words.any(|word| name.contains(&format!("-{word}-")))
        };
        if matches!(var.value, VarValue::Text(_)) {
            let is_font = has(&["font", "family", "typeface"]);
            return if is_font { Self::Font } else { Self::Words };
        }
        let known: [(&[&str], Self); 9] = [
            (
                &["radius", "radii", "round", "rounded", "corner"],
                Self::Radius,
            ),
            (&["weight"], Self::Weight),
            (&["leading", "line-height", "lineheight"], Self::Leading),
            (&["tracking", "letter-spacing"], Self::Tracking),
            (&["opacity", "alpha"], Self::Opacity),
            (&["border", "stroke"], Self::Border),
            (&["blur"], Self::Blur),
            (&["font", "text", "type"], Self::Letters),
            (
                &[
                    "ratio", "scale", "count", "columns", "index", "duration", "delay",
                ],
                Self::Count,
            ),
        ];
        let found = known.iter().find(|(words, _)| has(words));
        found.map_or(Self::Space, |(_, own)| *own)
    }
}

/// What each variable of a design is for.
pub(crate) type Uses = HashMap<Name, BTreeSet<Use>>;

/// Looks through a design for what its variables are used for. Names are as
/// the design writes them, so a library's variable is `kit:ink`.
pub(crate) fn uses_of(doc: &Document) -> Uses {
    let mut uses = Uses::new();
    let mut see = |name: &Name, own: Use| {
        uses.entry(name.clone()).or_default().insert(own);
    };
    for layer in doc.layers() {
        in_props(layer.props(), &mut see);
    }
    // What one variable is for goes for the one it follows too.
    for _ in 0..16 {
        let mut has_grown = false;
        for var in doc.vars() {
            let Some(own) = uses.get(&var.name).cloned() else {
                continue;
            };
            let values = var.when.iter().map(|(_, value)| value);
            for name in values.chain([&var.value]).filter_map(VarValue::follows) {
                let followed = uses.entry(name.clone()).or_default();
                let before = followed.len();
                followed.extend(own.iter().copied());
                has_grown |= followed.len() > before;
            }
        }
        if !has_grown {
            break;
        }
    }
    for var in doc.vars() {
        uses.entry(var.name.clone())
            .or_insert_with(|| BTreeSet::from([Use::guessed(var)]));
    }
    uses
}

fn in_props(props: &Props, see: &mut impl FnMut(&Name, Use)) {
    for (key, value) in props.iter() {
        match value {
            Value::Number(number) => bound(number, Use::of(key), see),
            Value::Name(Bind::Var(name)) => see(name, Use::of(key)),
            Value::Text(TextValue::Var(name)) => see(name, Use::Words),
            Value::Size(Size::Is(size)) => bound(size, Use::Size, see),
            Value::Gap(gap) => {
                bound(&gap.row, Use::Space, see);
                bound(&gap.column, Use::Space, see);
            }
            Value::Edges(edges) => in_edges(edges, Use::Space, see),
            Value::Corners(corners) => {
                for corner in [
                    &corners.top_left,
                    &corners.top_right,
                    &corners.bottom_right,
                    &corners.bottom_left,
                ] {
                    bound(corner, Use::Radius, see);
                }
            }
            Value::Tracks(tracks) => {
                if let Tracks::List(tracks) = &**tracks {
                    for track in tracks {
                        if let Track::Is(width) = track {
                            bound(width, Use::Size, see);
                        }
                    }
                }
            }
            Value::Paints(paints) => paints.0.iter().for_each(|paint| in_paint(paint, see)),
            Value::Strokes(strokes) => {
                for stroke in strokes.iter() {
                    in_edges(&stroke.width, Use::Border, see);
                    let paints = stroke.paint.0.iter();
                    paints.for_each(|paint| in_paint(paint, see));
                }
            }
            Value::Effects(effects) => effects.iter().for_each(|effect| in_effect(effect, see)),
            Value::Runs(runs) => runs.iter().for_each(|run| in_props(&run.style, see)),
            Value::Overrides(parts) => parts.0.values().for_each(|part| in_props(part, see)),
            _ => {}
        }
    }
}

fn bound(number: &Bind<Real>, own: Use, see: &mut impl FnMut(&Name, Use)) {
    if let Bind::Var(name) = number {
        see(name, own);
    }
}

fn in_edges(edges: &Edges, own: Use, see: &mut impl FnMut(&Name, Use)) {
    for side in [&edges.top, &edges.right, &edges.bottom, &edges.left] {
        bound(side, own, see);
    }
}

fn in_paint(paint: &Paint, see: &mut impl FnMut(&Name, Use)) {
    bound(&paint.opacity, Use::Opacity, see);
    if let PaintKind::Linear { stops, .. }
    | PaintKind::Radial { stops, .. }
    | PaintKind::Angular { stops, .. } = &paint.kind
    {
        for stop in stops {
            bound(&stop.at, Use::Count, see);
        }
    }
}

fn in_effect(effect: &Effect, see: &mut impl FnMut(&Name, Use)) {
    match &effect.kind {
        EffectKind::Shadow {
            x, y, blur, spread, ..
        } => {
            bound(x, Use::Shift, see);
            bound(y, Use::Shift, see);
            bound(blur, Use::Blur, see);
            bound(spread, Use::Shift, see);
        }
        EffectKind::Blur { radius } | EffectKind::BackdropBlur { radius } => {
            bound(radius, Use::Blur, see);
        }
        EffectKind::Glass {
            refraction,
            depth,
            blur,
            ..
        } => {
            bound(refraction, Use::Count, see);
            bound(depth, Use::Size, see);
            bound(blur, Use::Blur, see);
        }
        EffectKind::Shader { .. } => {}
    }
}

#[cfg(test)]
#[path = "uses_tests.rs"]
mod tests;
