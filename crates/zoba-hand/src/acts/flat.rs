//
//  Zoba
//  flat.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Paths made of what layers look like: of several layers at once, and of
//! the borders around them.

use serde_json::{Value as Json, json};
use skia_safe::{Path as Outline, PathFillType, PathOp};
use zoba_doc::{At, Draft, EditError, Node, Shape, Users, Why};
use zoba_draw::{Artist, Curve};
use zoba_file::{Id, JsonMap, Kind, Path};
use zoba_view::{Affine, Placed, Views};

use super::style::{borders_of, fill_of, paint_of};
use crate::{
    drag::{Part, neat},
    hand::Hand,
    points::{around, settle},
};

/// The first thing in a layer that can't be a path.
fn odd_one(node: &Node) -> Option<&Node> {
    let can_be = match &node.shape {
        _ if node.of.is_some() || node.mask => false,
        Shape::Group { combine: None } => return node.children.iter().find_map(odd_one),
        // A frame with nothing in it is a rectangle.
        Shape::Frame => node.children.is_empty(),
        Shape::Script { .. } | Shape::Web { .. } | Shape::Note { .. } | Shape::Missing(_) => false,
        _ => true,
    };
    (!can_be).then_some(node)
}

/// Whether a layer has a fill that can be seen.
fn is_filled(node: &Node) -> bool {
    match &node.shape {
        Shape::Text(words) => words.runs.iter().any(|run| !run.style.fills.is_empty()),
        _ => !node.fills.is_empty(),
    }
}

/// The shapes a layer is made of: itself, or what is in a group.
fn shapes<'a>(placed: Placed<'a>, all: &mut Vec<Placed<'a>>) {
    if matches!(placed.node.shape, Shape::Group { combine: None }) {
        for child in placed.children() {
            shapes(child, all);
        }
    } else {
        all.push(placed);
    }
}

/// Several shapes as one.
#[derive(Default)]
struct Whole {
    curve: Curve,
    /// Whether a place inside two of its lines is outside of it.
    is_odd: bool,
    /// Whether it is still lines, because none of them has a fill.
    is_lines: bool,
}

