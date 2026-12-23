//
//  Zoba
//  library_tests.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for the library.

#![allow(clippy::unwrap_used, reason = "tests may be blunt")]

use std::time::Instant;

use tempfile::{TempDir, tempdir};

use super::*;
use crate::server::Server;

const A_WHILE: Duration = Duration::from_secs(20);

/// Tries again soon, so tests don't take long.
fn open(folder: &TempDir, server: &Server) -> Library {
    let patience = (Duration::from_millis(20), Duration::from_millis(50));
    Library::with(folder.path().to_owned(), server.site(), patience)
}

fn until(what: impl Fn() -> bool) -> bool {
    let end = Instant::now() + A_WHILE;
    while Instant::now() < end {
        if what() {
            return true;
        }
        thread::sleep(Duration::from_millis(5));
    }
    false
}

#[test]
fn a_family_is_fetched_the_first_time_it_is_used() {
    let (folder, server) = (tempdir().unwrap(), Server::start());
    server.offer("Space Grotesk", &["SpaceGrotesk-VariableFont_wght.ttf"]);
    let library = open(&folder, &server);
    let fonts = library.fonts();
    let before = fonts.version();
    assert!(fonts.has("Space Grotesk"), "it is on its way");
    assert!(fonts.wait(A_WHILE));
    assert!(fonts.version() > before && fonts.missing().is_empty());
    let kept = folder.path().join("Space Grotesk");
    assert!(kept.join("SpaceGrotesk-VariableFont_wght.ttf").exists());
    assert!(kept.join("OFL.txt").exists() && !kept.join("README.txt").exists());

    // The next time it is there at once, and nobody is asked.
    let asked = server.times("/");
    let library = open(&folder, &server);
    assert!(library.fonts().has("space grotesk"));
    assert!(library.fonts().coming().is_empty());
    assert_eq!(server.times("/"), asked);
}

#[test]
fn a_family_is_kept_under_its_own_name() {
    let (folder, server) = (tempdir().unwrap(), Server::start());
    server.offer("Geist", &["Geist-VariableFont_wght.ttf"]);
    let library = open(&folder, &server);
    assert!(library.fonts().has("Geist Sans"));
    assert!(library.fonts().wait(A_WHILE));
    assert!(library.fonts().missing().is_empty());
    assert!(folder.path().join("Geist").exists());
    assert_eq!(library.name("Geist Sans").as_deref(), Some("Geist"));
    assert_eq!(&*library.search("geist", 1)[0].name, "Geist");
}

#[test]
fn without_a_network_it_keeps_trying() {
    let (folder, server) = (tempdir().unwrap(), Server::start());
    server.put("/family?family=Lora", 503, b"");
    let library = open(&folder, &server);
    let fonts = library.fonts();
    // It may already have given up by the time this is answered.
    let _ = fonts.has("Lora");
    assert!(fonts.wait(A_WHILE), "nobody waits for a network");
    assert_eq!(fonts.missing(), [Arc::from("Lora")]);
    assert!(until(|| server.times("/family") > 3));
    server.offer("Lora", &["Lora-VariableFont_wght.ttf"]);
    assert!(until(|| fonts.missing().is_empty()));
}

#[test]
fn a_family_that_is_gone_is_asked_for_once() {
    let (folder, server) = (tempdir().unwrap(), Server::start());
    server.put("/family?family=Lora", 200, b"{}");
    let library = open(&folder, &server);
    let _ = library.fonts().has("Lora");
    assert!(library.fonts().wait(A_WHILE));
    thread::sleep(Duration::from_millis(150));
    assert_eq!(server.times("/family"), 1);
    assert_eq!(library.fonts().missing(), [Arc::from("Lora")]);
}

#[test]
fn a_newer_list_is_fetched_for_a_name_nobody_knows() {
    let (folder, server) = (tempdir().unwrap(), Server::start());
    let families: Vec<_> = (0..1500)
        .map(|at| {
            serde_json::json!({"family": format!("Brand New {at}"), "category": "Serif",
                "fonts": {"400": {}}, "axes": [], "popularity": at})
        })
        .collect();
    let list = serde_json::json!({"familyMetadataList": families});
    server.put("/list", 200, list.to_string().as_bytes());
    server.offer("Brand New 7", &["BrandNew-Regular.ttf"]);
    let library = open(&folder, &server);
    // It can already be here by the time this is answered.
    let _ = library.fonts().has("Brand New 7");
    assert!(until(|| library.fonts().missing().is_empty()));
    // It is only fetched once a month, whatever else is missing.
    assert!(!library.fonts().has("My Company Sans"));
    thread::sleep(Duration::from_millis(100));
    assert_eq!(server.times("/list"), 1);
    assert_eq!(
        server.times("/family?family=My"),
        0,
        "no name leaves this Mac"
    );
    let library = open(&folder, &server);
    assert_eq!(
        library.search("", 5000).len(),
        1500,
        "the newer list is kept"
    );
}

#[test]
fn nothing_is_left_running_once_the_fonts_are_gone() {
    let (folder, server) = (tempdir().unwrap(), Server::start());
    let library = open(&folder, &server);
    let shared = library.shared.clone();
    drop(library);
    assert!(until(|| Arc::strong_count(&shared) == 1));
}

#[test]
fn a_folder_that_cannot_be_written_still_gives_fonts() {
    let (folder, server) = (tempdir().unwrap(), Server::start());
    server.offer("Lora", &["Lora-VariableFont_wght.ttf"]);
    let blocked = folder.path().join("a file");
    fs::write(&blocked, "in the way").unwrap();
    let library = Library::open_from(blocked, server.site());
    assert!(library.fonts().has("Lora"));
    assert!(library.fonts().wait(A_WHILE) && library.fonts().missing().is_empty());
    assert!(Library::open(folder.path()).fonts().has("Inter"));
}
