//
//  Zoba
//  look.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What can be seen on a page.

use base64::{Engine as _, prelude::BASE64_STANDARD as BASE64};
use image::{
    ImageFormat, RgbaImage,
    codecs::png::{CompressionType, FilterType, PngEncoder},
};
use serde_json::{Value as Json, json};

use super::{Page, SOON};
use crate::CantBrowse;

/// The most pixels a side of a picture has. Beyond that a browser draws
/// nothing.
const MOST: f64 = 16_000.0;

/// A part of a page, in its own units.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Area {
    /// The left side.
    pub x: f64,
    /// The top.
    pub y: f64,
    /// How wide it is.
    pub w: f64,
    /// How high it is.
    pub h: f64,
}

/// What a picture of a page shows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Part<'a> {
    /// What is on the screen.
    Seen,
    /// All of it, from top to bottom.
    All,
    /// Something on it, by a selector or by its words.
    Of(&'a str),
    /// A part of the whole page.
    Area(Area),
}

/// A picture of a page.
#[derive(Clone, PartialEq)]
pub struct Picture {
    /// Its file, a PNG.
    pub file: Vec<u8>,
    /// Which part of the page it shows.
    pub area: Area,
}

impl std::fmt::Debug for Picture {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Picture")
            .field("bytes", &self.file.len())
            .field("area", &self.area)
            .finish()
    }
}

/// A file that the browser sends as text.
pub(super) fn decoded(text: &str) -> Option<Vec<u8>> {
    BASE64.decode(text).ok()
}

/// How a picture of an area is taken.
#[derive(Clone, Copy, Debug)]
struct Take {
    /// How much larger or smaller than on the screen it is.
    scale: f64,
    /// Whether it matters more how soon it is there than how small its file is.
    is_fast: bool,
    /// Whether what sticks to the window is only there once.
    is_posed: bool,
}

impl Take {
    fn of(self, area: &Area) -> Json {
        json!({
            "format": "png", "optimizeForSpeed": self.is_fast,
            "clip": {"x": area.x, "y": area.y, "width": area.w, "height": area.h,
                     "scale": self.scale},
        })
    }
}

impl Area {
    /// Whether all of another one is in it.
    fn holds(&self, other: &Self) -> bool {
        other.x >= self.x - 0.01
            && other.y >= self.y - 0.01
            && other.x + other.w <= self.x + self.w + 0.01
            && other.y + other.h <= self.y + self.h + 0.01
    }
}

/// What is on the screen, as the page tells it.
fn seen(own: &Json) -> Area {
    Area {
        x: side(&own[0]),
        y: side(&own[1]),
        w: side(&own[2]),
        h: side(&own[3]),
    }
}

/// As much of what is left as there is room for, in whole pixels, so that the
/// next part goes on right where this one ends.
fn whole(room: f64, left: f64, density: f64) -> f64 {
    if room >= left {
        left
    } else {
        (room * density).floor() / density
    }
}

/// Parts of an area as one picture. What none of them shows is see-through.
fn joined(area: &Area, parts: &[(Area, Vec<u8>)], density: f64, is_fast: bool) -> Option<Vec<u8>> {
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "from none to 16,000 pixels"
    )]
    let pixels = |own: f64| (own * density).round().max(0.0) as u32;
    let mut all = RgbaImage::new(pixels(area.w).max(1), pixels(area.h).max(1));
    for (part, file) in parts {
        let own = image::load_from_memory_with_format(file, ImageFormat::Png).ok()?;
        let (x, y) = (pixels(part.x - area.x), pixels(part.y - area.y));
        image::imageops::replace(&mut all, &own.into_rgba8(), x.into(), y.into());
    }
    let mut file = Vec::new();
    let effort = if is_fast {
        CompressionType::Fast
    } else {
        CompressionType::Default
    };
    let writer = PngEncoder::new_with_quality(&mut file, effort, FilterType::Adaptive);
    all.write_with_encoder(writer).ok()?;
    Some(file)
}

