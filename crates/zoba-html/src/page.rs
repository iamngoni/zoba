//
//  Zoba
//  page.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Turns a page, or a part of it, into layers.

use std::time::{Duration, Instant};

use serde_json::{Value as Json, json};
use zoba_doc::Rect;
use zoba_file::Asset;
use zoba_view::Studio;
use zoba_web::Page;

use crate::{
    CantRead,
    arrange::{self, Layer, arrange},
    make::{Lens, Maker},
    piece::{Flow, Hint, Name, Piece, Side, What, flat, tidy},
    read::Reading,
    settle::settle,
    size, write,
};

/// How long going down a page may take, and at most how much of all the time
/// there is. Pictures only come when somebody gets to them, and much draws
/// itself then.
const GOING: (Duration, f64) = (Duration::from_secs(24), 0.5);

/// What a page comes to in a design.
#[derive(Clone, Debug)]
pub struct Layers {
    /// One frame with everything in it, for an agent's way to put layers in.
    pub layer: Json,
    /// The pictures it shows.
    pub assets: Vec<Asset>,
    /// What the layers don't show as the page does.
    pub notes: Vec<String>,
    /// How many layers there are.
    pub count: usize,
    /// Whether everything is where it is on the page.
    pub is_same: bool,
    /// What the page is called.
    pub title: String,
    /// Where it is.
    pub address: String,
}

/// Turns a page into layers, or only the part of it that a CSS selector means.
/// The page is as it was afterwards. This takes about `most` where much moves
/// or is slow to come, and leaves something out rather than to take longer.
///
/// # Errors
///
/// Says so when the browser can't, when there is no such thing on the page,
/// or when nothing of it can be seen.
pub fn layers_of(
    page: &Page,
    what: Option<&str>,
    most: Duration,
    studio: &Studio,
) -> Result<Layers, CantRead> {
    turned(page, what, (false, most), studio)
}

/// Turns what is in the body of a page into layers, without a page around it
/// or behind it. This is for HTML that is a piece of something larger.
///
/// # Errors
///
/// Says so when the browser can't, or when nothing of it can be seen.
pub fn layers_in(page: &Page, most: Duration, studio: &Studio) -> Result<Layers, CantRead> {
    turned(page, Some("body"), (true, most), studio)
}

fn turned(
    page: &Page,
    what: Option<&str>,
    (is_bare, most): (bool, Duration),
    studio: &Studio,
) -> Result<Layers, CantRead> {
    let until = Instant::now() + most;
    page.unroll(what, GOING.0.min(most.mul_f64(GOING.1)))?;
    let reading = Reading::begin(page, what, until)?;
    let mut maker = Maker::new(&reading, studio);
    let made = maker.element(&reading.root, None, Lens::PLAIN).pop();
    let empty = || {
        CantRead::Empty(match what {
            Some(_) if is_bare => "The HTML".to_owned(),
            Some(own) => format!("`{own}`"),
            None => "The page".to_owned(),
        })
    };
    let made = made.ok_or_else(empty)?;
    let own = if what.is_none() {
        whole(made, &reading)
    } else {
        let own = held(tidy(made.clone(), &Flow::Block).ok_or_else(empty)?);
        if is_bare || own.keys.contains_key("fill") {
            own
        } else {
            // Its words may be hard to see without what was behind it. And
            // with that its box can be seen, so it is as large as there.
            let mut made = held(made);
            made.set("fill", reading.about.behind.clone());
            tidy(made, &Flow::Block).map_or(own, held)
        }
    };
    let mut layer = arrange(own);
    if layer.kids.is_empty() && layer.keys.is_empty() && layer.words.is_none() {
        return Err(empty());
    }
    size::size(&mut layer);
    let is_same = settle(&mut layer, studio);
    arrange::named(&mut layer);
    let json = write::json(&layer, None, false);
    // Some pictures became something else.
    let text = json.to_string();
    let is_used = |own: &Asset| text.contains(&format!("\"{}\"", own.id));
    let assets = std::mem::take(&mut maker.assets);
    Ok(Layers {
        layer: json,
        count: count(&layer),
        is_same,
        assets: assets.into_iter().filter(is_used).collect(),
        notes: std::mem::take(&mut maker.notes).into_iter().collect(),
        title: reading.about.title.clone(),
        address: reading.about.address.clone(),
    })
}

fn count(own: &Layer) -> usize {
    1 + own.kids.iter().map(count).sum::<usize>()
}

