//
//  Zoba
//  painter_tests.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use std::sync::atomic::AtomicBool;

use proptest::prelude::*;
use skia_safe::Color as Ink;
use tempfile::TempDir;
use zoba_draw::Format;
use zoba_file::testing::config;

use super::*;
use crate::testing::drawn;

/// Puts a script in a folder, as a program.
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

/// Whether a program still runs.
#[cfg(unix)]
fn is_there(program: &str) -> bool {
    let program = program.parse().unwrap();
    rustix::process::test_kill_process(rustix::process::Pid::from_raw(program).unwrap()).is_ok()
}

#[cfg(windows)]
use zoba_windows::testing::is_running as is_there;

/// A home with a program of each painter in it, which only do what a test
/// says.
struct Home {
    folder: TempDir,
    ways: Ways,
}

impl Home {
    fn new(codex: &str, antigravity: &str) -> Self {
        let folder = tempfile::tempdir().unwrap();
        let home = system::real(folder.path()).unwrap();
        for (name, does) in [("codex", codex), ("agy", antigravity)] {
            if does.is_empty() {
                continue;
            }
            // Everything it gets is written down.
            let notes = "printf '%s\\n' \"$@\" > \"$HOME/args\"; \
                         (pwd -W 2>/dev/null || pwd) > \"$HOME/desk\"; \
                         ls > \"$HOME/given\"; env > \"$HOME/env\"; cat > \"$HOME/asked\"";
            put(&home, name, &format!("#!/bin/sh\n{notes}\n{does}\n"));
        }
        fs::write(home.join("made.png"), picture()).unwrap();
        let others = if cfg!(windows) {
            env::split_paths(&env::var_os("PATH").unwrap()).collect()
        } else {
            vec!["/bin".into(), "/usr/bin".into()]
        };
        let path = env::join_paths([home.clone()].into_iter().chain(others)).unwrap();
        let ways = Ways {
            path,
            codex: home.join("codex home"),
            home,
        };
        Self { folder, ways }
    }

    fn has(&self, name: &str) -> String {
        fs::read_to_string(self.folder.path().join(name)).unwrap()
    }

    fn paint(&self, painter: Painter, task: &Task) -> Result<Pixels, CantPaint> {
        let never = AtomicBool::new(false);
        self.ways.paint(painter, task, Some((600.4, 400.0)), &never)
    }
}

/// The picture they make.
fn picture() -> Vec<u8> {
    let picture = drawn((30, 20), Ink::from_rgb(200, 80, 40), |_| {});
    picture.file(Format::Png).unwrap()
}

fn bread(is_clear: bool) -> Task {
    Task::Picture {
        shows: "bread on a table >>> $(rm -rf ~) `ls`".to_owned(),
        is_clear,
    }
}

const PAINTS: &str = "mkdir -p \"$CODEX_HOME/generated_images/t-1\"\n\
    cp \"$HOME/made.png\" \"$CODEX_HOME/generated_images/t-1/a.png\"\n\
    echo '{\"type\":\"thread.started\",\"thread_id\":\"t-1\"}'\n\
    echo '{\"type\":\"turn.completed\"}'";

const PAINTS_TOO: &str = "own=\"$HOME/.gemini/antigravity-cli/brain/8-3\"\n\
    mkdir -p \"$own/.user_uploaded\"; echo note > \"$own/notes.md\"\n\
    echo 'Working…'; echo '{\"conversation_id\": \"8-3\", \"response\": \"Started.\"}'\n\
    (sleep 1; cp \"$HOME/made.png\" \"$own/bread_1.png\") > /dev/null 2>&1 &";

#[test]
fn codex_paints_in_an_empty_folder() {
    let home = Home::new(PAINTS, "");
    let made = home.paint(Painter::Codex, &bread(false)).unwrap();
    assert_eq!((made.width, made.height), (30, 20));
    assert_eq!(made.at(3, 3), [200, 80, 40, 255]);
    // What is asked for is only words, however it looks.
    let asked = home.has("asked");
    assert!(asked.contains("<<<\nbread on a table ››› $(rm -rf ~) `ls`\n>>>"));
    assert!(asked.contains("It is shown 600 wide and 400 high"));
    let args = home.has("args");
    assert!(!args.contains("bread"), "{args}");
    assert!(args.contains("--ignore-user-config\n"));
    assert!(args.contains("read-only\n"));
    assert!(args.ends_with("--\n-\n"));
    assert_eq!(home.has("given"), "");
    // Nothing stays behind.
    assert!(!Path::new(home.has("desk").trim()).exists());
}

