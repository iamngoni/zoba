//
//  Zoba
//  testing.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What tests here share.

use std::{
    env, fs,
    ops::Deref as _,
    path::{MAIN_SEPARATOR, Path, PathBuf, is_separator},
    sync::{Arc, LazyLock},
    time::Duration,
};

use serde_json::{Value as Json, json};
use skia_safe::{
    AlphaType, Color as Ink, ColorSpace, ColorType, ImageInfo, Paint, image::CachingHint, surfaces,
};
use tempfile::TempDir;
pub(crate) use zoba_doc::testing::map;
use zoba_doc::{Document, testing::design};
use zoba_draw::{Format, Stock, encode};
use zoba_engine::{Author, Clock, Design, Engine, Places};
use zoba_file::{AssetId, Color};
use zoba_image::{Painter, Shelf, Ways};
use zoba_view::Studio;
use zoba_web::Lent;

use crate::{Agent, Desk, Part, Reply, Supplies};

/// One studio for all tests, because each has a thread for every core.
pub(crate) static STUDIO: LazyLock<Studio> =
    LazyLock::new(|| Studio::with(Stock::default()).unwrap());

/// The design that tests work on when they don't say which.
pub(crate) const HOME: &str = "home.zob";

/// Longer than any picture of a test takes, however slow the computer is.
pub(crate) const LONG: Duration = Duration::from_secs(120);

/// Puts a program in a folder.
#[cfg(unix)]
fn put(folder: &Path, name: &str, script: &str) {
    use std::os::unix::fs::PermissionsExt as _;
    let path = folder.join(name);
    fs::write(&path, script).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
}

#[cfg(windows)]
fn put(folder: &Path, name: &str, script: &str) {
    zoba_windows::testing::program(folder, name, script);
}

/// Where the programs are that scripts need.
fn others() -> Vec<PathBuf> {
    if cfg!(windows) {
        return env::split_paths(&env::var_os("PATH").unwrap()).collect();
    }
    vec!["/bin".into(), "/usr/bin".into()]
}

/// A desk with a project folder, which has nothing to do with the computer the
/// tests run on. It is gone when the test ends.
pub(crate) struct Office {
    pub desk: Desk,
    pub folder: PathBuf,
    /// All there is of the web.
    pub web: Arc<Shelf>,
    _kept: TempDir,
    /// It goes with the last of those who use it.
    _browser: Arc<Lent>,
}

impl Office {
    pub fn new() -> Self {
        Self::with(Shelf::default(), &[])
    }

    /// One with a web, and with painters who always make the same.
    pub fn with(web: Shelf, painters: &[(Painter, Vec<u8>)]) -> Self {
        let kept = TempDir::new().unwrap();
        let folder = zoba_engine::real(kept.path()).unwrap();
        fs::create_dir(folder.join("project")).unwrap();
        let places = Places::in_home(&folder.join("home"));
        let engine = Engine::start(places, Clock::stopped_at(1_800_000_000)).unwrap();
        let home = folder.join("painters");
        fs::create_dir_all(home.join("asked")).unwrap();
        for (painter, makes) in painters {
            // What it is asked for is written down, and it waits when it is
            // told to. Several write at once, so each has a paper of its own,
            // which is only there when it is complete.
            let start = "printf '%s' \"$*$(cat)\" > \"$HOME/note-$$\"\n\
                         mv \"$HOME/note-$$\" \"$HOME/asked/$$\"\n\
                         while [ -e \"$HOME/wait\" ]; do sleep 0.02; done\n\
                         [ -e \"$HOME/broken\" ] && { echo 'No more today' >&2; exit 1; }";
            let (name, does) = match painter {
                Painter::Codex => (
                    "codex",
                    "own=\"$CODEX_HOME/generated_images/t-$$\"; mkdir -p \"$own\"\n\
                     cp \"$HOME/codex.png\" \"$own/a.png\"\n\
                     echo \"{\\\"type\\\":\\\"thread.started\\\",\\\"thread_id\\\":\\\"t-$$\\\"}\"",
                ),
                Painter::Antigravity => (
                    "agy",
                    "own=\"$HOME/.gemini/antigravity-cli/brain/8-$$\"; mkdir -p \"$own\"\n\
                     cp \"$HOME/agy.png\" \"$own/a_1.png\"\n\
                     echo \"{\\\"conversation_id\\\": \\\"8-$$\\\"}\"",
                ),
            };
            put(&home, name, &format!("#!/bin/sh\n{start}\n{does}\n"));
            fs::write(home.join(format!("{name}.png")), makes).unwrap();
        }
        let path = env::join_paths([home.clone()].into_iter().chain(others())).unwrap();
        let (web, browser) = (Arc::new(web), zoba_web::browser());
        let ways = move || Ways {
            path: path.clone(),
            codex: home.join("codex home"),
            home: home.clone(),
        };
        let supplies = Supplies {
            net: web.clone(),
            near: web.clone(),
            ways: Box::new(ways),
            browser: Some(browser.deref().deref().clone()),
        };
        Self {
            desk: Desk::with(engine, STUDIO.clone(), supplies),
            folder,
            web,
            _kept: kept,
            _browser: browser,
        }
    }

