//
//  Zoba
//  killed.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Kills Zoba in the middle of its work, 200 times, and checks that nothing
//! it had confirmed is missing.
//!
//! The test starts itself again as another process. That one opens a design,
//! changes and saves it as fast as it can, and says each version it has
//! confirmed. This one kills it at a random moment. Sometimes another program
//! changes the file too, before Zoba is back or while it works.
#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "a test that breaks should fail"
)]

use std::{
    env, fs,
    hash::{DefaultHasher, Hash, Hasher},
    io::{BufRead, BufReader, Write},
    path::Path,
    process::{Command, Stdio},
    thread,
    time::Duration,
};

use serde_json::{Value as Json, json};
use zoba_doc::{At, Document, Draft, Users};
use zoba_engine::{Author, Clock, Design, Engine, Notice, Places};
use zoba_file::{Asset, Id, IdMaker, Layer};

/// Says which folder to work in, and that this is the one to be killed.
const FOLDER: &str = "ZOBA_KILLED_FOLDER";
/// The last version that was confirmed the time before.
const CONFIRMED: &str = "ZOBA_KILLED_CONFIRMED";
/// The layer that another program added since.
const THEIRS: &str = "ZOBA_KILLED_THEIRS";
/// What day it is, when days go by quickly.
const TODAY: &str = "ZOBA_KILLED_TODAY";
const LANES: u64 = 8;
const KILLS: u64 = 25;
/// How often a design is killed before the next one is started. The first
/// change is a moment of its own, because there is no history yet.
const LIVES: u64 = 5;
const A_DAY: i64 = 86_400;
/// Noon on 23 December 2026, in seconds.
const NOON: i64 = 1_798_026_000;

/// A number for everything a design shows. A picture that nothing uses any
/// more stays in the history, but not in the file.
fn sum(doc: &Document) -> u64 {
    let mut sum = DefaultHasher::new();
    let used = doc.references().assets;
    zoba_file::write(&doc.to_file(|id| used.contains(id))).hash(&mut sum);
    sum.finish()
}

fn say(word: &str, revision: u64, doc: &Document) {
    let mut out = std::io::stdout().lock();
    writeln!(out, "zoba {word} {revision} {}", sum(doc)).unwrap();
    out.flush().unwrap();
}

fn given<T: std::str::FromStr>(name: &str) -> Option<T> {
    env::var(name).ok()?.parse().ok()
}

/// Opens the design in a folder and works on it until it is killed.
fn work(folder: &Path) -> ! {
    let places = Places {
        data: folder.join("Zoba"),
        cache: folder.join("Cache"),
        backups: None,
        designs: folder.to_owned(),
        trash: Places::in_home(folder).trash,
    };
    let clock = given(TODAY).map_or_else(Clock::default, |day: i64| {
        Clock::stopped_at(NOON + day * A_DAY)
    });
    let engine = Engine::start(places, clock.clone()).unwrap();
    let path = folder.join("bills.zob");
    let user = Author::User;
    let design = if path.exists() {
        engine.open(&path, &user).unwrap()
    } else {
        engine.create(&path, None, &user).unwrap()
    };
    let now = design.now();
    say("opened", now.revision, &now.doc);
    let confirmed = given(CONFIRMED).unwrap();
    let before = design.version(confirmed).unwrap();
    say("knows", confirmed, &before);
    look_through(&design, confirmed, &before);
    let agent = engine.join("Claude");
    loop {
        let by = [&user, agent.author()][fastrand::usize(..2)];
        design.look(by);
        match fastrand::u8(..13) {
            0 => drop(design.undo(by)),
            1 => drop(design.redo(by)),
            2 => design.save().unwrap(),
            3 => {
                change_file(&path);
                design.save().unwrap();
            }
            4 => {
                engine.tend();
            }
            5 if clock.is_stopped() => clock.advance(A_DAY * 1_000),
            _ => change(&design, by),
        }
        let now = design.now();
        say("made", now.revision, &now.doc);
    }
}

