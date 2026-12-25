//
//  Zoba
//  camera.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Takes pictures of a design for agents to look at.

use std::{sync::Arc, time::Duration};

use serde_json::{Value as Json, json};
use zoba_doc::{Document, Draft, Rect, VarTable};
use zoba_draw::{Format, encode};
use zoba_file::{Color, Id, JsonMap, Path, Theme};
use zoba_view::{Behind, Subject, Taken, View, Views, Wish};

use crate::{
    Reply,
    args::{Answer, Args, short},
    desk::Surroundings,
};

/// The most pixels a side of a picture has, by what it is for. An agent sees
/// a picture this big as it is, and a bigger one costs it more attention than
/// it gives back.
const SIZES: [(&str, u32); 3] = [("overview", 700), ("normal", 1_200), ("detail", 2_000)];

/// The most pictures one call gives.
const MOST: usize = 10;

/// How long to wait for fonts that are being downloaded. After that the
/// picture shows other ones.
const PATIENCE: Duration = Duration::from_secs(8);

/// How long to wait for web pages that aren't open yet.
pub(crate) const TO_COME: Duration = Duration::from_secs(12);

/// A PNG that takes more than this is sent as a JPEG. Programs refuse
/// pictures that are too heavy.
const HEAVY: usize = 1_500_000;

/// A design to take pictures of.
#[derive(Clone, Copy)]
pub(crate) struct Camera<'a> {
    pub views: &'a Views,
    pub doc: &'a Document,
    pub around: &'a Surroundings,
    /// The page to show when nobody says what.
    pub page: Id,
}

/// The pictures somebody asked for.
#[derive(Debug)]
pub(crate) struct Ask {
    wish: Wish,
    /// Behind it, when that is a variable or a colour.
    background: Option<String>,
    area: Option<Rect>,
    is_alone: bool,
    is_together: bool,
    theme: Option<Json>,
}

impl Ask {
    pub fn read(args: &mut Args) -> Answer<Self> {
        let size = args.take(&["size", "mode", "detail", "max", "maxSize"]);
        let most = match &size {
            None => SIZES[1].1,
            Some(Json::String(word)) => SIZES
                .iter()
                .find(|(name, _)| name == word)
                .map(|(_, most)| *most)
                .or_else(|| word.trim().parse().ok())
                .ok_or_else(|| {
                    format!("`size` is \"overview\", \"detail\" or pixels, not \"{word}\"")
                })?,
            Some(Json::Bool(true)) => SIZES[2].1,
            Some(other) => other
                .as_f64()
                .filter(|pixels| *pixels >= 16.0)
                .map(whole)
                .ok_or_else(|| {
                    format!(
                        "`size` is \"overview\", \"detail\" or pixels, not {}",
                        short(other)
                    )
                })?,
        };
        let scale = args.number(&["scale", "zoom"])?;
        if scale.is_some_and(|scale| scale <= 0.0) {
            return Err("`scale` has to be above zero".to_owned());
        }
        let margin = args.number(&["margin", "padding"])?.unwrap_or(0.0);
        let area = args.map(&["area", "clip", "region"])?;
        #[expect(clippy::cast_possible_truncation, reason = "nobody needs more digits")]
        let wish = Wish {
            scale: scale.map(|scale| scale as f32),
            // Somebody who says how big wants it that big.
            most: if scale.is_some() && size.is_none() {
                8_000
            } else {
                most.min(8_000)
            },
            margin: margin.clamp(0.0, 2_000.0),
            with_shadows: args.flag(&["shadows"])?.unwrap_or(false),
            ..Wish::default()
        };
        Ok(Self {
            wish,
            background: args.text(&["background", "behind"])?,
            area: area.map(|area| read_area(&area)).transpose()?,
            is_alone: args.flag(&["alone", "isolated"])?.unwrap_or(false),
            is_together: args.flag(&["together"])?.unwrap_or(false),
            theme: args.take_whole(&["theme"]),
        })
    }
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "clamped to what fits"
)]
fn whole(pixels: f64) -> u32 {
    pixels.clamp(16.0, 100_000.0).round() as u32
}

