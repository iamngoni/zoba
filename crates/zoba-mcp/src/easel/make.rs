//
//  Zoba
//  make.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Makes what somebody wishes for, or gets it from where it is.

use std::fs;

use serde_json::{Value as Json, json};
use zoba_draw::Format;
use zoba_file::{Asset, JsonMap};
use zoba_image::{
    CantPaint, Care, ON_A_SHEET, Painter, Pixels, Task, Traced, Wanted, Ways, cut_out, grid,
    lighten, take_in, trace,
};

use super::{Easel, Kind, Order, Source, wish::bytes};
use crate::{Desk, args::Answer, desk::lock};

/// The most bytes of a picture somebody gives the address of.
const LARGE: u64 = 48 << 20;

/// How many pictures are tried when some can't be had.
const TRIES: usize = 4;

/// The most pixels the longest side of a picture gets.
const SIDE: f64 = 2_000.0;

/// How many pixels there are for each unit of the place a picture is for.
/// Screens have two, and fewer than that can't be told from it.
const DENSITY: f64 = 1.5;

/// How large one icon is painted.
const CELL: f64 = 400.0;

/// What was made.
#[derive(Clone, Debug)]
pub(super) enum Made {
    /// A picture, and what to say about it.
    Picture { asset: Asset, about: Option<String> },
    /// Shapes for each place. A place without any has none.
    Shapes(Vec<Option<Shapes>>),
}

/// A drawing.
#[derive(Clone, Debug)]
pub(super) enum Shapes {
    /// The outlines of a picture, and how much room they are to be given. All
    /// icons of a set get the same, so that their lines are equally thick.
    Traced(Box<Traced>, (f64, f64)),
    /// What an SVG has.
    Svg(Vec<u8>),
}

impl Easel {
    pub(super) fn make(&self, desk: &Desk, number: u64, order: &Order) -> Answer<Made> {
        let wish = &order.wish;
        let shape = order.stand_ins.first().and_then(|(_, shape)| *shape);
        let paint = |task: &Task| self.paint(desk, order, task, shape);
        match &wish.kind {
            Kind::Photo(words) => self.found(number, order, Wanted::Photo, words),
            Kind::Art(words) => self.found(number, order, Wanted::Art, words),
            Kind::Is(of) => {
                let extra = match of {
                    Source::Is(asset) => asset.extra.clone(),
                    Source::At(address) => {
                        let credit = json!({"page": **address});
                        Some(JsonMap::from_iter([("credit".to_owned(), credit)]).into())
                    }
                };
                let asset = picture(self.file(order, of)?, order)?;
                Ok(Made::Picture {
                    asset: Asset { extra, ..asset },
                    about: None,
                })
            }
            Kind::New(shows) => {
                let task = Task::Picture {
                    shows: shows.clone(),
                    is_clear: wish.is_cut,
                };
                painted(&paint(&task)?, order)
            }
            Kind::Background { of, shows } => {
                let task = Task::Background {
                    picture: self.raster(order, of)?,
                    shows: shows.clone(),
                };
                painted(&paint(&task)?, order)
            }
            Kind::Change { of, how } => {
                let task = Task::Change {
                    picture: self.raster(order, of)?,
                    how: how.clone(),
                };
                painted(&paint(&task)?, order)
            }
            Kind::Drawing(shows) => {
                let task = Task::Drawing {
                    shows: shows.clone(),
                    colors: colors(order),
                    on: on(order),
                };
                let drawn = drawn(&paint(&task)?, order).trimmed();
                let drawn = drawn.ok_or("the picture that was painted is empty")?;
                let room = size(&drawn);
                Ok(Made::Shapes(vec![Some(Shapes::Traced(drawn.into(), room))]))
            }
            Kind::Icons { show, style } => self.icons(desk, order, show, style),
            Kind::Trace(of) => {
                let file = self.file(order, of)?;
                if is_svg(&file) {
                    return Ok(Made::Shapes(vec![Some(Shapes::Svg(file))]));
                }
                let pixels = Pixels::read(&file).map_err(|error| error.to_string())?;
                let care = Care {
                    colors: None,
                    without_ground: wish.is_cut,
                };
                let tints: Vec<_> = tints(order).collect();
                let traced = trace(&pixels.within(2_000), care).dyed(&tints);
                let traced = if wish.is_cut {
                    traced.trimmed().ok_or("nothing stands out in it")?
                } else {
                    traced
                };
                let room = size(&traced);
                Ok(Made::Shapes(vec![Some(Shapes::Traced(
                    traced.into(),
                    room,
                ))]))
            }
        }
    }