impl Page {
    /// Takes a picture, as sharp as on its screen.
    ///
    /// # Errors
    ///
    /// Fails when what it is to show isn't there.
    pub fn picture(&self, part: Part<'_>) -> Result<Picture, CantBrowse> {
        self.picture_at(part, self.screen().density)
    }

    /// Takes a picture in which every unit gets this many pixels.
    ///
    /// # Errors
    ///
    /// Fails when what it is to show isn't there.
    pub fn picture_at(&self, part: Part<'_>, density: f64) -> Result<Picture, CantBrowse> {
        let screen = self.screen();
        let area = match part {
            Part::Seen => {
                let (x, y) = self.scrolled()?;
                Area {
                    x,
                    y,
                    w: f64::from(screen.w),
                    h: f64::from(screen.h),
                }
            }
            Part::All => {
                self.tool("unfold()")?;
                let size = self.size()?;
                Area {
                    w: size.0,
                    h: size.1,
                    ..Area::default()
                }
            }
            Part::Of(what) => {
                let found = self.find(what, true)?.area;
                self.settle(std::time::Duration::from_millis(500))?;
                let (left, top) = self.scrolled()?;
                Area {
                    x: found.x + left,
                    y: found.y + top,
                    ..found
                }
            }
            Part::Area(area) => area,
        };
        if area.w < 1.0 || area.h < 1.0 {
            return Err(CantBrowse::Nothing(
                "that: it takes no room, so there is nothing to see".to_owned(),
            ));
        }
        let scale = density.min(MOST / area.w.max(area.h)) / screen.density;
        if part == Part::Seen && (scale - 1.0).abs() < 1e-6 {
            // Without having to say where that is, it is there sooner.
            let file = self.shoot(json!({"format": "png", "optimizeForSpeed": true}))?;
            return Ok(Picture { file, area });
        }
        let take = Take {
            scale,
            is_fast: true,
            is_posed: true,
        };
        let file = self.take(area, take)?;
        Ok(Picture { file, area })
    }

    fn shoot(&self, ask: Json) -> Result<Vec<u8>, CantBrowse> {
        let taken = self.call_for("Page.captureScreenshot", ask, SOON * 2)?;
        let file = taken["data"].as_str().and_then(decoded);
        file.ok_or(CantBrowse::Gone)
    }

    /// A picture of an area of the page, one part after the other where it is
    /// larger than what is seen at once.
    ///
    /// Browsers can draw beyond that by themselves. But they tell the page for
    /// a moment that its window is a single pixel large, and it changes: menus
    /// close, and drawings start anew.
    fn take(&self, area: Area, take: Take) -> Result<Vec<u8>, CantBrowse> {
        let before = seen(&self.tool("seen()")?);
        if before.holds(&area) {
            return self.shoot(take.of(&area));
        }
        self.tool("pose()")?;
        let taken = self.parts(area, take);
        // When it has gone, there is nothing to put back.
        drop(self.tool("relax()"));
        drop(self.tool(&format!("go({}, {})", before.x, before.y)));
        taken
    }

    fn parts(&self, area: Area, take: Take) -> Result<Vec<u8>, CantBrowse> {
        let density = self.screen().density * take.scale;
        let mut parts: Vec<(Area, Vec<u8>)> = Vec::new();
        // Nothing is before the start of a page.
        let mut y = area.y.max(0.0);
        while y < area.y + area.h - 0.01 {
            let (mut x, mut high) = (area.x.max(0.0), 0.0);
            while x < area.x + area.w - 0.01 {
                // Browsers only go to whole pixels, and from there on this part
                // has to be seen.
                let to = format!("go({}, {})", x.floor(), y.floor());
                let seen = seen(&self.tool(&to)?);
                if take.is_posed {
                    self.tool(&format!("hold({})", parts.is_empty()))?;
                }
                let part = Area {
                    x,
                    y,
                    w: whole(seen.x + seen.w - x, area.x + area.w - x, density),
                    h: whole(seen.y + seen.h - y, area.y + area.h - y, density),
                };
                // Where the page doesn't go, nothing is to be seen.
                if x < seen.x - 0.5 || y < seen.y - 0.5 || part.w <= 0.0 || part.h <= 0.0 {
                    break;
                }
                let file = self.shoot(take.of(&part))?;
                if part == area {
                    return Ok(file);
                }
                parts.push((part, file));
                (x, high) = (x + part.w, part.h);
            }
            if high <= 0.0 {
                break;
            }
            y += high;
        }
        joined(&area, &parts, density, take.is_fast).ok_or(CantBrowse::Gone)
    }

