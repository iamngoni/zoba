//
//  Zoba
//  testing.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What tests here share.

use std::{fs, path::PathBuf, sync::LazyLock};

use serde_json::{Value as Json, json};
use skia_safe::{
    AlphaType, Color as Ink, ColorSpace, ColorType, Data, ImageInfo, image::CachingHint,
    images::deferred_from_encoded_data, surfaces,
};
use tempfile::TempDir;
use zoba_doc::{
    Document,
    testing::{design, map},
};
use zoba_draw::{Format, Stock, encode};
use zoba_engine::{Author, Clock, Design, Engine, Places};
use zoba_view::Studio;

use crate::{Agent, Desk, Part, Reply};

/// One studio for all tests, because each has a thread for every core.
static STUDIO: LazyLock<Studio> = LazyLock::new(|| Studio::with(Stock::default()).unwrap());

/// The design that tests work on when they don't say which.
pub(crate) const HOME: &str = "home.zob";

/// A desk with a project folder, which has nothing to do with the computer the
/// tests run on. It is gone when the test ends.
pub(crate) struct Office {
    pub desk: Desk,
    pub folder: PathBuf,
    _kept: TempDir,
}

impl Office {
    pub fn new() -> Self {
        let kept = TempDir::new().unwrap();
        let folder = fs::canonicalize(kept.path()).unwrap();
        fs::create_dir(folder.join("project")).unwrap();
        let places = Places::in_home(&folder.join("home"));
        let engine = Engine::start(places, Clock::stopped_at(1_800_000_000)).unwrap();
        Self {
            desk: Desk::new(engine, STUDIO.clone()),
            folder,
            _kept: kept,
        }
    }

    /// Where a file in the project is.
    pub fn at(&self, name: &str) -> PathBuf {
        self.folder.join("project").join(name)
    }

    pub fn agent(&self, name: &str) -> Agent {
        Agent::new(&self.desk, name, Some(self.folder.join("project")))
    }

    /// Puts a design that the user made in the project.
    pub fn add(&self, name: &str, layers: &[Json]) -> Design {
        self.keep(name, &design(layers))
    }

    pub fn keep(&self, name: &str, doc: &Document) -> Design {
        let engine = self.desk.engine();
        engine.add(&self.at(name), doc, &Author::User).unwrap()
    }
}

impl Drop for Office {
    fn drop(&mut self) {
        drop(self.desk.engine().shut_down());
    }
}

/// An office with these layers in a design, and an agent that hasn't looked
/// at it yet.
pub(crate) fn office(layers: &[Json]) -> (Office, Design, Agent) {
    let office = Office::new();
    let design = office.add(HOME, layers);
    let agent = office.agent("Claude");
    (office, design, agent)
}

/// Shorter ways to use tools.
pub(crate) trait Asks {
    fn ask(&self, tool: &str, args: Json) -> Reply;

    /// What a tool says when all is well.
    fn told(&self, tool: &str, args: Json) -> String {
        let reply = self.ask(tool, args);
        assert!(!reply.is_error, "{}", reply.words());
        reply.words()
    }

    /// Why a tool can't do something.
    fn refused(&self, tool: &str, args: Json) -> String {
        let reply = self.ask(tool, args);
        assert!(reply.is_error, "{}", reply.words());
        reply.words()
    }

    /// Runs a snippet on the design in [`HOME`].
    fn run(&self, code: &str) -> String {
        self.told("edit", json!({"file": HOME, "code": code}))
    }

    /// Runs a snippet that can't work, and says why.
    fn fail(&self, code: &str) -> String {
        self.refused("edit", json!({"file": HOME, "code": code}))
    }

    /// The first line that a snippet printed or returned, as JSON. Text comes
    /// without its quotes.
    fn value(&self, code: &str) -> Json {
        let said = self.run(code);
        let line = said.lines().next().unwrap_or_default();
        serde_json::from_str(line).unwrap_or_else(|_| json!(line))
    }
}

impl Asks for Agent {
    fn ask(&self, tool: &str, args: Json) -> Reply {
        self.call(tool, map(&args))
    }
}

/// A phone screen with a heading and a card with two bills in it.
pub(crate) fn screen() -> Json {
    json!({
        "id": "screen01", "type": "frame", "name": "Home", "x": 0, "y": 0, "w": 300, "h": 400,
        "fill": "#FFFFFF", "clip": true, "layout": "column", "gap": 12, "padding": 20, "children": [
            {"id": "heading1", "type": "text", "name": "Heading", "text": "Bills", "size": 24},
            {"id": "card0001", "type": "frame", "name": "Card", "w": "fill", "layout": "column",
             "gap": 8, "padding": 12, "fill": "#EEF2F0", "radius": 12, "children": [
                {"id": "rent0001", "type": "text", "name": "Rent", "text": "Rent"},
                {"id": "fibre001", "type": "text", "name": "Fibre", "text": "Fibre"},
            ]},
        ],
    })
}

/// A component with a part that uses can change, and a use of it.
pub(crate) fn button() -> [Json; 2] {
    [
        json!({
            "id": "button01", "type": "frame", "name": "Button", "component": true, "x": 400, "y": 0,
            "layout": "row", "padding": [10, 20], "fill": "#1E4B3C", "radius": 8,
            "props": {"label": "Label"}, "children": [
                {"id": "label001", "type": "text", "name": "Label", "text": "Pay", "fill": "#FFFFFF"},
            ],
        }),
        json!({
            "id": "use00001", "type": "use", "name": "Pay rent", "of": "button01", "x": 400, "y": 100,
            "set": {"label": "Pay rent"},
        }),
    ]
}

/// A picture as a file, in one colour.
pub(crate) fn png(w: i32, h: i32) -> Vec<u8> {
    let mut surface = surfaces::raster_n32_premul((w, h)).unwrap();
    surface.canvas().clear(Ink::from_rgb(47, 158, 128));
    encode(&surface.image_snapshot(), Format::Png).unwrap()
}

/// A picture, taken apart.
pub(crate) struct Pixels {
    pub w: usize,
    pub h: usize,
    all: Vec<u8>,
}

impl Pixels {
    pub fn of(file: &[u8]) -> Self {
        let image = deferred_from_encoded_data(Data::new_copy(file), None).unwrap();
        let info = ImageInfo::new(
            image.dimensions(),
            ColorType::RGBA8888,
            AlphaType::Unpremul,
            ColorSpace::new_srgb(),
        );
        let mut all = vec![0; info.compute_min_byte_size()];
        let row = info.min_row_bytes();
        assert!(image.read_pixels(&info, &mut all, row, (0, 0), CachingHint::Disallow));
        Self {
            w: image.width().try_into().unwrap(),
            h: image.height().try_into().unwrap(),
            all,
        }
    }

    /// The colour of a pixel, such as `#17231F`, or `#17231F80` when it is
    /// see-through.
    pub fn at(&self, x: usize, y: usize) -> String {
        let at = (y * self.w + x) * 4;
        let [r, g, b, a] = self.all[at..at + 4] else {
            unreachable!("a pixel has four values")
        };
        zoba_file::Color { r, g, b, a }.to_string()
    }
}

/// The pictures in a reply.
pub(crate) fn pictures(reply: &Reply) -> Vec<Pixels> {
    let files = reply.parts.iter().filter_map(|part| match part {
        Part::Picture { data, .. } => Some(Pixels::of(data)),
        Part::Text(_) => None,
    });
    files.collect()
}
