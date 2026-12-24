//
//  Zoba
//  sizes.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Making layers larger and smaller from a snippet.
//!
//! A group has no size of its own. When a snippet gives it one, what is in it
//! is stretched, just as when somebody drags its corner in the window.

use serde_json::Value as Json;
use zoba_doc::VarTable;
use zoba_file::{Id, JsonMap, Key, Kind, Layer, Path, Size, Theme, Value};

use super::host::{Given, Hands, has_place, nothing_left, said};
use crate::args::{Answer, Args, short};

/// How far off a size can be before anybody would call it another one.
const NEAR: f64 = 0.5;

/// What a layer itself says about its width and height.
pub(super) type Said = [Option<Value>; 2];

/// A width and a height that a group was given.
type Wanted = (Option<f64>, Option<f64>);

/// A new group, and the size it came with.
#[derive(Debug)]
pub(super) struct Sized {
    id: Id,
    wanted: Wanted,
}

impl Hands<'_> {
    fn is_group(&self, path: &Path) -> bool {
        let layer = path.as_id().and_then(|id| self.draft.doc().layer(id));
        match layer.map(|layer| &layer.kind) {
            Some(Kind::Group) => true,
            // What a use looks like is up to its component.
            Some(Kind::Use) | None => {
                let part = self.draft.part(path);
                part.is_ok_and(|part| part.layer.kind == Kind::Group)
            }
            Some(_) => false,
        }
    }

    fn size_said(&self, path: &Path) -> Said {
        let part = self.draft.part(path).ok();
        [Key::W, Key::H].map(|key| part.as_ref()?.layer.get(key).cloned())
    }

    /// Takes a group's size away, which does nothing. Gives what it still says
    /// because its component does.
    fn clear_size(&mut self, path: &Path) -> Answer<Said> {
        for key in [Key::W, Key::H] {
            self.draft.set(path, key, None).map_err(said)?;
        }
        Ok(self.size_said(path))
    }

    /// The size a group was given since it said `before`, in numbers.
    fn wanted(&mut self, path: &Path, before: &Said) -> Answer<Wanted> {
        let now = self.size_said(path);
        let given = now.into_iter().zip(before).map(|(now, before)| {
            let Some(Value::Size(size)) = now.filter(|now| Some(now) != before.as_ref()) else {
                return Ok(None);
            };
            match size {
                Size::Is(length) => {
                    let table = VarTable::new(self.draft.doc());
                    Ok(table.number(&length, &table.theme(&Theme::default())))
                }
                Size::Hug => Ok(None),
                Size::Fill => Err(format!(
                    "{} is a group, which is as big as what is in it, so it can't fill anything. \
                     Use a frame for that",
                    self.draft.called(path)
                )),
            }
        });
        let given: Vec<Option<f64>> = given.collect::<Answer<_>>()?;
        self.clear_size(path)?;
        Ok((given[0], given[1]))
    }

    /// Changes a layer. When it is a group that gets another size that way,
    /// what is in it is stretched.
    pub(super) fn update_sized(&mut self, path: &Path, keys: &JsonMap) -> Answer<()> {
        if !self.is_group(path) {
            return self.draft.update(path, keys).map_err(said);
        }
        let before = self.clear_size(path)?;
        self.draft.update(path, keys).map_err(said)?;
        self.sized.retain(|sized| Path::from(sized.id) != *path);
        let wanted = self.wanted(path, &before)?;
        if has_place(keys) {
            self.stretch_new(path, wanted)
        } else {
            self.stretch(path, wanted)
        }
    }

    /// What a group says about its size. `None` for any other layer.
    pub(super) fn group_size(&self, path: &Path) -> Option<Said> {
        self.is_group(path).then(|| self.size_said(path))
    }

    /// Stretches a copy to the size it was given, unless that is what the
    /// original said `before`.
    pub(super) fn stretch_copy(&mut self, path: &Path, before: &Said) -> Answer<()> {
        let wanted = self.wanted(path, before)?;
        self.stretch_new(path, wanted)
    }

    /// Stretches a group that was given its place too. What it says about that
    /// holds, instead of where its corner was.
    fn stretch_new(&mut self, path: &Path, wanted: Wanted) -> Answer<()> {
        let place = {
            let part = self.draft.part(path).map_err(said)?;
            [Key::X, Key::Y].map(|key| (key, part.layer.get(key).cloned()))
        };
        self.stretch(path, wanted)?;
        for (key, value) in place {
            self.draft.set(path, key, value).map_err(said)?;
        }
        Ok(())
    }

    fn stretch(&mut self, path: &Path, wanted: Wanted) -> Answer<()> {
        if wanted == (None, None) {
            return Ok(());
        }
        let stretched = self.views.stretch(&mut self.draft, path, wanted);
        stretched.map_err(said)
    }

    /// Looks for groups with a size in a layer that was put in just now. A use
    /// of one gets that size. For others it only says what they should come to,
    /// which [`Self::check_sizes`] looks at in the end.
    pub(super) fn size_new(&mut self, id: Id) -> Answer<()> {
        let doc = self.draft.doc();
        let mut found: Vec<(Id, bool)> = Vec::new();
        let mut look = |layer: &Layer| {
            let says = layer.get(Key::W).is_some() || layer.get(Key::H).is_some();
            if says && matches!(layer.kind, Kind::Group | Kind::Use) {
                found.push((layer.id, layer.kind == Kind::Use));
            }
        };
        if let Some(layer) = doc.layer(id) {
            look(layer);
        }
        doc.walk_in(id, &mut |layer, _| {
            look(layer);
            true
        });
        for (id, is_use) in found {
            let path = Path::from(id);
            if !self.is_group(&path) {
                continue;
            }
            let wanted = self.wanted(&path, &[None, None])?;
            if is_use {
                self.stretch_new(&path, wanted)?;
            } else if wanted != (None, None) {
                self.sized.push(Sized { id, wanted });
            }
        }
        Ok(())
    }

    /// Tells about groups that came out another size than they were given.
    pub(super) fn check_sizes(&mut self) {
        for Sized { id, wanted } in std::mem::take(&mut self.sized) {
            let path = Path::from(id);
            let Some((w, h)) = self.size_of(&path) else {
                continue;
            };
            let is_off = |wanted: Option<f64>, now: f64| {
                wanted.is_some_and(|wanted| (wanted - now).abs() > NEAR)
            };
            if is_off(wanted.0, w) || is_off(wanted.1, h) {
                let round = |length: f64| (length * 100.0).round() / 100.0;
                self.draft.warn(format!(
                    "{} is {} × {}, not the size it was given: a group is as big as what is in \
                     it. `update` with `w` and `h` stretches it, `scale` makes all of it larger \
                     or smaller, and a frame has a size of its own",
                    self.draft.called(&path),
                    round(w),
                    round(h),
                ));
            }
        }
    }

    /// How big a layer is before it is turned. `None` when it is hidden.
    fn size_of(&self, path: &Path) -> Option<(f64, f64)> {
        let laid = self.views.of(self.draft.doc()).holder(path)?;
        let rect = laid.find(path)?.node.rect;
        Some((rect.w, rect.h))
    }

    /// `scale(mark, 0.5)` or `scale(mark, {w: 64})`.
    pub(super) fn scale(&mut self, mut given: Given) -> Answer<Json> {
        let path = self.find(&given.text("the layer to scale")?)?;
        let by = match given.any() {
            Json::Object(map) => {
                let mut args = Args::new(map);
                let w = args.number(&["w", "width"])?;
                let h = args.number(&["h", "height"])?;
                nothing_left(&args, "scale", "a number, {w: 64} or {h: 64}")?;
                self.scale_to(&path, (w, h))?
            }
            other => other.as_f64().ok_or_else(|| {
                format!(
                    "scale takes how many times as large, such as 0.5, or a size to come to, such \
                     as {{w: 64}}, not {}",
                    short(&other)
                )
            })?,
        };
        let scaled = self.views.scale(&mut self.draft, &path, by);
        scaled.map_err(said)?;
        Ok(Json::Null)
    }

    /// How many times as large something has to be to come to a size. With
    /// both sides given, it fits in.
    fn scale_to(&self, path: &Path, (w, h): Wanted) -> Answer<f64> {
        let called = || self.draft.called(path);
        let now = self.size_of(path);
        let now = now.ok_or_else(|| format!("{} is hidden, so it has no size", called()))?;
        let sides = [(w, now.0), (h, now.1)].into_iter();
        let by = sides.filter_map(|(wanted, now)| wanted.map(|wanted| wanted / now));
        let by = by.reduce(f64::min);
        by.filter(|by| by.is_finite()).ok_or_else(|| {
            format!(
                "{} is {} × {}, and scale takes a width or a height to come to, such as {{w: 64}}",
                called(),
                now.0,
                now.1
            )
        })
    }
}

#[cfg(test)]
#[path = "sizes_tests.rs"]
mod tests;