    /// A photo or a work of art that somebody made.
    fn found(&self, number: u64, order: &Order, wanted: Wanted, words: &str) -> Answer<Made> {
        let all = self.search(wanted, words)?;
        let mut tried = Vec::new();
        let mut why = String::new();
        while tried.len() < TRIES {
            let chosen = match order.wish.pick {
                Some(_) if !tried.is_empty() => None,
                Some(pick) => Some(
                    all.get(pick - 1)
                        .ok_or_else(|| format!("there are only {} for \"{words}\"", all.len()))?,
                ),
                None => self.choose(number, order, &all, &tried),
            };
            let Some(seen) = chosen else { break };
            let found = &seen.found;
            tried.push(found.page.clone());
            let (w, h) = found.size;
            let shape = order.stand_ins.first().and_then(|(_, shape)| *shape);
            let side = needed((f64::from(w), f64::from(h)), shape);
            let width = side * f64::from(w) / f64::from(w.max(h).max(1));
            #[expect(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "at most 2,000"
            )]
            let file = found.picture(&*self.0.supplies.net, width.ceil() as u32);
            let made = file
                .map_err(|error| error.to_string())
                .and_then(|file| picture(file, order));
            match made {
                Ok(asset) => {
                    let credit = JsonMap::from_iter([("credit".to_owned(), found.json())]);
                    let ask = if found.needs_credit {
                        ". Whoever shows it has to name its maker"
                    } else {
                        ""
                    };
                    return Ok(Made::Picture {
                        asset: Asset {
                            extra: Some(credit.into()),
                            ..asset
                        },
                        about: Some(format!("{}{ask}", found.credit())),
                    });
                }
                Err(error) => why = error,
            }
        }
        Err(why)
    }

    fn icons(&self, desk: &Desk, order: &Order, show: &[String], style: &str) -> Answer<Made> {
        let mut all: Vec<Option<Traced>> = Vec::new();
        let mut first = None;
        for sheet in show.chunks(ON_A_SHEET) {
            let task = Task::Icons {
                show: sheet.to_vec(),
                style: style.to_owned(),
                colors: colors(order),
                on: on(order),
                after: first.clone(),
            };
            let (across, down) = grid(sheet.len());
            #[expect(clippy::cast_precision_loss, reason = "at most 3")]
            let shape = (across as f64 * CELL, down as f64 * CELL);
            let pixels = self.paint(desk, order, &task, Some(shape))?;
            let mut cells = drawn(&pixels, order).cells(across, down);
            cells.truncate(sheet.len());
            all.extend(cells);
            if first.is_none() {
                first = pixels.file(Format::Png).ok();
            }
        }
        let sides = all.iter().flatten().map(|own| own.width.max(own.height));
        #[expect(clippy::cast_precision_loss, reason = "the side of a picture")]
        let side = sides.max().unwrap_or(1) as f64;
        let all = all.into_iter();
        let all = all.map(|own| own.map(|own| Shapes::Traced(own.into(), (side, side))));
        Ok(Made::Shapes(all.collect()))
    }

    /// The file of a picture to start from.
    fn file(&self, order: &Order, of: &Source) -> Answer<Vec<u8>> {
        match of {
            Source::Is(asset) => {
                let path = order.design.path();
                bytes(asset, path.parent())
            }
            Source::At(address) => {
                let file = self.0.supplies.near.get(address, LARGE);
                file.map_err(|error| error.to_string())
            }
        }
    }

    /// The same for somebody who can't read drawings.
    fn raster(&self, order: &Order, of: &Source) -> Answer<Vec<u8>> {
        let file = self.file(order, of)?;
        if is_svg(&file) {
            return Err("it is an SVG, whose shapes can be changed one by one. \
                        `svg(…)` or {trace: …} makes layers of it"
                .to_owned());
        }
        let file = take_in(file).map_err(|error| error.to_string())?;
        // More than this is of no use to a painter.
        Ok(lighten(file, 2_000))
    }

    fn paint(
        &self,
        desk: &Desk,
        order: &Order,
        task: &Task,
        shape: Option<(f64, f64)>,
    ) -> Answer<Pixels> {
        let ways = self.ways();
        let wanted = order.wish.painter;
        let painter = wanted.unwrap_or_else(|| chosen(desk));
        let other = painter.other();
        let painter = match (ways.has(painter), ways.has(other)) {
            (true, _) => painter,
            (false, true) if wanted.is_none() => other,
            (false, true) => {
                return Err(format!(
                    "{} isn't installed here, and {} is",
                    painter.title(),
                    other.title()
                ));
            }
            (false, false) => {
                return Err(format!(
                    "{}. {{photo: …}} and {{art: …}} find pictures without them",
                    CantPaint::Nobody
                ));
            }
        };
        let painted = ways.paint(painter, task, shape, &self.0.is_stopping);
        painted.map_err(|error| {
            let other = painter.other();
            if ways.has(other) {
                let name = other.title();
                let word = name.to_lowercase();
                format!("{error}. {name} is here too: {{painter: \"{word}\"}}")
            } else {
                error.to_string()
            }
        })
    }

    /// Where the programs of the user are.
    fn ways(&self) -> Ways {
        if let Some(ways) = lock(&self.0.state).ways.clone() {
            return ways;
        }
        let ways = (self.0.supplies.ways)();
        // One that is missing may be installed any time.
        if Painter::ALL.iter().any(|painter| ways.has(*painter)) {
            lock(&self.0.state).ways = Some(ways.clone());
        }
        ways
    }
}