/// Checks that everything in the last confirmed version is still there, next
/// to what another program did since.
fn look_through(design: &Design, confirmed: u64, before: &Document) {
    let notices = design.notices();
    assert!(!notices.contains(&Notice::NewHistory), "{notices:?}");
    let now = design.now().doc;
    if let Some(theirs) = given::<Id>(THEIRS) {
        assert!(now.layer(theirs).is_some(), "what they added is gone");
    }
    let since = design.history(None, 100).into_iter();
    let ours = since
        .take_while(|version| version.revision > confirmed)
        .filter_map(|version| version.note)
        .filter(|note| !matches!(note.by, Author::Outside | Author::Zoba))
        .count();
    // One more may have been written down before it was confirmed.
    assert!(ours <= 1, "{ours} changes were never confirmed");
    if ours == 1 {
        return;
    }
    for layer in before.layers() {
        let was = keys(layer);
        let mut there = keys(now.layer(layer.id).expect("a layer is gone"));
        if there["x"] != was["x"] {
            // They may move what nobody had moved here since the last save.
            assert!(there["x"].as_f64().is_some_and(|x| x < 0.0), "{there}");
            let mut places = there["name"].as_str().unwrap_or_default().split(' ');
            let from = was["x"].to_string();
            assert!(places.any(|place| place == from), "{there}");
            there["x"] = was["x"].clone();
        }
        // Only they give names.
        there["name"] = was["name"].clone();
        assert_eq!(there, was);
    }
}

/// What a layer says, with these keys even when it doesn't have them.
fn keys(layer: &Layer) -> Json {
    let mut keys = layer.to_json();
    for key in ["x", "name"] {
        keys.entry(key).or_insert(Json::Null);
    }
    Json::Object(keys)
}

/// Changes the file the way another program does. Gives the layer it adds.
fn change_file(path: &Path) -> Id {
    let text = fs::read_to_string(path).unwrap();
    let doc = Document::from_file(zoba_file::read(&text).unwrap().file);
    let mut draft = Draft::with_ids(&doc, IdMaker::default());
    let page = doc.pages()[0].id.into();
    let layer = json!({"type": "ellipse", "name": "Theirs"});
    let added = draft.insert_json(&page, At::End, &layer).unwrap();
    let layers: Vec<_> = doc.layers().collect();
    if !layers.is_empty() {
        let layer = layers[fastrand::usize(..layers.len())];
        let was = keys(layer);
        // Its name says everywhere it has been.
        let name = format!("{} {}", was["name"].as_str().unwrap_or_default(), was["x"]);
        let keys = json!({"x": -f64::from(fastrand::u16(1..)), "name": name});
        draft
            .update(&layer.id.into(), keys.as_object().unwrap())
            .unwrap();
    }
    let new = zoba_file::write(&draft.finish().0.to_file(|_| true));
    let beside = path.with_extension("theirs");
    fs::write(&beside, new).unwrap();
    fs::rename(&beside, path).unwrap();
    added
}

/// Adds, changes or removes something.
fn change(design: &Design, by: &Author) {
    design
        .edit(by, "Changed it", |now| {
            let mut draft = Draft::with_ids(&now.doc, IdMaker::default());
            let layers: Vec<Id> = now.doc.layers().map(|layer| layer.id).collect();
            let page = now.doc.pages()[0].id.into();
            match fastrand::u8(..6) {
                0 if !layers.is_empty() => {
                    let layer = layers[fastrand::usize(..layers.len())];
                    draft.remove(&layer.into(), Users::Detach)?;
                }
                1 | 2 if !layers.is_empty() => {
                    let layer = layers[fastrand::usize(..layers.len())];
                    let keys = json!({"x": fastrand::u32(..900), "opacity": 0.5});
                    draft.update(&layer.into(), keys.as_object().unwrap())?;
                }
                3 => {
                    let bytes = fastrand::u64(..).to_le_bytes().repeat(400);
                    let photo = Asset::picture("photo.png", "image/png", (1, 1), bytes);
                    let fill = json!({"paint": "image", "asset": photo.id.as_str()});
                    draft.add_asset(photo);
                    let layer = json!({"type": "rect", "w": 40, "h": 40, "fill": fill});
                    draft.insert_json(&page, At::Start, &layer)?;
                }
                _ => {
                    let children: Vec<_> = (0..fastrand::u8(..30))
                        .map(|at| json!({"type": "text", "text": format!("Bill {at}")}))
                        .collect();
                    let layer = json!({"type": "frame", "name": "List", "children": children});
                    draft.insert_json(&page, At::End, &layer)?;
                }
            }
            Ok::<_, zoba_doc::EditError>(draft.finish().0)
        })
        .expect("they looked before");
}