/// How much wider than the window a page may be before it counts. Less is
/// mostly something that sticks out by mistake.
const WIDER: f64 = 1.05;

/// A frame as wide as the window and as high as the page, with all of it.
fn whole(mut own: Piece, reading: &Reading<'_>) -> Piece {
    let about = &reading.about;
    let (window, page) = (about.screen, about.size);
    let wide = if page.0 > window.0 * WIDER {
        page.0
    } else {
        window.0
    };
    let title = match about.title.trim() {
        "" => "Page",
        own => own,
    };
    // The ground of a page is that of its outermost element that has one, and
    // reaches everywhere.
    let fill = own.keys.shift_remove("fill").or_else(|| {
        let What::Holds(kids) = &mut own.what else {
            return None;
        };
        let body = kids.iter_mut().find(|kid| is_a(kid, "body"))?;
        body.keys.shift_remove("fill")
    });
    let mut page = Piece {
        rect: Rect::new(0.0, 0.0, wide, page.1.max(window.1)),
        name: Name::new(title, u8::MAX),
        about: about.address.clone(),
        clips: true,
        hint: Hint {
            flow: Flow::Block,
            w: Side::Is,
            least: Some(window.1).filter(|own| (own - page.1).abs() < 1.0),
            ..Hint::default()
        },
        paint: own.paint,
        ..Piece::default()
    };
    let mut own = tidy(own, &Flow::Block);
    let fill = fill.unwrap_or_else(|| {
        // A browser mixes nothing with the paper that it puts under a page.
        if let Some(own) = &mut own {
            unmixed(own, &mut Vec::new());
        }
        json!(about.behind)
    });
    page.set("fill", fill);
    page.what = What::Holds(own.into_iter().collect());
    Piece {
        clips: true,
        ..flat(joined(page))
    }
}

/// Goes over pieces that nothing lies under. Those that mix with what is under
/// them stay as they are where that is nothing. `under` are the places of all
/// that comes before.
fn unmixed(own: &mut Piece, under: &mut Vec<(i64, Rect)>) {
    let rect = own.reach();
    let is_over = |(paint, other): &(i64, Rect)| {
        let (w, h) = (
            rect.right().min(other.right()) - rect.x.max(other.x),
            rect.bottom().min(other.bottom()) - rect.y.max(other.y),
        );
        *paint < own.paint && w > 1.0 && h > 1.0
    };
    if own.keys.contains_key("blend") && !under.iter().any(is_over) {
        own.keys.shift_remove("blend");
    }
    if !own.is_bare() {
        under.push((own.paint, own.rect));
    }
    if let What::Holds(kids) = &mut own.what {
        for kid in kids {
            unmixed(kid, under);
        }
    }
}

/// Whether a piece was an element of some kind.
fn is_a(own: &Piece, tag: &str) -> bool {
    let last = own.about.rsplit(' ').next().unwrap_or_default();
    last.split(['#', '.']).next() == Some(tag)
}

/// The frame of a page with what is right in it, instead of one box that holds
/// everything.
fn joined(mut page: Piece) -> Piece {
    loop {
        let What::Holds(mut kids) = std::mem::take(&mut page.what) else {
            return page;
        };
        let is_one = kids.len() == 1 && kids[0].is_bare() && !kids[0].is_free;
        if !is_one {
            page.what = What::Holds(kids);
            return page;
        }
        let kid = kids.remove(0);
        page.hint.flow = kid.hint.flow.clone();
        page.hint.align = kid.hint.align;
        let around = [
            kid.rect.y - page.rect.y,
            page.rect.right() - kid.rect.right(),
            0.0,
            kid.rect.x - page.rect.x,
        ];
        for (side, room) in around.into_iter().enumerate() {
            page.hint.padding[side] = (room + kid.hint.padding[side]).max(0.0);
        }
        page.what = kid.what;
        if page.kids().is_empty() {
            return page;
        }
    }
}

/// Something on a page alone, in a frame when it isn't one itself.
fn held(mut own: Piece) -> Piece {
    own.is_free = false;
    if !matches!(own.what, What::Text(_) | What::Layer) {
        return own;
    }
    Piece {
        rect: own.rect,
        name: own.name.clone(),
        what: What::Holds(vec![own]),
        ..Piece::default()
    }
}

#[cfg(test)]
#[path = "page_tests.rs"]
mod tests;
