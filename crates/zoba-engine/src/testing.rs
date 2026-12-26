//
//  Zoba
//  testing.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! A Mac with a folder of designs, for the tests of this crate.

use std::{
    fs,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};

use serde_json::{Value as Json, json};
use tempfile::{TempDir, tempdir};
use zoba_doc::{
    At, Document, Draft, EditError,
    testing::{map, path},
};
use zoba_file::Key;

use crate::{
    Author, Clock, Design, Done, Engine, Event, Listening, NotMade, Places, design::lock, real,
};

/// Noon on 23 December 2026, in seconds.
pub(crate) const NOON: i64 = 1_798_026_000;

pub(crate) struct Mac {
    pub folder: TempDir,
    pub clock: Clock,
    pub engine: Engine,
    heard: Arc<Mutex<Vec<String>>>,
    _listening: Listening,
}

pub(crate) const USER: Author = Author::User;

/// Keeps everybody from putting anything new in a folder, or lets them again.
#[cfg(unix)]
pub(crate) fn close(folder: &Path, is_closed: bool) {
    use std::os::unix::fs::PermissionsExt as _;
    let mode = if is_closed { 0o500 } else { 0o700 };
    fs::set_permissions(folder, fs::Permissions::from_mode(mode)).unwrap();
}

/// The same. This also counts for whoever may do everything.
#[cfg(windows)]
pub(crate) fn close(folder: &Path, is_closed: bool) {
    let mut command = std::process::Command::new("icacls");
    command.arg(folder);
    if is_closed {
        command.args(["/deny", "*S-1-1-0:(OI)(CI)(WD,AD)"]);
    } else {
        command.args(["/remove:d", "*S-1-1-0"]);
    }
    assert!(command.output().unwrap().status.success());
}

/// A file that has to stay where it is, by its own name, until this is
/// dropped. Anybody can still read it.
pub(crate) struct Held {
    #[cfg(unix)]
    folder: PathBuf,
    #[cfg(windows)]
    _file: fs::File,
}

impl Held {
    /// On a Mac and on Linux it is up to the folder what may leave it.
    #[cfg(unix)]
    pub(crate) fn new(file: &Path) -> Self {
        let folder = file.parent().unwrap().to_owned();
        close(&folder, true);
        Self { folder }
    }

    /// On Windows it is up to whoever has it open.
    #[cfg(windows)]
    pub(crate) fn new(file: &Path) -> Self {
        use std::os::windows::fs::OpenOptionsExt as _;
        // Others may read it, and nothing else.
        let file = fs::OpenOptions::new().read(true).share_mode(1).open(file);
        Self {
            _file: file.unwrap(),
        }
    }
}

#[cfg(unix)]
impl Drop for Held {
    fn drop(&mut self) {
        close(&self.folder, false);
    }
}

impl Mac {
    pub fn new() -> Self {
        let folder = tempdir().unwrap();
        fs::create_dir(folder.path().join("iCloud")).unwrap();
        fs::create_dir(folder.path().join("designs")).unwrap();
        Self::start(folder, Clock::stopped_at(NOON))
    }

    fn start(folder: TempDir, clock: Clock) -> Self {
        let places = Places {
            data: folder.path().join("Zoba"),
            cache: folder.path().join("Cache"),
            backups: Some(folder.path().join("iCloud/Zoba Backups")),
            designs: folder.path().join("designs"),
            trash: Places::in_home(folder.path()).trash,
        };
        let engine = Engine::start(places, clock.clone()).unwrap();
        let heard: Arc<Mutex<Vec<String>>> = Arc::default();
        let words = Arc::clone(&heard);
        let listening = engine.listen(move |event| lock(&words).push(told(event)));
        Self {
            folder,
            clock,
            engine,
            heard,
            _listening: listening,
        }
    }

    /// Zoba is killed and started again.
    pub fn crash(self) -> Self {
        let Self {
            folder,
            clock,
            engine,
            ..
        } = self;
        drop(engine);
        Self::start(folder, clock)
    }

