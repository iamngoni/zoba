//
//  Zoba
//  look.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What can be seen on a page.

use base64::{Engine as _, prelude::BASE64_STANDARD as BASE64};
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

impl Page {
    /// Takes a picture.
    ///
    /// # Errors
    ///
    /// Fails when what it is to show isn't there.
    pub fn picture(&self, part: Part<'_>) -> Result<Picture, CantBrowse> {
        let screen = self.screen();
        let (wide, high) = (f64::from(screen.w), f64::from(screen.h));
        let area = match part {
            Part::Seen => None,
            Part::All => {
                let size = self.size()?;
                Some(Area {
                    w: size.0,
                    h: size.1,
                    ..Area::default()
                })
            }
            Part::Of(what) => {
                let found = self.find(what, true)?.area;
                self.settle(std::time::Duration::from_millis(500))?;
                let (left, top) = self.scrolled()?;
                Some(Area {
                    x: found.x + left,
                    y: found.y + top,
                    ..found
                })
            }
            Part::Area(area) => Some(area),
        };
        let mut ask = json!({"format": "png", "optimizeForSpeed": true});
        if let Some(own) = area {
            if own.w < 1.0 || own.h < 1.0 {
                return Err(CantBrowse::Nothing(
                    "that: it takes no room, so there is nothing to see".to_owned(),
                ));
            }
            let longest = own.w.max(own.h) * screen.density;
            let scale = (MOST / longest).min(1.0);
            ask["captureBeyondViewport"] = json!(true);
            ask["clip"] = json!({"x": own.x, "y": own.y, "width": own.w, "height": own.h,
                                 "scale": scale});
        }
        let taken = self.call_for("Page.captureScreenshot", ask, SOON * 2)?;
        let file = taken["data"].as_str().and_then(decoded);
        Ok(Picture {
            file: file.ok_or(CantBrowse::Gone)?,
            area: if let Some(area) = area {
                area
            } else {
                let (x, y) = self.scrolled()?;
                Area {
                    x,
                    y,
                    w: wide,
                    h: high,
                }
            },
        })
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
