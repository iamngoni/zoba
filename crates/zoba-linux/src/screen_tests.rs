//
//  Zoba
//  screen_tests.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for which screen is chosen, with stand-ins for those that answer.

use std::{
    cell::Cell,
    fs,
    io::{Read as _, Write as _},
    net::TcpListener,
    os::unix::net::UnixListener,
    time::Instant,
};

use proptest::{prelude::*, test_runner::RngSeed};
use tempfile::{TempDir, tempdir};

use super::*;

fn named(all: &[(&str, &str)]) -> Named {
    Named::read(|name| {
        let own = all.iter().find(|(own, _)| *own == name);
        own.map(|(_, own)| own.into())
    })
}

/// One message as Wayland writes it.
fn message(object: u32, kind: u32, body: &[u8]) -> Vec<u8> {
    let size = u32::try_from(8 + body.len()).unwrap();
    let mut all = [object.to_ne_bytes(), (size << 16 | kind).to_ne_bytes()].concat();
    all.extend(body);
    all
}

/// A Wayland that says it has these, and nothing more.
fn wayland(has: &'static [(&str, u32)]) -> (TempDir, Named) {
    let kept = tempdir().unwrap();
    let listener = UnixListener::bind(kept.path().join("wayland-7")).unwrap();
    thread::spawn(move || {
        let (mut line, _) = listener.accept().unwrap();
        // It is asked for the list as 2, and to say when that was all as 3.
        let mut asked = [0; 24];
        line.read_exact(&mut asked).unwrap();
        let mut said = Vec::new();
        for (at, (name, version)) in (1_u32..).zip(has) {
            let long = u32::try_from(name.len() + 1).unwrap();
            let mut body = [at.to_ne_bytes(), long.to_ne_bytes()].concat();
            body.extend(name.as_bytes());
            body.resize(8 + long.next_multiple_of(4) as usize, 0);
            body.extend(version.to_ne_bytes());
            said.extend(message(2, 0, &body));
        }
        said.extend(message(3, 0, &0_u32.to_ne_bytes()));
        said.extend(message(1, 1, &3_u32.to_ne_bytes()));
        line.write_all(&said).unwrap();
        // It stays until it is left.
        drop(line.read_to_end(&mut Vec::new()));
    });
    let run = kept.path().to_str().unwrap();
    let named = named(&[("WAYLAND_DISPLAY", "wayland-7"), ("XDG_RUNTIME_DIR", run)]);
    (kept, named)
}

/// An X11 that turns everybody away.
fn closed_x11() -> String {
    let listener = loop {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        if listener.local_addr().unwrap().port() >= 6000 {
            break listener;
        }
    };
    let port = listener.local_addr().unwrap().port();
    thread::spawn(move || {
        for line in listener.incoming() {
            let mut line = line.unwrap();
            let mut asked = [0; 12];
            line.read_exact(&mut asked).unwrap();
            // It failed, for a reason of four letters, by version 11.0.
            line.write_all(&[0, 4, 11, 0, 0, 0, 1, 0]).unwrap();
            line.write_all(b"away").unwrap();
        }
    });
    format!("127.0.0.1:{}", port - 6000)
}

#[test]
fn a_wayland_that_has_what_a_window_needs_works() {
    let (_kept, own) = wayland(&[
        ("wl_compositor", 6),
        ("wl_shm", 1),
        ("wl_seat", 9),
        ("xdg_wm_base", 6),
        ("wl_output", 4),
    ]);
    assert_eq!(own.find(), Ok(Screen::Wayland));
}

#[test]
fn a_path_to_it_needs_no_folder() {
    let (kept, _) = wayland(&ON_WAYLAND);
    let path = kept.path().join("wayland-7");
    let own = named(&[("WAYLAND_DISPLAY", path.to_str().unwrap())]);
    assert_eq!(own.find(), Ok(Screen::Wayland));
    assert!(!named(&[("WAYLAND_DISPLAY", "wayland-7")]).wayland_answers());
}