fn read_area(map: &JsonMap) -> Answer<Rect> {
    let mut args = Args::new(map.clone());
    let mut side = |names: &[&str]| args.number(names);
    let (x, y) = (side(&["x"])?.unwrap_or(0.0), side(&["y"])?.unwrap_or(0.0));
    let (w, h) = (side(&["w", "width"])?, side(&["h", "height"])?);
    match (w, h) {
        (Some(w), Some(h)) if w > 0.0 && h > 0.0 => Ok(Rect::new(x, y, w, h)),
        _ => Err("`area` takes {x, y, w, h}, in units".to_owned()),
    }
}

/// A colour by its name or numbers, or a variable's.
fn color(doc: &Document, wanted: &str) -> Answer<Color> {
    let name = wanted.trim();
    let table = VarTable::new(doc);
    let found = match name.strip_prefix('$') {
        Some(name) => table.color(
            &zoba_file::Bind::Var(name.into()),
            &table.theme(&Theme::default()),
        ),
        None => name.parse().ok(),
    };
    found.ok_or_else(|| format!("`{wanted}` isn't a colour"))
}

impl Camera<'_> {
    /// Takes the pictures, and puts them in a reply with what they show.
    pub fn take(&self, targets: &[Path], ask: &Ask, reply: &mut Reply) -> Answer<()> {
        let mut wish = ask.wish;
        if let Some(name) = &ask.background {
            wish.behind = match name.trim() {
                "none" | "transparent" => Behind::Nothing,
                name => Behind::Color(color(self.doc, name)?),
            };
        }
        let view = self.settled(targets, ask.theme.as_ref())?;
        let subjects = self.subjects(&view, targets, ask)?;
        if subjects.len() > MOST {
            return Err(format!(
                "that is {} pictures, and {MOST} is the most at a time. Give fewer, or set \
                 `together` to have them all in one",
                subjects.len()
            ));
        }
        let missing = self.around.ready(&view, &self.tops(targets), TO_COME);
        reply.list("These web pages aren't there:", missing);
        for (subject, name) in subjects {
            let taken = view.picture(&subject, &wish, &self.around.look());
            let taken = taken.map_err(|error| error.to_string())?;
            let (data, mime) = packed(&taken, wish.behind == Behind::Nothing)?;
            reply.say(&format!("{name}: {}", said(&taken)));
            if let Subject::Page(page) = subject
                && taken.scale < 0.2
            {
                let count = view.doc().children(&page.into()).len();
                reply.say(&format!(
                    "The {count} layers on the page are small here. Give some of them to see more."
                ));
            }
            let side = |side: i32| u32::try_from(side).unwrap_or_default();
            let size = (side(taken.image.width()), side(taken.image.height()));
            reply.picture(data, mime, size);
        }
        Ok(())
    }

    /// The layers on pages that somebody asks about. Without any it is all of
    /// a page.
    pub fn tops(&self, targets: &[Path]) -> Vec<Id> {
        let all = |page: Id| self.doc.children(&page.into()).to_vec();
        if targets.is_empty() {
            return all(self.page);
        }
        let tops = targets
            .iter()
            .flat_map(|path| match self.doc.page(path.first()) {
                Some(page) => all(page.id),
                None => self.doc.top_of(path.first()).into_iter().collect(),
            });
        tops.collect()
    }

    /// The design with these layers laid out in the fonts they ask for. A
    /// theme is one to see them in, which changes nothing about the design.
    pub fn settled(&self, targets: &[Path], theme: Option<&Json>) -> Answer<Arc<View>> {
        let tops = self.tops(targets);
        let Some(theme) = theme else {
            return Ok(self.views.settled(self.doc, &tops, PATIENCE));
        };
        let mut draft = Draft::new(self.doc);
        for top in &tops {
            let mut theme = theme.clone();
            // The other axes stay as they are.
            let own = self.doc.layer(*top).and_then(|layer| layer.theme());
            if let (Json::Object(theme), Some(own)) = (&mut theme, own) {
                for (axis, value) in &own.0 {
                    let axis = theme.entry(axis.to_string());
                    axis.or_insert_with(|| json!(value.to_string()));
                }
            }
            let keys = JsonMap::from_iter([("theme".to_owned(), theme)]);
            draft
                .update(&(*top).into(), &keys)
                .map_err(|error| error.to_string())?;
            let made = draft.doc().layer(*top).and_then(|layer| layer.theme());
            if let Some(trouble) = made.and_then(|theme| draft.theme_trouble(theme)) {
                return Err(trouble);
            }
        }
        // Nobody else looks at it like this.
        let doc = draft.finish().0;
        Ok(self.views.branch().settled(&doc, &tops, PATIENCE))
    }

    /// What each picture shows, and what to call it.
    fn subjects(&self, view: &View, targets: &[Path], ask: &Ask) -> Answer<Vec<(Subject, String)>> {
        let doc = view.doc();
        let page = |id: Id| (Subject::Page(id), doc.called(&id.into()));
        let layers = |paths: Vec<Path>| {
            if ask.is_alone {
                Subject::Alone(paths)
            } else {
                Subject::InPlace(paths)
            }
        };
        if let Some(area) = ask.area {
            let [target] = targets else {
                return Err(match targets {
                    [] => "`area` is a part of a layer or page, so give that too".to_owned(),
                    _ => "`area` is a part of one layer or page, not of several".to_owned(),
                });
            };
            let name = format!("Part of {}", doc.called(target));
            if let Some(page) = doc.page(target.first()) {
                return Ok(vec![(Subject::Area(page.id, area), name)]);
            }
            let around = view
                .holder(target)
                .and_then(|laid| laid.find(target).map(|placed| placed.bounds()))
                .ok_or_else(|| format!("{} is hidden", doc.called(target)))?;
            let page = doc.page_of(target.first()).unwrap_or(self.page);
            let area = area.moved(around.x, around.y);
            return Ok(vec![(Subject::Area(page, area), name)]);
        }
        if targets.is_empty() {
            return Ok(vec![page(self.page)]);
        }
        if ask.is_together && targets.len() > 1 {
            let is_page = |path: &Path| doc.page(path.first()).is_some();
            if targets.iter().any(is_page) {
                return Err("pages can't be in one picture. Leave out `together`".to_owned());
            }
            let first = doc.page_of(targets[0].first());
            if targets
                .iter()
                .any(|path| doc.page_of(path.first()) != first)
            {
                return Err("layers on different pages can't be in one picture".to_owned());
            }
            let names: Vec<String> = targets.iter().map(|path| doc.called(path)).collect();
            return Ok(vec![(layers(targets.to_vec()), names.join(", "))]);
        }
        let each = targets.iter().map(|path| match doc.page(path.first()) {
            Some(own) => page(own.id),
            None => (layers(vec![path.clone()]), doc.called(path)),
        });
        Ok(each.collect())
    }
}

/// How big what a picture shows is, and how big it is shown.
fn said(taken: &Taken) -> String {
    let near = |value: f64| (value * 10.0).round() / 10.0 + 0.0;
    let area = &taken.area;
    format!(
        "{}×{} at {},{} on the page, {} pixels to a unit",
        near(area.w),
        near(area.h),
        near(area.x),
        near(area.y),
        (taken.scale * 100.0).round() / 100.0
    )
}

fn packed(taken: &Taken, is_see_through: bool) -> Answer<(Vec<u8>, &'static str)> {
    let png = encode(&taken.image, Format::Png).map_err(|error| error.to_string())?;
    if png.len() <= HEAVY {
        return Ok((png, "image/png"));
    }
    // A JPEG can't be see-through.
    let (format, mime) = if is_see_through {
        (Format::Webp(88), "image/webp")
    } else {
        (Format::Jpeg(88), "image/jpeg")
    };
    let data = encode(&taken.image, format).map_err(|error| error.to_string())?;
    Ok((data, mime))
}

#[cfg(test)]
#[path = "camera_tests.rs"]
mod tests;