impl Whole {
    /// `None` when Skia can't make out what they cover.
    fn new(artist: &mut Artist, shapes: &[Placed<'_>]) -> Option<Self> {
        let mut whole = Self {
            is_lines: !shapes.iter().any(|own| is_filled(own.node)),
            ..Self::default()
        };
        // Joining shapes changes their points, so it is only done when there
        // are several.
        let is_joined = !whole.is_lines && shapes.len() > 1;
        let mut joined: Option<Outline> = None;
        for shape in shapes {
            let own = if whole.is_lines || is_filled(shape.node) {
                artist.silhouette(shape.node).into_iter().collect()
            } else {
                artist.borders(shape.node)
            };
            for outline in own {
                let there = outline.with_transform(&shape.way.matrix());
                if is_joined {
                    joined = Some(match joined {
                        Some(joined) => joined.op(&there, PathOp::Union)?,
                        None => there,
                    });
                } else {
                    whole.is_odd |= there.fill_type() == PathFillType::EvenOdd;
                    whole.curve.strands.extend(Curve::from(&there).strands);
                }
            }
        }
        if let Some(outline) = joined {
            whole.is_odd = outline.fill_type() == PathFillType::EvenOdd;
            whole.curve = Curve::from(&outline);
        }
        Some(whole)
    }
}

/// The keys of a path that goes like this.
fn path_keys(curve: &Curve, is_odd: bool) -> JsonMap {
    let bounds = curve.bounds().unwrap_or_default();
    let own = curve.map(|(x, y)| (x - bounds.x, y - bounds.y));
    let mut keys = JsonMap::from_iter([
        ("type".to_owned(), json!("path")),
        ("d".to_owned(), json!(own.svg())),
        ("w".to_owned(), neat(bounds.w)),
        ("h".to_owned(), neat(bounds.h)),
    ]);
    if is_odd {
        keys.insert("rule".into(), json!("evenodd"));
    }
    keys
}

/// What a layer is and says.
fn says(draft: &Draft, path: &Path) -> Result<(Kind, JsonMap), EditError> {
    let part = draft.part(path)?;
    Ok((part.layer.kind.clone(), part.layer.to_json()))
}

/// What a path made of several shapes looks like: like the topmost of them.
fn look_of(draft: &Draft, shapes: &[Placed<'_>], is_lines: bool) -> Result<JsonMap, EditError> {
    let mut look = JsonMap::new();
    let Some(top) = shapes.last() else {
        return Ok(look);
    };
    let (kind, layer) = says(draft, &top.node.path)?;
    let mut keep = |name: &str| {
        look.extend(layer.get(name).map(|own| (name.to_owned(), own.clone())));
    };
    keep("effects");
    if is_lines || is_filled(top.node) {
        keep("stroke");
        look.extend(fill_of(&kind, &layer).map(|fill| ("fill".to_owned(), fill)));
    } else if let Some(border) = borders_of(&layer).first() {
        // Its border is a part of the shape now.
        look.insert("fill".into(), paint_of(border));
    }
    Ok(look)
}

/// Makes one path of a layer and everything in it.
fn melt(draft: &mut Draft, views: &Views, page: Id, path: &Path) -> Result<(), EditError> {
    let view = views.of(draft.doc());
    let Some(part) = Part::new(&view, page, path) else {
        return Ok(());
    };
    let node = part.node();
    let own = Placed {
        node,
        way: Affine::HERE,
        parent: None,
    };
    let mut all = Vec::new();
    shapes(own, &mut all);
    let whole = view.studio().draw(|artist| Whole::new(artist, &all));
    let Some(whole) = whole else {
        let what = "These shapes are too tangled to make one path of them";
        return Err(EditError::new(Why::Value, what));
    };
    let Some(bounds) = whole.curve.bounds() else {
        let what = format!("There is nothing to see in {}", draft.called(path));
        return Err(EditError::new(Why::Value, what));
    };
    let Shape::Group { combine } = &node.shape else {
        // Words and icons are black when they don't say otherwise.
        let (kind, layer) = says(draft, path)?;
        let fill = fill_of(&kind, &layer);
        settle(draft, &part, &whole.curve, whole.is_odd)?;
        let look = fill.map(|fill| ("fill".to_owned(), fill));
        return draft.update(path, &look.into_iter().collect());
    };
    let mut keys = path_keys(&whole.curve, whole.is_odd);
    if combine.is_none() {
        // What is done to the group as a whole still is.
        let (_, layer) = says(draft, path)?;
        let look = look_of(draft, &all, whole.is_lines)?.into_iter();
        keys.extend(look.filter(|(key, _)| !layer.contains_key(key)));
    }
    for child in draft.doc().children(path).to_vec() {
        draft.remove(&child.into(), Users::Detach)?;
    }
    draft.update(path, &keys)?;
    // It is a layer of another kind now, which is placed in another way.
    let to = around(node, &bounds);
    match Part::new(&views.of(draft.doc()), page, path) {
        Some(part) => part.put(draft, &to, (true, true)),
        None => Ok(()),
    }
}

/// Gives a layer only this border, and says how its shape goes then. `None`
/// when it can't be seen.
fn border_of(
    draft: &mut Draft,
    views: &Views,
    page: Id,
    path: &Path,
    border: &Json,
) -> Result<Option<(Part, Curve, bool)>, EditError> {
    let keys = JsonMap::from_iter([("stroke".to_owned(), border.clone())]);
    draft.update(path, &keys)?;
    let view = views.of(draft.doc());
    let Some(part) = Part::new(&view, page, path) else {
        return Ok(None);
    };
    let node = part.node();
    let outline = view.studio().draw(|artist| artist.borders(node).pop());
    Ok(outline.map(|outline| {
        let is_odd = outline.fill_type() == PathFillType::EvenOdd;
        (part, Curve::from(&outline), is_odd)
    }))
}

/// Makes paths of the borders of a layer, and gives those that show them. A
/// layer that is nothing but one border becomes such a path itself.
fn free_borders(
    draft: &mut Draft,
    views: &Views,
    page: Id,
    path: &Path,
) -> Result<Vec<Path>, EditError> {
    let (kind, layer) = says(draft, path)?;
    let borders = borders_of(&layer);
    let is_alone = borders.len() == 1 && fill_of(&kind, &layer).is_none();
    let mut bare = JsonMap::from_iter([("stroke".to_owned(), Json::Null)]);
    let mut made: Vec<Path> = Vec::new();
    for border in &borders {
        // One at a time, so that it is clear which shape is whose.
        let found = border_of(draft, views, page, path, border)?;
        let Some((part, curve, is_odd)) = found else {
            continue;
        };
        let paint = ("fill".to_owned(), paint_of(border));
        if is_alone {
            settle(draft, &part, &curve, is_odd)?;
            let rule = if is_odd { "evenodd".into() } else { Json::Null };
            bare.extend([paint, ("rule".to_owned(), rule)]);
            made.push(path.clone());
            break;
        }
        let to = around(part.node(), &curve.bounds().unwrap_or_default());
        let mut keys = path_keys(&curve, is_odd);
        keys.extend([
            paint,
            (
                "name".to_owned(),
                json!(format!("{} border", part.node().name)),
            ),
            ("x".to_owned(), neat(to.x)),
            ("y".to_owned(), neat(to.y)),
        ]);
        if part.flows {
            keys.insert("place".into(), json!("free"));
        }
        for name in ["rotate", "flip", "opacity", "blend"] {
            keys.extend(layer.get(name).map(|own| (name.to_owned(), own.clone())));
        }
        let at = At::After(made.last().unwrap_or(path).last());
        let id = draft.insert_json(&part.parent, at, &Json::Object(keys))?;
        made.push(id.into());
    }
    draft.update(path, &bare)?;
    Ok(made)
}

impl Hand {
    /// Why these layers can't be paths, unless they can.
    fn why_no_paths(&self, parts: &[Part]) -> Option<String> {
        if let Some(node) = parts.iter().find_map(|part| odd_one(part.node())) {
            let called = self.called(std::slice::from_ref(&node.path));
            return Some(if node.mask {
                format!("{called} is a mask, and a path can't have one")
            } else {
                format!("{called} can't be a path. Only shapes, words and icons can")
            });
        }
        let part = parts.iter().find(|part| part.path.as_id().is_none())?;
        let called = self.called(std::slice::from_ref(&part.path));
        Some(format!(
            "{called} is part of a component. Change the component, or detach this use of it"
        ))
    }

    /// Whether every one of them can be a path.
    pub(super) fn has_no_odd_one(&self, parts: &[Part]) -> bool {
        self.why_no_paths(parts).is_none()
    }

    /// What is selected and has a border.
    pub(super) fn bordered(&self) -> Vec<Part> {
        let mut parts = self.parts();
        parts.retain(|part| !part.node().borders.is_empty());
        parts
    }

    /// Makes one path of everything that is selected.
    pub(super) fn flatten(&mut self) {
        let parts = self.parts();
        if let Some(why) = self.why_no_paths(&parts) {
            self.cannot(why);
            return;
        }
        if parts.is_empty() {
            return;
        }
        let what = format!("Flattened {}", self.called(&self.outer()));
        let page = self.page;
        if let [only] = &parts[..] {
            self.change(what, |draft, views| melt(draft, views, page, &only.path));
            return;
        }
        let group = JsonMap::from_iter([("type".to_owned(), json!("group"))]);
        self.wrap(what, &group, |draft, views, path| {
            melt(draft, views, page, path)
        });
    }

    /// Makes shapes of the borders of what is selected.
    pub(super) fn outline_borders(&mut self) {
        let parts = self.bordered();
        if parts.is_empty() {
            self.cannot("Select layers that have a border");
            return;
        }
        if let Some(why) = self.why_no_paths(&parts) {
            self.cannot(why);
            return;
        }
        let paths: Vec<Path> = parts.into_iter().map(|part| part.path).collect();
        let what = format!("Outlined the border of {}", self.called(&paths));
        let page = self.page;
        let mut made = Vec::new();
        let is_done = self.change(what, |draft, views| {
            for path in &paths {
                made.extend(free_borders(draft, views, page, path)?);
            }
            Ok(())
        });
        if is_done {
            self.picked = made;
        }
    }
}

#[cfg(test)]
#[path = "flat_tests.rs"]
mod tests;