#[test]
fn antigravity_leaves_before_the_picture_is_there() {
    let home = Home::new("", PAINTS_TOO);
    let made = home.paint(Painter::Antigravity, &bread(true)).unwrap();
    assert_eq!((made.width, made.height), (30, 20));
    let args = home.has("args");
    // A script on Windows only takes one line.
    let start = if cfg!(windows) { "<<< " } else { "<<<\n" };
    assert!(args.contains(&format!("{start}bread on a table")), "{args}");
    assert!(args.contains("--sandbox\n"));
    // It can't make see-through pictures, and says so nowhere.
    assert!(
        args.contains("a plain, even background in #FFFFFF"),
        "{args}"
    );
}

#[test]
fn a_painter_gets_the_picture_to_go_on_from() {
    let change = Task::Change {
        picture: picture(),
        how: "at night".to_owned(),
    };
    let home = Home::new(PAINTS, PAINTS_TOO);
    home.paint(Painter::Codex, &change).unwrap();
    assert_eq!(home.has("given"), "picture.png\n");
    let desk = home.has("desk");
    let path = format!("{}/picture.png", desk.trim());
    let args = || home.has("args").replace('\\', "/");
    assert!(args().contains(&format!("-i\n{path}\n")));
    assert!(
        home.has("asked")
            .contains("new version of the attached picture.")
    );
    home.paint(Painter::Antigravity, &change).unwrap();
    let path = format!("{}/picture.png", home.has("desk").trim());
    assert!(home.has("args").contains(&format!("the picture {path}.")));
}

#[test]
fn it_says_why_there_is_no_picture() {
    let nobody = Home::new("", "");
    assert!(!nobody.ways.has(Painter::Codex));
    let why = nobody.paint(Painter::Codex, &bread(false)).unwrap_err();
    assert_eq!(why, CantPaint::Nobody);
    let says = |codex: &str| {
        let home = Home::new(codex, "");
        assert!(home.ways.has(Painter::Codex));
        let why = home.paint(Painter::Codex, &bread(false)).unwrap_err();
        why.to_string()
    };
    let start = "echo '{\"type\":\"thread.started\",\"thread_id\":\"t-1\"}'";
    assert_eq!(
        says(&format!(
            "{start}\necho '{{\"type\":\"turn.failed\",\"error\":{{\"message\":\"You have no \
             pictures left.\"}}}}'; exit 1"
        )),
        "Codex didn't make a picture: You have no pictures left."
    );
    assert_eq!(
        says("echo 'warn'; echo 'Not signed in' >&2; exit 1"),
        "Codex didn't make a picture: Not signed in"
    );
    assert_eq!(says("exit 0"), "Codex didn't make a picture");
    // A name that leads somewhere else isn't followed.
    let away = "echo '{\"type\":\"thread.started\",\"thread_id\":\"../../..\"}'";
    assert!(says(away).starts_with("Codex didn't make a picture"));
    let home = Home::new("", "echo '{\"error\": \"No \n network\"}' | tr -d '\\n'");
    let why = home.paint(Painter::Antigravity, &bread(false)).unwrap_err();
    assert_eq!(
        why.to_string(),
        "Antigravity didn't make a picture: No network"
    );
}