#[test]
fn a_wayland_without_a_seat_or_with_an_old_one_does_not() {
    let (_kept, own) = wayland(&[("wl_compositor", 6), ("wl_shm", 1), ("xdg_wm_base", 6)]);
    assert!(own.find().is_err());
    let (_kept, own) = wayland(&[
        ("wl_compositor", 6),
        ("wl_shm", 1),
        ("wl_seat", 4),
        ("xdg_wm_base", 6),
    ]);
    assert!(own.find().is_err());
}

#[test]
fn what_is_left_of_one_that_is_gone_does_not_answer() {
    let kept = tempdir().unwrap();
    let path = kept.path().join("wayland-7");
    drop(UnixListener::bind(&path).unwrap());
    assert!(path.exists());
    let path = path.to_str().unwrap();
    // Both names can be a path.
    let own = named(&[("WAYLAND_DISPLAY", path), ("DISPLAY", path)]);
    let why = own.find().unwrap_err();
    assert_eq!(
        why.to_string(),
        format!("no screen that it can use answers at WAYLAND_DISPLAY={path} or DISPLAY={path}")
    );
    fs::remove_file(path).unwrap();
    assert_eq!(own.find(), Err(why));
}

#[test]
fn an_x11_that_turns_this_away_can_take_the_app_of_its_own_desktop() {
    let display = closed_x11();
    let own = named(&[("DISPLAY", &display)]);
    assert!(own.find().is_err());
    let other = Named::elsewhere(|name| (name == "DISPLAY").then(|| display.clone().into()));
    assert_eq!(other.find(), Ok(Screen::X11));
}

#[test]
fn nothing_is_named_when_it_is_empty() {
    let own = named(&[("WAYLAND_DISPLAY", ""), ("DISPLAY", "")]);
    assert_eq!(own, Named::default());
    let why = own.find().unwrap_err().to_string();
    assert_eq!(why, "neither WAYLAND_DISPLAY nor DISPLAY says where");
    assert!(!own.wayland_answers() && !own.x11_answers());
}

#[test]
fn one_that_never_answers_is_not_waited_for() {
    let kept = tempdir().unwrap();
    let path = kept.path().join("silent");
    let _listener = UnixListener::bind(&path).unwrap();
    let own = named(&[("WAYLAND_DISPLAY", path.to_str().unwrap())]);
    let since = Instant::now();
    assert!(!in_time(Duration::from_millis(50), move || own.wayland_answers()));
    assert!(since.elapsed() < PATIENCE);
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 128,
        rng_seed: RngSeed::Fixed(24),
        ..ProptestConfig::default()
    })]

    /// Wayland when it works, else X11 when that does, and nobody is asked who
    /// isn't named.
    #[test]
    fn the_first_that_is_named_and_answers_is_chosen(
        has_wayland: bool, has_x11: bool, wayland: bool, x11: bool,
    ) {
        let own = Named {
            wayland: has_wayland.then(|| "wayland-0".into()),
            x11: has_x11.then(|| ":0".into()),
            ..Named::default()
        };
        let asked = Cell::new((false, false));
        let found = own.choose(
            || { asked.set((true, asked.get().1)); wayland },
            || { asked.set((asked.get().0, true)); x11 },
        );
        let wayland = has_wayland && wayland;
        prop_assert_eq!(asked.get(), (has_wayland, has_x11 && !wayland));
        match found {
            Ok(Screen::Wayland) => prop_assert!(wayland),
            Ok(Screen::X11) => prop_assert!(!wayland && has_x11 && x11),
            Err(why) => {
                prop_assert!(!(wayland || has_x11 && x11));
                let said = why.to_string();
                prop_assert_eq!(said.contains("wayland-0"), has_wayland);
                prop_assert_eq!(said.contains(" DISPLAY=:0") , has_x11);
            }
        }
    }
}