/// Who the user wants to make pictures.
fn chosen(desk: &Desk) -> Painter {
    let path = desk.engine().places().data.join("settings.json");
    let settings = fs::read_to_string(path).unwrap_or_default();
    let settings: Json = serde_json::from_str(&settings).unwrap_or_default();
    serde_json::from_value(settings["painter"].clone()).unwrap_or_default()
}

fn is_svg(file: &[u8]) -> bool {
    String::from_utf8_lossy(&file[..file.len().min(1_000)]).contains("<svg")
}

/// How many pixels the longest side of a picture needs to cover a place.
fn needed((w, h): (f64, f64), shape: Option<(f64, f64)>) -> f64 {
    let Some((across, down)) = shape else {
        return SIDE;
    };
    let by = (across / w.max(1.0)).max(down / h.max(1.0));
    (w.max(h) * by * DENSITY).clamp(400.0, SIDE)
}

/// A picture for a design, from any file.
fn picture(file: Vec<u8>, order: &Order) -> Answer<Asset> {
    let wrong = |error: &dyn std::fmt::Display| error.to_string();
    let mut file = take_in(file).map_err(|error| wrong(&error))?;
    if order.wish.is_cut {
        if is_svg(&file) {
            return Err(
                "it is an SVG, which has no background to remove but its own shapes. \
                        `svg(…)` makes layers of it"
                    .to_owned(),
            );
        }
        let pixels = Pixels::read(&file).map_err(|error| wrong(&error))?;
        let cut = cut_out(&pixels, order.wish.holes).map_err(|error| wrong(&error))?;
        file = cut.file(Format::Png).map_err(|error| wrong(&error))?;
    }
    kept(file, order)
}

fn kept(file: Vec<u8>, order: &Order) -> Answer<Asset> {
    let name = order.wish.name(0);
    let asset = |file: Vec<u8>| {
        // Without a kind, so that a dot in the name isn't one.
        let name = format!("{}.", name.replace('.', " "));
        Asset::from_picture(&name, file).map_err(|error| error.to_string())
    };
    if is_svg(&file) {
        return asset(file);
    }
    let shape = order.stand_ins.first().and_then(|(_, shape)| *shape);
    let whole = asset(file.clone())?;
    let (w, h) = whole.size.unwrap_or((1, 1));
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "at most 2,000"
    )]
    let side = needed((f64::from(w), f64::from(h)), shape).ceil() as usize;
    let light = lighten(file, side);
    asset(light)
}

/// What a painter made, for a design.
fn painted(pixels: &Pixels, order: &Order) -> Answer<Made> {
    let cut;
    let mut pixels = pixels;
    // Not everybody can make one that is see-through.
    if order.wish.is_cut && !pixels.is_see_through() {
        cut = cut_out(pixels, order.wish.holes).map_err(|error| error.to_string())?;
        pixels = &cut;
    }
    let file = pixels.file(Format::Png);
    let file = file.map_err(|error| error.to_string())?;
    // Whoever made the picture it comes from still has a part in it.
    let source = order.wish.source();
    let asset = Asset {
        extra: source.and_then(|own| own.extra.clone()),
        ..kept(file, order)?
    };
    Ok(Made::Picture { asset, about: None })
}

/// The shapes of something that was painted to become shapes.
fn drawn(pixels: &Pixels, order: &Order) -> Traced {
    let care = Care {
        colors: None,
        without_ground: true,
    };
    let tints: Vec<_> = tints(order).collect();
    trace(pixels, care).dyed(&tints)
}

fn tints(order: &Order) -> impl Iterator<Item = [u8; 4]> {
    let colors = order.wish.colors.iter().map(|tint| tint.color);
    colors.map(|own| [own.r, own.g, own.b, own.a])
}

fn colors(order: &Order) -> Vec<String> {
    let colors = order.wish.colors.iter();
    colors.map(|tint| tint.color.to_string()).collect()
}

fn on(order: &Order) -> Vec<String> {
    order.on.iter().map(ToString::to_string).collect()
}

fn size(traced: &Traced) -> (f64, f64) {
    #[expect(clippy::cast_precision_loss, reason = "the sides of a picture")]
    let size = (traced.width as f64, traced.height as f64);
    size
}

#[cfg(test)]
#[path = "make_tests.rs"]
mod tests;