    /// Where a design is.
    pub fn at(&self, name: &str) -> PathBuf {
        let folder = real(self.folder.path()).unwrap();
        folder.join("designs").join(name)
    }

    /// Makes a design with a card on it.
    pub fn create(&self, name: &str) -> Design {
        let design = self.engine.create(&self.at(name), None, &USER).unwrap();
        add(
            &design,
            &USER,
            json!({"id": "card0001", "type": "frame", "x": 5, "fill": "#FF0000", "children": [
                {"id": "t1tle001", "type": "text", "text": "Rent"},
            ]}),
        );
        design.save().unwrap();
        self.heard();
        design
    }

    pub fn open(&self, name: &str) -> Design {
        self.engine.open(&self.at(name), &USER).unwrap()
    }

    pub fn read(&self, name: &str) -> String {
        fs::read_to_string(self.at(name)).unwrap()
    }

    /// Lets some seconds pass, and Zoba do what is due then.
    pub fn wait(&self, seconds: i64) {
        self.clock.advance(seconds * 1_000);
        self.engine.tend();
    }

    /// What happened since this was last asked.
    pub fn heard(&self) -> Vec<String> {
        std::mem::take(&mut *lock(&self.heard))
    }
}

/// An event in a few words.
fn told(event: &Event) -> String {
    let name = |design: &Design| {
        let path = design.path();
        path.file_stem().unwrap().to_string_lossy().into_owned()
    };
    match event {
        Event::Opened(design) => format!("opened {}", name(design)),
        Event::Closed(design) => format!("closed {}", name(design)),
        Event::Changed {
            design,
            revision,
            by,
        } => format!("{} is {revision} by {by}", name(design)),
        Event::Linked(design) => format!("linked {}", name(design)),
        Event::Saved(design) => format!("saved {}", name(design)),
        Event::Moved(design) => format!("moved {}", name(design)),
        Event::Trouble(design) => format!("trouble {}", name(design)),
        Event::Working(design) => format!("working {}", name(design)),
        Event::Selected(design) => format!("selected {}", name(design)),
        Event::Joined(author) => format!("joined {author}"),
        Event::Left(author) => format!("left {author}"),
    }
}

/// Changes a design the way agents do.
pub(crate) fn edit(
    design: &Design,
    by: &Author,
    mut edit: impl FnMut(&mut Draft) -> Result<(), EditError>,
) -> Result<Done, NotMade<EditError>> {
    design.edit(by, "Changed it", |now| {
        let mut draft = Draft::new(&now.doc);
        edit(&mut draft)?;
        Ok(draft.finish().0)
    })
}

#[expect(clippy::needless_pass_by_value, reason = "it reads better in a test")]
pub(crate) fn update(design: &Design, by: &Author, layer: &str, keys: Json) -> Done {
    edit(design, by, |draft| draft.update(&path(layer), &map(&keys))).unwrap()
}

#[expect(clippy::needless_pass_by_value, reason = "it reads better in a test")]
pub(crate) fn add(design: &Design, by: &Author, layer: Json) -> Done {
    let page = design.now().doc.pages()[0].id.into();
    let insert = |draft: &mut Draft| draft.insert_json(&page, At::End, &layer).map(drop);
    edit(design, by, insert).unwrap()
}

/// What a layer says about a key.
pub(crate) fn get(doc: &Document, layer: &str, key: Key) -> Json {
    let layer = doc.layer(layer.parse().unwrap()).expect("a layer");
    layer.to_json().remove(&key.to_string()).unwrap_or_default()
}

/// Changes a file the way another program does.
pub(crate) fn change_file(path: &Path, from: &str, to: &str) {
    let text = fs::read_to_string(path).unwrap();
    let new = text.replace(from, to);
    assert_ne!(new, text, "{from} should be in it");
    fs::write(path, new).unwrap();
}
