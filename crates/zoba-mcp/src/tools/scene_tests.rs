//
//  Zoba
//  scene_tests.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use std::time::Instant;

use serde_json::json;
use zoba_image::{Painter, Photo, Shelf};

use crate::{
    Agent,
    testing::{Asks as _, HOME, Office, button, drawn, pictures, png, screen, workshop},
};

/// A design with a component, some photos, and a painter who has to wait.
fn shop() -> (Office, zoba_engine::Design, Agent) {
    let web = Shelf::default().photos(&[Photo {
        title: "Bread",
        size: (3_000, 2_000),
        licence: "CC0",
        file: drawn((300, 200), "#C08040", &[]),
    }]);
    let [button, pay] = button();
    let painters = [(Painter::Codex, png(300, 200))];
    let (office, design, agent) = workshop(&[screen(), button, pay], web, &painters);
    office.hold(true);
    (office, design, agent)
}

const HERO: &str = "insert({type: 'rect', name: 'Hero', x: 0, y: 600, w: 300, h: 200, fill: ";

#[test]
fn a_picture_of_the_design_waits_for_photos() {
    let (_office, _, agent) = shop();
    agent.run(&format!("{HERO}{{photo: 'bread'}}}})"));
    let shot = agent.ask("screenshot", json!({"file": HOME, "layers": ["Hero"]}));
    assert_eq!(pictures(&shot)[0].at(50, 50), "#C08040");
    assert!(
        !shot.words().contains("Still on their way"),
        "{}",
        shot.words()
    );
}

#[test]
fn it_doesnt_wait_for_painters_and_says_so() {
    let (office, _, agent) = shop();
    agent.run(&format!("{HERO}{{new: 'a loaf'}}}})"));
    let start = Instant::now();
    let said = agent.told("screenshot", json!({"file": HOME, "layers": ["Hero"]}));
    let line =
        "Still on their way, with stand-ins in their places so far:\n- the picture of “a loaf”";
    assert!(said.contains(line), "{said}");
    // The page has it too, and another screen hasn't.
    let said = agent.told("screenshot", json!({"file": HOME}));
    assert!(said.contains(line), "{said}");
    let said = agent.told("screenshot", json!({"file": HOME, "layers": ["Home"]}));
    assert!(!said.contains("Still on their way"), "{said}");
    // Neither had an earlier version.
    let said = agent.told(
        "screenshot",
        json!({"file": HOME, "version": 1, "layers": ["Home"]}),
    );
    assert!(!said.contains("Still on their way"), "{said}");
    assert!(start.elapsed().as_secs() < 8, "{:?}", start.elapsed());
    office.hold(false);
}

#[test]
fn a_stand_in_inside_a_component_is_seen_where_that_is_used() {
    let (office, _, agent) = shop();
    agent.run("update('Button', {fill: {new: 'paper'}})");
    let said = agent.told("screenshot", json!({"file": HOME, "layers": ["Pay rent"]}));
    assert!(said.contains("- the picture of “paper”"), "{said}");
    office.hold(false);
}

#[test]
fn files_wait_for_whatever_is_coming() {
    let (office, design, agent) = shop();
    agent.run(&format!("{HERO}{{new: 'a loaf'}}}})"));
    let said = std::thread::scope(|scope| {
        let args = json!({"file": HOME, "layers": ["Hero"], "to": "hero.png"});
        let written = scope.spawn(|| agent.told("export", args));
        std::thread::sleep(std::time::Duration::from_millis(300));
        assert!(!office.at("hero.png").exists());
        office.hold(false);
        written.join().unwrap()
    });
    assert!(!said.contains("stand-in"), "{said}");
    assert!(office.at("hero.png").exists());
    assert_eq!(office.desk.easel().under_way(&design), []);
}