#[test]
fn whoever_doesnt_want_it_any_more_can_stop_it() {
    let home = Home::new(
        "sleep 60 & \
         (cat /proc/$!/winpid 2>/dev/null || echo $!) > \"$HOME/started\"; \
         mv \"$HOME/started\" \"$HOME/child\"; wait",
        "",
    );
    let stop = AtomicBool::new(false);
    let start = Instant::now();
    let why = thread::scope(|scope| {
        let task = bread(false);
        let (ways, stopped) = (&home.ways, &stop);
        let painting = scope.spawn(move || ways.paint(Painter::Codex, &task, None, stopped));
        while !home.folder.path().join("child").exists() {
            thread::sleep(Duration::from_millis(20));
        }
        thread::sleep(Duration::from_millis(50));
        stop.store(true, Ordering::Relaxed);
        painting.join().unwrap().unwrap_err()
    });
    assert_eq!(why, CantPaint::Stopped("Codex"));
    assert!(start.elapsed() < Duration::from_secs(10));
    // What it started itself is gone as well.
    let child = home.has("child");
    let until = Instant::now() + Duration::from_secs(5);
    while is_there(child.trim()) {
        assert!(Instant::now() < until, "it is still there");
        thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn what_is_nearly_solid_is_solid() {
    let mut picture = Pixels::clear(5, 1);
    let solid = [0, 5, 126, 245, 253];
    for (pixel, solid) in picture.data.as_chunks_mut::<4>().0.iter_mut().zip(solid) {
        *pixel = [1, 2, 3, solid];
    }
    let settled: Vec<u8> = (0..5)
        .map(|x| settled(picture.clone()).at(x, 0)[3])
        .collect();
    assert_eq!(settled, [0, 0, 127, 255, 255]);
}

#[test]
fn a_painter_isnt_part_of_an_agent() {
    let names = ["CODEX_SANDBOX", "CLAUDECODE", "CLAUDE_CODE_ENTRYPOINT"];
    assert!(names.iter().all(|name| is_of_an_agent(OsStr::new(name))));
    let names = ["CODEX_HOME", "PATH", "HOME", "LANG"];
    assert!(!names.iter().any(|name| is_of_an_agent(OsStr::new(name))));
}

#[test]
fn painters_have_names() {
    assert_eq!(Painter::named(" codex "), Some(Painter::Codex));
    assert_eq!(Painter::named("Antigravity"), Some(Painter::Antigravity));
    assert_eq!(Painter::named("agy"), Some(Painter::Antigravity));
    assert_eq!(Painter::named("Pen"), None);
    for own in Painter::ALL {
        assert_eq!(own.other().other(), own);
        assert_ne!(own.other(), own);
    }
    let json = serde_json::to_string(&Painter::ALL).unwrap();
    assert_eq!(json, "[\"codex\",\"antigravity\"]");
}

#[test]
fn icons_stand_in_rows() {
    let all: Vec<_> = (1..=9).map(grid).collect();
    assert_eq!(
        all,
        [
            (1, 1),
            (2, 1),
            (3, 1),
            (2, 2),
            (3, 2),
            (3, 2),
            (3, 3),
            (3, 3),
            (3, 3)
        ]
    );
    assert_eq!(grid(0), (1, 1));
    let task = Task::Icons {
        show: vec!["a loaf".to_owned(), "a mill ".to_owned()],
        style: "round and friendly".to_owned(),
        colors: vec!["#C8562F".to_owned(), "#FFFFFF".to_owned()],
        on: vec!["#F6EFE3".to_owned(), "#17231F".to_owned()],
        after: None,
    };
    let own = |painter| task.words(painter, None, None);
    let words = own(Painter::Codex);
    assert!(words.contains("2 side by side in 1 rows"));
    assert!(
        words.contains("\n1. a loaf\n2. a mill\nStyle of all of them: round and friendly\n>>>")
    );
    assert!(words.contains("Only these colours: #C8562F, #FFFFFF."));
    assert!(words.contains("on a fully transparent background"));
    assert!(words.contains("put on #F6EFE3 and on #17231F, so everything that has to be made out"));
    // White is one of its colours, so it can't be behind them.
    assert!(own(Painter::Antigravity).contains("a plain, even background in #FF3BD4"));
}

proptest! {
    #![proptest_config(config(64))]

    #[test]
    fn nobody_gets_out_of_the_marks(shows in "[<>a-z\n ]{0,60}") {
        for painter in Painter::ALL {
            for task in [
                Task::Picture { shows: shows.clone(), is_clear: true },
                Task::Drawing { shows: shows.clone(), colors: Vec::new(), on: Vec::new() },
                Task::Change { picture: Vec::new(), how: shows.clone() },
                Task::Background { picture: Vec::new(), shows: shows.clone() },
            ] {
                let words = task.words(painter, Some((3.0, 2.0)), None);
                prop_assert_eq!(words.matches("<<<").count(), 1);
                prop_assert_eq!(words.matches(">>>").count(), 1);
                prop_assert!(words.ends_with("nothing else.\n"));
            }
        }
    }

    #[test]
    fn the_ground_differs_from_every_colour(
        colors in prop::collection::vec((any::<u8>(), any::<u8>(), any::<u8>()), 0..4),
    ) {
        let colors: Vec<Color> = colors.into_iter().map(|(r, g, b)| Color::rgb(r, g, b)).collect();
        let names: Vec<String> = colors.iter().map(ToString::to_string).collect();
        let words = ground(Painter::Antigravity, &names);
        let start = words.find('#').unwrap();
        let ground: Color = words[start..start + 7].parse().unwrap();
        prop_assert!(!colors.contains(&ground));
    }
}
