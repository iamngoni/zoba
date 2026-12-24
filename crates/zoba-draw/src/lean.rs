//
//  Zoba
//  lean.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Which layers can be drawn by themselves and laid over the rest later, and
//! which need what is behind them.

use skia_safe::Rect as SkRect;
use zoba_doc::{Fill, FillKind, Fx, Node, Rect, Shape};
use zoba_file::Blend;

use crate::Artist;

/// What a layer needs of what is behind it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Lean {
    /// Nothing.
    No,
    /// Nothing, but something in it looks this far around itself. A part of
    /// the layer only comes out right with that much more around it.
    Within(f32),
    /// It mixes with it, blurs it or bends it, so it has to be drawn over it.
    Yes,
}

/// What a layer and those in it need.
#[derive(Clone, Copy, Default)]
struct Needs {
    /// Something mixes with what is behind the layer, or looks at it.
    behind: bool,
    /// How far something looks around itself.
    near: f32,
    /// Something may look anywhere.
    all: bool,
}

impl Needs {
    fn and(self, other: Self) -> Self {
        Self {
            behind: self.behind || other.behind,
            near: self.near.max(other.near),
            all: self.all || other.all,
        }
    }
}

impl Artist {
    /// What a layer needs of what is behind it.
    pub fn leans(&mut self, node: &Node) -> Lean {
        let needs = self.needs(node);
        if needs.behind || needs.all {
            Lean::Yes
        } else if needs.near > 0.0 {
            Lean::Within(needs.near)
        } else {
            Lean::No
        }
    }

    fn needs(&mut self, node: &Node) -> Needs {
        if node.opacity <= 0.0 {
            return Needs::default();
        }
        let mut needs = Needs {
            behind: node.blend != Blend::Normal,
            ..Needs::default()
        };
        let mut has_sheet = node.opacity < 1.0 || needs.behind;
        for effect in node.effects.iter() {
            match effect {
                Fx::BackdropBlur(radius) if *radius > 0.0 => {
                    needs.behind = true;
                    needs.near = needs.near.max(reach(*radius));
                }
                Fx::Glass {
                    refraction, blur, ..
                } => {
                    needs.behind = true;
                    needs.near = needs.near.max(refraction.abs() + reach(*blur) + 1.0);
                }
                Fx::Shader { asset, inputs, .. } => {
                    has_sheet = true;
                    let program = self.mixer.program(asset);
                    needs.all |= program.is_some_and(|own| own.backdrop(inputs).is_some());
                }
                Fx::Blur(radius) => has_sheet |= *radius > 0.0,
                Fx::Shadow { blend, .. } => needs.behind |= *blend != Blend::Normal,
                Fx::BackdropBlur(_) => {}
            }
        }
        let inner = self.inner_needs(node);
        needs.and(Needs {
            // On a sheet of its own there is nothing behind anything.
            behind: inner.behind && !has_sheet,
            ..inner
        })
    }

    /// What a layer's own paint and the layers in it need.
    fn inner_needs(&mut self, node: &Node) -> Needs {
        let mut needs = Needs::default();
        let mut is_covered = false;
        for fill in node.fills.iter() {
            let own = self.fill_needs(fill);
            needs = needs.and(Needs {
                behind: own.behind && !is_covered,
                ..own
            });
            is_covered |= is_solid(fill);
        }
        for border in node.borders.iter() {
            needs = needs.and(self.fills_need(&border.fills));
        }
        if let Shape::Text(words) = &node.shape {
            for run in &words.runs {
                needs = needs.and(self.fills_need(&run.style.fills));
            }
        }
        // Of shapes joined into one, only the outline is left.
        if matches!(node.shape, Shape::Group { combine: Some(_) }) {
            return needs;
        }
        for child in &node.children {
            let mut own = self.needs(child);
            if own.behind && is_covered && is_ground(node, child) {
                own.behind = !node.clip && !fits(&self.reach(child), &inside(node));
            }
            needs = needs.and(own);
        }
        needs
    }

    fn fills_need(&mut self, fills: &[Fill]) -> Needs {
        fills
            .iter()
            .map(|fill| self.fill_needs(fill))
            .fold(Needs::default(), Needs::and)
    }

    fn fill_needs(&mut self, fill: &Fill) -> Needs {
        let looks = match &fill.kind {
            FillKind::Shader { asset, inputs, .. } => {
                let program = self.mixer.program(asset);
                program.is_some_and(|own| own.backdrop(inputs).is_some())
            }
            _ => false,
        };
        Needs {
            behind: fill.blend != Blend::Normal,
            near: 0.0,
            all: looks,
        }
    }
}

/// How far a blur looks.
fn reach(radius: f32) -> f32 {
    radius.max(0.0) * 3.0
}

/// Whether nothing can be seen through a fill. Pictures may have holes.
fn is_solid(fill: &Fill) -> bool {
    fill.opacity >= 1.0
        && fill.blend == Blend::Normal
        && matches!(&fill.kind, FillKind::Solid(color) if color.a == 255)
}

/// Whether a layer is what is behind one of those in it, all of it.
pub(crate) fn is_ground(node: &Node, child: &Node) -> bool {
    node.clip || node.fills.iter().any(is_solid) && fits(&child.bounds(), &inside(node))
}

/// A layer's box in the space of those in it.
fn inside(node: &Node) -> Rect {
    Rect::new(-node.origin.0, -node.origin.1, node.rect.w, node.rect.h)
}

fn fits(inner: &Rect, outer: &Rect) -> bool {
    inner.x >= outer.x
        && inner.y >= outer.y
        && inner.right() <= outer.right()
        && inner.bottom() <= outer.bottom()
}

/// What two boxes share. They always share something where this is asked.
pub(crate) fn shared(a: SkRect, b: SkRect) -> SkRect {
    let mut both = a;
    if both.intersect(b) { both } else { a }
}

#[cfg(test)]
#[path = "lean_tests.rs"]
mod tests;
