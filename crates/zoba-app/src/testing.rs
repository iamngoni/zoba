//
//  Zoba
//  testing.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What tests here share.

#[cfg_attr(target_os = "macos", path = "testing/mac.rs")]
#[cfg_attr(target_os = "linux", path = "testing/linux.rs")]
#[cfg_attr(windows, path = "testing/windows.rs")]
mod system;

use std::{
    ops::Deref as _,
    path::PathBuf,
    sync::{Arc, LazyLock},
};

use gpui_kit::{
    AppContext as _, Entity, Modifiers, MouseButton, Pixels, Point, TestAppContext,
    VisualTestContext, point, px,
};
use serde_json::{Value as Json, json};
use tempfile::TempDir;
use zoba_doc::{
    Draft, EditError,
    testing::{design, id, map, path},
};
use zoba_draw::Stock;
use zoba_engine::{Author, Clock, Design, Edit, Engine, Places};
use zoba_mcp::{Desk, Supplies};
use zoba_view::Studio;
use zoba_web::Lent;

use crate::board::Board;

#[cfg(windows)]
pub(crate) use self::system::{Hidden, one_by_one};
pub(crate) use self::system::{renderer, text_system};

/// Keys as a Mac has them, one after the other, the way this system has them.
pub(crate) fn here(keys: &str) -> String {
    let own: Vec<String> = keys.split(' ').map(crate::keys::typed).collect();
    own.join(" ")
}

/// The key that is held for shortcuts.
pub(crate) const COMMAND: Modifiers = Modifiers {
    platform: cfg!(target_os = "macos"),
    control: cfg!(not(target_os = "macos")),
    alt: false,
    shift: false,
    function: false,
};

/// One studio for all tests, because each has a thread for every core.
static STUDIO: LazyLock<Studio> = LazyLock::new(|| Studio::with(Stock::default()).unwrap());

/// Zoba's own folders, which have nothing to do with the computer the tests
/// run on. They are gone when the test ends.
pub(crate) struct Room {
    pub desk: Desk,
    /// The time it is there, which only goes on when a test says so.
    pub clock: Clock,
    pub folder: PathBuf,
    _kept: TempDir,
    /// It goes with the last of those who use it.
    _browser: Arc<Lent>,
}

impl Room {
    pub fn new() -> Self {
        let kept = TempDir::new().unwrap();
        let folder = zoba_engine::real(kept.path()).unwrap();
        let places = Places::in_home(&folder.join("home"));
        let clock = Clock::stopped_at(1_800_000_000);
        let engine = Engine::start(places, clock.clone()).unwrap();
        let browser = zoba_web::browser();
        let supplies = Supplies {
            browser: Some(browser.deref().deref().clone()),
            ..Supplies::default()
        };
        Self {
            clock,
            desk: Desk::with(engine, STUDIO.clone(), supplies),
            folder,
            _kept: kept,
            _browser: browser,
        }
    }

    /// Puts a design in the folder.
    pub fn add(&self, name: &str, layers: &[Json]) -> Design {
        let engine = self.desk.engine();
        let doc = design(layers);
        engine
            .add(&self.folder.join(name), &doc, &Author::User)
            .unwrap()
    }

    /// The same, on a board.
    pub fn board(&self, layers: &[Json], cx: &mut TestAppContext) -> Entity<Board> {
        let design = self.add("home.zob", layers);
        cx.update(|cx| cx.new(|cx| Board::new(&self.desk, design, cx)))
    }
}

impl Drop for Room {
    fn drop(&mut self) {
        drop(self.desk.engine().shut_down());
    }
}

/// An agent that works in designs.
pub(crate) fn claude() -> Author {
    Author::Agent {
        name: "Claude".into(),
        session: "one".into(),
    }
}

/// Another one.
pub(crate) fn codex() -> Author {
    Author::Agent {
        name: "Codex".into(),
        session: "two".into(),
    }
}

/// Has somebody change keys of a layer, and says what that did.
pub(crate) fn did(design: &Design, who: &Author, what: &str, layer: &str, keys: &Json) {
    let done = design.edit(who, what, |now| {
        let mut draft = Draft::new(&now.doc);
        draft.update(&path(layer), &map(keys))?;
        Ok::<_, EditError>(draft.finish().0)
    });
    assert!(done.unwrap().made.is_some(), "{what} changes nothing");
}

/// Has somebody change keys of a layer.
pub(crate) fn change(design: &Design, who: &Author, layer: &str, keys: &Json) {
    edit(design, who, |draft| draft.update(&path(layer), &map(keys)));
}

/// Changes a design in any way.
pub(crate) fn edit(
    design: &Design,
    who: &Author,
    change: impl FnOnce(&mut Draft) -> Result<(), EditError>,
) {
    let from = design.now();
    let mut draft = Draft::new(&from.doc);
    change(&mut draft).unwrap();
    let doc = draft.finish().0;
    let edit = Edit {
        from,
        doc,
        what: "Changed something".into(),
        group: None,
        part_of: None,
    };
    design.commit(who, &edit).unwrap();
}

/// What a design says about a layer.
pub(crate) fn keys(design: &Design, layer: &str) -> Json {
    let doc = design.now().doc;
    Json::Object(doc.layer(id(layer)).unwrap().to_json())
}

/// A rectangle.
pub(crate) fn rect(id: &str, x: f64, y: f64, w: f64, h: f64) -> Json {
    json!({"id": id, "type": "rect", "x": x, "y": y, "w": w, "h": h, "fill": "#D0D4DA"})
}

/// A picture as a file.
pub(crate) fn png(w: u32, h: u32) -> Vec<u8> {
    let image = image::RgbaImage::from_pixel(w, h, image::Rgba([47, 158, 128, 255]));
    let mut bytes = std::io::Cursor::new(Vec::new());
    image.write_to(&mut bytes, image::ImageFormat::Png).unwrap();
    bytes.into_inner()
}

/// A point of a window.
pub(crate) fn spot(x: f32, y: f32) -> Point<Pixels> {
    point(px(x), px(y))
}

/// Shorter ways to use a mouse in a window.
pub(crate) trait Mouse {
    fn drag(&mut self, from: (f32, f32), to: (f32, f32), keys: Modifiers);
}

impl Mouse for VisualTestContext {
    fn drag(&mut self, from: (f32, f32), to: (f32, f32), keys: Modifiers) {
        let (start, end) = (spot(from.0, from.1), spot(to.0, to.1));
        self.simulate_mouse_move(start, None, keys);
        self.simulate_mouse_down(start, MouseButton::Left, keys);
        for step in [0.25, 0.5, 1.0] {
            let way = end - start;
            let at = start + point(way.x * step, way.y * step);
            self.simulate_mouse_move(at, MouseButton::Left, keys);
        }
        self.simulate_mouse_up(end, MouseButton::Left, keys);
    }
}