/// What the other process says: a word, a version and what it held.
fn heard(line: &str) -> Option<(&str, u64, u64)> {
    // The last line may have been cut short.
    let mut words = line.strip_prefix("zoba ")?.strip_suffix('\n')?.split(' ');
    let (word, revision, sum) = (words.next()?, words.next()?, words.next()?);
    Some((word, revision.parse().ok()?, sum.parse().ok()?))
}

/// Starts the other process again and again, with a new folder every now and
/// then. Gives how many changes were made.
fn lane(number: u64) -> u64 {
    let mut folder = tempfile::tempdir().unwrap();
    let mut random = fastrand::Rng::with_seed(number);
    let mut last: Option<(u64, u64)> = None;
    let mut today = 0;
    let mut changes = 0;
    for round in 0..KILLS {
        if round % LIVES == 0 {
            folder = tempfile::tempdir().unwrap();
            last = None;
        }
        let file = folder.path().join("bills.zob");
        let theirs = (file.exists() && random.u8(..3) == 0).then(|| change_file(&file));
        let mut command = Command::new(env::current_exe().unwrap());
        command
            .args(["--exact", "nothing_confirmed_is_lost", "--nocapture"])
            .env(FOLDER, folder.path())
            .env(CONFIRMED, last.map_or(0, |last| last.0).to_string())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        if let Some(theirs) = theirs {
            command.env(THEIRS, theirs.as_str());
        }
        if number.is_multiple_of(2) {
            // More than any life lasts, and enough for tidying up.
            today += random.i64(5..20);
            command.env(TODAY, today.to_string());
        }
        let mut child = command.spawn().unwrap();
        let mut out = BufReader::new(child.stdout.take().unwrap());
        let mut lines = Vec::new();
        let mut line = String::new();
        // It has to get to work before it can be stopped in the middle.
        while out.read_line(&mut line).unwrap() > 0 {
            let working = line.starts_with("zoba made");
            lines.push(std::mem::take(&mut line));
            if working {
                break;
            }
        }
        // Half of the time it is stopped in one of its first changes.
        let longest = if random.bool() { 60_000 } else { 3_000 };
        let wait = Duration::from_micros(random.u64(..longest));
        let killer = thread::spawn(move || {
            thread::sleep(wait);
            child.kill().unwrap();
            child.wait_with_output().unwrap().stderr
        });
        while out.read_line(&mut line).unwrap() > 0 {
            lines.push(std::mem::take(&mut line));
        }
        let complaints = String::from_utf8(killer.join().unwrap()).unwrap();
        let heard: Vec<_> = lines.iter().filter_map(|line| heard(line)).collect();
        let first = heard.first();
        let what = format!("lane {number}, round {round}, {last:?} then {first:?}: {complaints}");
        assert!(heard.len() > 2, "{what}");
        assert!(complaints.is_empty(), "{what}");

        let (word, opened, sum) = heard[0];
        assert_eq!(word, "opened", "{what}");
        // Before the first change, the file is all there is.
        if let Some((revision, confirmed)) = last.filter(|last| last.0 > 0) {
            assert!(opened >= revision, "{what}");
            assert!(opened > revision || sum == confirmed, "{what}");
            assert_eq!(heard[1], ("knows", revision, confirmed), "{what}");
        }
        let (_, revision, sum) = *heard.last().unwrap();
        changes += revision - opened;
        last = Some((revision, sum));
    }
    changes
}

#[test]
fn nothing_confirmed_is_lost() {
    if let Some(folder) = env::var_os(FOLDER) {
        work(Path::new(&folder));
    }
    let lanes: Vec<_> = (0..LANES)
        .map(|number| thread::spawn(move || lane(number)))
        .collect();
    let mut changes = 0;
    for lane in lanes {
        changes += lane.join().expect("nothing is missing");
    }
    println!("killed {} times during {changes} changes", LANES * KILLS);
    // A busy computer gets less done in the time there is.
    assert!(changes > KILLS, "it hardly got to do anything");
}