    /// A picture of a part of the whole page in which nothing is behind the
    /// page itself: what has no ground is see-through. `density` is how many
    /// pixels a unit gets. Gives a PNG.
    ///
    /// # Errors
    ///
    /// Fails when the page has gone.
    pub fn cut(&self, area: Area, density: f64) -> Result<Vec<u8>, CantBrowse> {
        let ground = "Emulation.setDefaultBackgroundColorOverride";
        let clear = json!({"color": {"r": 0, "g": 0, "b": 0, "a": 0}});
        self.call(ground, clear)?;
        let longest = area.w.max(area.h).max(1.0);
        let take = Take {
            scale: density.min(MOST / longest) / self.screen().density,
            is_fast: false,
            is_posed: false,
        };
        let taken = self.take(area, take);
        self.tell(ground, json!({}));
        taken
    }

    /// How wide and high the whole page is.
    ///
    /// # Errors
    ///
    /// Fails when the page has gone.
    pub fn size(&self) -> Result<(f64, f64), CantBrowse> {
        let size = self.tool("size()")?;
        Ok((side(&size[0]), side(&size[1])))
    }

    /// How far it is scrolled.
    ///
    /// # Errors
    ///
    /// Fails when the page has gone.
    pub fn scrolled(&self) -> Result<(f64, f64), CantBrowse> {
        let at = self.run("[scrollX, scrollY]")?;
        Ok((side(&at[0]), side(&at[1])))
    }

    /// What is in something, or on the whole page: a line for each element,
    /// with its place, and how many more there are.
    ///
    /// # Errors
    ///
    /// Fails when there is nothing like that.
    pub fn outline(
        &self,
        what: Option<&str>,
        most: usize,
    ) -> Result<(Vec<String>, usize), CantBrowse> {
        let own = self.tool(&format!("outline({}, {most})", json!(what)))?;
        let lines = own["lines"].as_array().ok_or_else(|| missing(what))?;
        let lines = lines.iter().filter_map(Json::as_str).map(ToOwned::to_owned);
        let left = own["left"]
            .as_u64()
            .and_then(|own| usize::try_from(own).ok());
        Ok((lines.collect(), left.unwrap_or(0)))
    }

    /// How something looks: its name, and those of its styles that differ from
    /// what every element of its kind has.
    ///
    /// # Errors
    ///
    /// Fails when there is nothing like that.
    pub fn styles(&self, what: &str) -> Result<(String, Vec<(String, String)>), CantBrowse> {
        let own = self.tool(&format!("styles({})", json!(what)))?;
        let name = own["name"].as_str().ok_or_else(|| missing(Some(what)))?;
        let all = own["styles"].as_object().into_iter().flatten();
        let all = all.map(|(name, value)| {
            let value = value.as_str().unwrap_or_default();
            (name.clone(), value.to_owned())
        });
        Ok((name.to_owned(), all.collect()))
    }

    /// The HTML of something, or of the whole page, as it is now.
    ///
    /// # Errors
    ///
    /// Fails when there is nothing like that.
    pub fn html(&self, what: Option<&str>) -> Result<String, CantBrowse> {
        let what_is = what.map_or_else(|| "html".to_owned(), ToOwned::to_owned);
        let own = self.tool(&format!("find({})[0]?.outerHTML", json!(what_is)))?;
        let html = own.as_str().map(ToOwned::to_owned);
        html.ok_or_else(|| missing(what))
    }
}

fn missing(what: Option<&str>) -> CantBrowse {
    CantBrowse::Nothing(what.map_or_else(|| "that".to_owned(), |what| format!("`{what}`")))
}

fn side(json: &Json) -> f64 {
    json.as_f64().unwrap_or(0.0)
}