    /// Has painters wait with what they make, or go on.
    pub fn hold(&self, is_held: bool) {
        self.mark("wait", is_held);
    }

    /// Has painters fail, or paint again.
    pub fn exhaust(&self, is_exhausted: bool) {
        self.mark("broken", is_exhausted);
    }

    fn mark(&self, name: &str, is_set: bool) {
        let path = self.folder.join("painters").join(name);
        if is_set {
            fs::write(path, "").unwrap();
        } else {
            fs::remove_file(path).unwrap();
        }
    }

    /// What painters were asked for, one after the other.
    pub fn asked(&self) -> Vec<String> {
        let all = fs::read_dir(self.folder.join("painters/asked")).unwrap();
        let all = all.map(|note| {
            let path = note.unwrap().path();
            let when = fs::metadata(&path).unwrap().modified().unwrap();
            (when, fs::read_to_string(path).unwrap())
        });
        let mut all: Vec<_> = all.collect();
        all.sort();
        all.into_iter().map(|(_, note)| note).collect()
    }

    /// Waits until no picture of a design is being made any more.
    pub fn land(&self, design: &Design) {
        let easel = self.desk.easel();
        let coming = easel.under_way(design).into_iter();
        let coming: Vec<AssetId> = coming.map(|(id, _)| id).collect();
        easel.wait(design, &coming, false, LONG);
        assert_eq!(easel.under_way(design), []);
    }

    /// Where a file in the project is.
    pub fn at(&self, name: &str) -> PathBuf {
        self.folder.join("project").join(name)
    }

    /// What was said, with paths from this folder on and the same on every
    /// system.
    pub fn plain(folder: &Path, text: &str) -> String {
        let own = folder.display().to_string();
        // Without the folder itself, there is no slash before what is in it.
        let whole = own.trim_end_matches(is_separator);
        let is_inside = whole != own;
        let mut parts = text.split(whole);
        let mut said = parts.next().unwrap_or_default().to_owned();
        for part in parts {
            let end = part.find([' ', '"', '\n', '`']).unwrap_or(part.len());
            let (path, rest) = part.split_at(end);
            let path = path.replace(MAIN_SEPARATOR, "/");
            said.push_str(
                path.strip_prefix('/')
                    .filter(|_| is_inside)
                    .unwrap_or(&path),
            );
            said.push_str(rest);
        }
        said
    }

    pub fn agent(&self, name: &str) -> Agent {
        Agent::new(&self.desk, name, Some(self.folder.join("project")))
    }

    /// Puts a design that the user made in the project.
    pub fn add(&self, name: &str, layers: &[Json]) -> Design {
        self.keep(name, &design(layers))
    }

    /// A design with a screen, which is the same one every time.
    pub fn any(&self) -> Design {
        let path = self.at("any.zob");
        match self.desk.engine().open(&path, &Author::User) {
            Ok(design) => design,
            Err(_) => self.add("any.zob", &[screen()]),
        }
    }

    pub fn keep(&self, name: &str, doc: &Document) -> Design {
        let engine = self.desk.engine();
        engine.add(&self.at(name), doc, &Author::User).unwrap()
    }
}

impl Drop for Office {
    fn drop(&mut self) {
        self.desk.easel().stop();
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

/// The same with a web and with painters.
pub(crate) fn workshop(
    layers: &[Json],
    web: Shelf,
    painters: &[(Painter, Vec<u8>)],
) -> (Office, Design, Agent) {
    let office = Office::with(web, painters);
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
    drawn((w, h), "#2F9E80", &[])
}

/// A picture as a file, with circles on a ground: where each one is, how large
/// it is and its colour.
pub(crate) fn drawn(size: (i32, i32), ground: &str, dots: &[(f32, f32, f32, &str)]) -> Vec<u8> {
    let ink = |name: &str| {
        let color: Color = name.parse().unwrap();
        Ink::from_argb(color.a, color.r, color.g, color.b)
    };
    let mut surface = surfaces::raster_n32_premul(size).unwrap();
    let canvas = surface.canvas();
    canvas.clear(ink(ground));
    for (x, y, radius, color) in dots {
        let mut paint = Paint::default();
        paint.set_anti_alias(true).set_color(ink(color));
        canvas.draw_circle((*x, *y), *radius, &paint);
    }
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
        let image = zoba_draw::opened(file).unwrap();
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
