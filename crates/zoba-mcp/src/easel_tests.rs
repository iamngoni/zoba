//
//  Zoba
//  easel_tests.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use std::fs;

use serde_json::{Value as Json, json};
use zoba_file::Id;
use zoba_image::{Painter, Photo, Shelf};

use super::*;
use crate::{
    Agent,
    testing::{Asks as _, HOME, LONG, Office, drawn, png, screen, workshop},
};

/// What a painter makes: a dot in the middle of nothing.
fn dot() -> Vec<u8> {
    drawn((300, 200), "#0000", &[(150.0, 100.0, 60.0, "#17231F")])
}

fn photo(title: &'static str, size: (u32, u32), color: &str) -> Photo {
    let side = |side: u32| i32::try_from(side / 10).unwrap();
    Photo {
        title,
        size,
        licence: "CC0",
        file: drawn((side(size.0), side(size.1)), color, &[]),
    }
}

/// A design with a hero, an agent, some photos, and a painter who waits until
/// they are told to go on.
fn shop() -> (Office, Design, Agent) {
    let web = Shelf::default().photos(&[
        photo("Bread wide", (3_000, 1_000), "#C08040"),
        photo("Bread high", (1_000, 3_000), "#4080C0"),
        photo("Bread square", (2_000, 2_000), "#40C080"),
    ]);
    let hero = json!({
        "id": "hero0001", "type": "rect", "name": "Hero", "x": 400, "y": 0, "w": 300, "h": 100,
        "radius": 12, "fill": "#CCCCCC",
    });
    let (office, design, agent) = workshop(&[screen(), hero], web, &[(Painter::Codex, dot())]);
    office.hold(true);
    (office, design, agent)
}

fn layer(design: &Design, id: &str) -> Json {
    let id: Id = id.parse().unwrap();
    design.now().doc.layer(id).unwrap().to_json().into()
}

/// What the hero is filled with.
fn fill(design: &Design) -> Json {
    layer(design, "hero0001")["fill"].clone()
}

fn is_stand_in(fill: &Json) -> bool {
    fill["asset"]
        .as_str()
        .is_some_and(|id| id.starts_with("wait-"))
}

/// Waits until something is so.
fn until(is_so: impl Fn() -> bool) {
    let end = std::time::Instant::now() + LONG;
    while !is_so() {
        assert!(std::time::Instant::now() < end, "it never was");
        thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn a_picture_belongs_to_the_change_it_was_wanted_in() {
    let (office, design, agent) = shop();
    agent.run("image('Hero', {new: 'a loaf'})");
    // Others go on while it is being made.
    agent.run("update('Rent', {text: 'Rent and water'})");
    assert!(is_stand_in(&fill(&design)));
    office.hold(false);
    office.land(&design);
    let there = fill(&design);
    assert!(
        there["asset"].as_str().unwrap().starts_with("a-loaf-"),
        "{there}"
    );
    // One step back is the text, and the next one is the picture with all of
    // the change it came with.
    let said = agent.told("history", json!({"file": HOME, "action": "undo"}));
    assert!(said.contains("Rent"), "{said}");
    assert_eq!(
        (layer(&design, "rent0001")["text"].clone(), fill(&design)),
        (json!("Rent"), there.clone())
    );
    agent.told("history", json!({"file": HOME, "action": "undo"}));
    assert_eq!(fill(&design), json!("#CCCCCC"));
    agent.told("history", json!({"file": HOME, "action": "redo"}));
    assert_eq!(fill(&design), there);
}

#[test]
fn a_picture_that_was_taken_back_comes_when_it_is_wanted_again() {
    let (office, design, agent) = shop();
    agent.run("image('Hero', {new: 'a loaf'})");
    // The painter is at work already.
    until(|| office.asked().len() == 1);
    agent.told("history", json!({"file": HOME, "action": "undo"}));
    office.hold(false);
    office.land(&design);
    assert_eq!(fill(&design), json!("#CCCCCC"));
    let said = agent.told("history", json!({"file": HOME, "action": "redo"}));
    assert!(!said.contains("What became of"), "{said}");
    until(|| !is_stand_in(&fill(&design)));
    assert!(
        fill(&design)["asset"]
            .as_str()
            .unwrap()
            .starts_with("a-loaf-")
    );
    // It was only painted once, and is still one step.
    assert_eq!(office.asked().len(), 1);
    agent.told("history", json!({"file": HOME, "action": "undo"}));
    assert_eq!(fill(&design), json!("#CCCCCC"));
}

#[test]
fn nobody_paints_what_nobody_wants_any_more() {
    let (office, design, agent) = shop();
    // Three painters at once are enough, so the fourth picture waits.
    for name in ["one", "two", "three", "four"] {
        agent.run(&format!(
            "insert({{type: 'rect', name: '{name}', w: 90, h: 60, fill: {{new: '{name}'}}}})"
        ));
    }
    until(|| office.asked().len() == 3);
    agent.run("remove('four')");
    office.hold(false);
    office.land(&design);
    assert_eq!(office.asked().len(), 3);
    let said = agent.told("read", json!({"file": HOME}));
    assert!(!said.contains("four"), "{said}");
}

#[test]
fn agents_hear_once_how_it_turned_out() {
    let (office, design, agent) = shop();
    let other = office.agent("Codex");
    other.told("read", json!({"file": HOME}));
    let said = agent.run("image('Hero', {new: 'a loaf'})");
    assert!(
        said.contains("Asked for") || said.contains("Changed 1"),
        "{said}"
    );
    assert!(
        said.contains("On their way:\n- the picture of “a loaf”: a minute or two"),
        "{said}"
    );
    let said = agent.told("read", json!({"file": HOME}));
    assert!(!said.contains("What became of"), "{said}");
    office.hold(false);
    office.land(&design);
    let said = agent.told("read", json!({"file": HOME}));
    let line = "What became of pictures you wanted:\n- The picture of “a loaf” is `a-loaf-";
    assert!(said.contains(line), "{said}");
    assert!(
        said.contains(", 300 × 200, in rect \"Hero\" (hero0001)"),
        "{said}"
    );
    let said = agent.told("read", json!({"file": HOME}));
    assert!(!said.contains("What became of"), "{said}");
    // Whoever didn't ask for it hears of it as a change, like any other.
    let said = other.told("read", json!({"file": HOME}));
    assert!(!said.contains("What became of"), "{said}");
    assert!(said.contains("Claude"), "{said}");
}

#[test]
fn each_place_gets_a_photo_of_its_own() {
    let (office, design, agent) = shop();
    agent.run(
        "insert({type: 'rect', name: 'A', w: 300, h: 100, fill: {photo: 'bread'}});
         insert({type: 'rect', name: 'B', w: 100, h: 300, fill: {photo: 'bread'}});
         insert({type: 'rect', name: 'C', w: 100, h: 100, fill: {photo: 'Bread '}});",
    );
    office.land(&design);
    let shown = || -> Vec<Json> {
        ["A", "B", "C", "D"]
            .iter()
            .filter_map(|name| {
                let doc = design.now().doc;
                let path = zoba_doc::Draft::new(&doc).find(name).ok()?;
                let layer = doc.layer(path.first())?.to_json();
                Some(layer["fill"]["asset"].clone())
            })
            .collect()
    };
    let doc = design.now().doc;
    let title = |id: &Json| {
        let id: AssetId = id.as_str().unwrap().parse().unwrap();
        credit(doc.asset(&id).unwrap()).unwrap().0
    };
    let titles: Vec<_> = shown().iter().map(title).collect();
    assert_eq!(
        titles,
        ["wide", "high", "square"].map(|own| format!("\"Bread {own}\" by Ana, CC0"))
    );
    // The place was only asked once, and there is nothing new left for a
    // fourth, so it is the one that suits it best.
    assert_eq!(office.web.count("rest.php"), 1);
    agent.run("insert({type: 'rect', name: 'D', w: 90, h: 280, fill: {photo: 'bread'}})");
    office.land(&design);
    assert_eq!(shown()[3], shown()[1]);
}

#[test]
fn somebody_can_choose_the_photo() {
    let (office, design, agent) = shop();
    let all = office
        .desk
        .easel()
        .search(zoba_image::Wanted::Photo, "bread")
        .unwrap();
    let third = all[2].found.title.clone();
    agent.run("image('Hero', {photo: 'bread', pick: 3})");
    office.land(&design);
    let said = agent.told("asset", json!({"file": HOME}));
    assert!(said.contains(&format!("\"{third}\" by Ana, CC0")), "{said}");
    let mut said = agent.run("image('Hero', {photo: 'bread', pick: 4})");
    office.land(&design);
    said += &agent.told("asset", json!({"file": HOME}));
    assert!(
        said.contains("There is no photo for “bread”: there are only 3 for \"bread\""),
        "{said}"
    );
}

#[test]
fn a_picture_that_cant_be_made_is_told_of() {
    let (office, design, agent) = shop();
    office.exhaust(true);
    office.hold(false);
    // On a slow computer the first answer says it already.
    let mut said = agent.run("image('Hero', {new: 'a loaf'})");
    office.land(&design);
    assert!(is_stand_in(&fill(&design)));
    said += &agent.told("check", json!({"file": HOME}));
    let line = "There is no picture of “a loaf”: Codex didn't make a picture: No more today";
    assert!(said.contains(line), "{said}");
    assert!(
        said.contains("- {\"new\":\"a loaf\"}, in rect \"Hero\" (hero0001)"),
        "{said}"
    );
    let said = agent.told(
        "export",
        json!({"file": HOME, "layers": ["Hero"], "to": "hero.png"}),
    );
    assert!(
        said.contains("is only a stand-in, whose picture isn't there"),
        "{said}"
    );
    // It can be asked for again.
    office.exhaust(false);
    agent.run("image('Hero', {new: 'a loaf'})");
    office.land(&design);
    assert!(!is_stand_in(&fill(&design)));
    let said = agent.told("check", json!({"file": HOME}));
    assert!(!said.contains("stand-in"), "{said}");
}

#[test]
fn a_change_that_fails_leaves_the_picture_there_was() {
    let (office, design, agent) = shop();
    fs::write(office.at("mug.png"), png(300, 200)).unwrap();
    office.exhaust(true);
    agent.run("update('Hero', {fill: {type: 'image', url: 'mug.png', fit: 'contain'}})");
    let before = fill(&design);
    agent.run("image('Hero', {change: 'at night'})");
    // So long it shows what is to be changed.
    let now = fill(&design);
    assert_eq!((&now["fit"], is_stand_in(&now)), (&json!("contain"), true));
    let shown = |fill: &Json| {
        let id: AssetId = fill["asset"].as_str().unwrap().parse().unwrap();
        design.now().doc.asset(&id).unwrap().data.clone()
    };
    assert_eq!(
        shown(&now),
        zoba_file::AssetData::Bytes(png(300, 200).into())
    );
    office.hold(false);
    office.land(&design);
    assert_eq!(fill(&design), before);
    // For the history it is as if nothing had happened.
    agent.told("history", json!({"file": HOME, "action": "undo"}));
    agent.told("history", json!({"file": HOME, "action": "undo"}));
    assert_eq!(fill(&design), json!("#CCCCCC"));
}

#[test]
fn a_design_that_is_closed_still_gets_its_pictures() {
    let (office, design, agent) = shop();
    agent.run("image('Hero', {new: 'a loaf'})");
    let engine = office.desk.engine();
    let path = design.path();
    engine.close(&design, agent.author()).unwrap();
    engine.close(&design, &Author::User).unwrap();
    assert_eq!(engine.designs(), std::slice::from_ref(&design));
    office.hold(false);
    until(|| engine.designs().is_empty());
    let text = fs::read_to_string(&path).unwrap();
    assert!(
        text.contains("a-loaf-") && !text.contains("wait-"),
        "{text}"
    );
}

#[test]
fn shapes_take_the_place_of_the_layer_that_shows_them() {
    let (office, design, agent) = shop();
    office.hold(false);
    agent.run(
        "setVariables({ink: '#17231F', accent: '#C8562F', surface: '#FFFFFF'});
         update('Hero', {effects: [{effect: 'shadow', y: 4, blur: 8, color: '#0004'}], opacity: .5,
             fill: ['#EEEEEE', '#CCCCCC'], about: 'The first thing people see'});
         image('Hero', {drawing: 'a loaf'});",
    );
    office.land(&design);
    let hero = layer(&design, "hero0001");
    for (key, value) in [
        ("type", json!("frame")),
        ("name", json!("Hero")),
        ("x", json!(400)),
        ("w", json!(300)),
        ("h", json!(100)),
        ("radius", json!(12)),
        ("opacity", json!(0.5)),
        ("clip", json!(true)),
        ("about", json!("The first thing people see")),
        ("fill", json!("#CCCCCC")),
    ] {
        assert_eq!(hero[key], value, "{key} of {hero}");
    }
    assert_eq!(hero["effects"][0]["effect"], "shadow");
    // The dot is as large as it fits, in the middle, in the design's colour.
    let doc = design.now().doc;
    let inside = doc.children(&"hero0001".parse().unwrap());
    let [dot] = inside else { panic!("{inside:?}") };
    let dot = doc.layer(*dot).unwrap().to_json();
    assert_eq!(
        (&dot["type"], &dot["fill"]),
        (&json!("ellipse"), &json!("$ink"))
    );
    let near = |key: &str, wanted: f64| (dot[key].as_f64().unwrap() - wanted).abs() < 1.0;
    assert!(
        near("w", 100.0) && near("h", 100.0) && near("x", 100.0),
        "{dot:?}"
    );
    // The stand-in is gone, and nothing is left of it.
    assert_eq!(doc.assets().count(), 0);
}

#[test]
fn icons_are_equally_large_in_their_places() {
    let (office, design, agent) = {
        // Two icons beside each other. One is twice as large as the other.
        let sheet = drawn(
            (800, 400),
            "#0000",
            &[
                (200.0, 200.0, 120.0, "#17231F"),
                (600.0, 200.0, 60.0, "#17231F"),
            ],
        );
        workshop(&[screen()], Shelf::default(), &[(Painter::Codex, sheet)])
    };
    let mut said = agent.run(
        "insert('Card', {type: 'rect', name: 'Cart', w: 48, h: 48});
         insert('Card', {type: 'rect', name: 'Bell', w: 48, h: 48});
         image(['Cart', 'Bell'], {icons: ['a cart', 'a bell'], colors: ['#17231F']});",
    );
    office.land(&design);
    let doc = design.now().doc;
    let width = |name: &str| {
        let path = zoba_doc::Draft::new(&doc).find(name).unwrap();
        let shape = doc.layer(doc.children(&path)[0]).unwrap().to_json();
        let side = |key: &str| shape.get(key).map_or(0.0, |own| own.as_f64().unwrap());
        // It is in the middle.
        assert!(
            (side("x") * 2.0 + side("w") - 48.0).abs() < 0.2,
            "{shape:?}"
        );
        side("w")
    };
    let (cart, bell) = (width("Cart"), width("Bell"));
    assert!(
        (cart - 48.0).abs() < 0.2 && (bell - 24.0).abs() < 0.3,
        "{cart} {bell}"
    );
    said += &agent.told("read", json!({"file": HOME}));
    assert!(
        said.contains("- The icon of “a cart” is there, in frame \"Cart\""),
        "{said}"
    );
}

#[test]
fn an_icon_that_didnt_come_out_is_told_of() {
    let sheet = drawn((800, 400), "#0000", &[(200.0, 200.0, 120.0, "#17231F")]);
    let (office, design, agent) =
        workshop(&[screen()], Shelf::default(), &[(Painter::Codex, sheet)]);
    let mut said = agent.run(
        "insert('Card', {type: 'rect', name: 'Cart', w: 48, h: 48});
         insert('Card', {type: 'rect', name: 'Bell', w: 48, h: 48});
         image(['Cart', 'Bell'], {icons: ['a cart', 'a bell']});",
    );
    office.land(&design);
    said += &agent.told("check", json!({"file": HOME}));
    assert!(
        said.contains("- There is no icon of “a bell”: it didn't come out"),
        "{said}"
    );
    let (_, lost) = said.split_once("whose pictures never came").unwrap();
    assert!(lost.contains("in rect \"Bell\""), "{said}");
    assert!(!lost.contains("in rect \"Cart\""), "{said}");
}

#[test]
fn everything_ends_when_zoba_does() {
    let (office, design, agent) = shop();
    agent.run("image('Hero', {new: 'a loaf'}); insert({new: 'a mill', w: 90, h: 60});");
    until(|| office.asked().len() == 2);
    let easel = office.desk.easel();
    assert!(easel.is_busy());
    let start = std::time::Instant::now();
    easel.stop();
    assert!(start.elapsed() < TO_STOP);
    assert!(is_stand_in(&fill(&design)));
    // What is wanted from now on never comes, and nobody waits for it.
    agent.run("image('Hero', {new: 'another loaf'})");
    let coming: Vec<_> = easel
        .under_way(&design)
        .into_iter()
        .map(|(id, _)| id)
        .collect();
    let start = std::time::Instant::now();
    easel.wait(&design, &coming, false, Duration::from_secs(60));
    assert!(start.elapsed() < Duration::from_secs(5));
    assert_eq!(office.asked().len(), 2);
}

#[test]
fn whoever_is_in_a_hurry_doesnt_wait_for_painters() {
    let (office, design, agent) = shop();
    agent.run(
        "image('Hero', {new: 'a loaf'}); insert({photo: 'bread', name: 'Loaf', w: 90, h: 60});",
    );
    let easel = office.desk.easel();
    let coming: Vec<_> = easel
        .under_way(&design)
        .into_iter()
        .map(|(id, _)| id)
        .collect();
    let start = std::time::Instant::now();
    easel.wait(&design, &coming, true, LONG);
    assert!(start.elapsed() < LONG);
    let left = easel.under_way(&design);
    assert_eq!(left.len(), 1, "{left:?}");
    assert_eq!(left[0].1, "the picture of “a loaf”");
    // For somebody who isn't, there is an end to it too.
    let start = std::time::Instant::now();
    easel.wait(&design, &coming, false, Duration::from_millis(100));
    assert!(start.elapsed() >= Duration::from_millis(100));
    office.hold(false);
}

#[test]
fn only_so_many_jobs_are_remembered() {
    let (office, design, agent) = shop();
    office.hold(false);
    let easel = office.desk.easel();
    let many = KEPT + 20;
    for round in 0..many / 20 {
        agent.run(&format!(
            "for (let i = 0; i < 20; i += 1) insert({{type: 'rect', w: 9, h: 9, fill: \
             'https://a.org/{round}-' + i + '.png'}});"
        ));
        office.land(&design);
    }
    // A picture is there a moment before whoever made it has nothing to do.
    let since = std::time::Instant::now();
    while lock(&easel.0.state).working != [0; 3] {
        assert!(since.elapsed() < Duration::from_secs(10), "they go on");
        std::thread::sleep(Duration::from_millis(1));
    }
    let state = lock(&easel.0.state);
    assert_eq!(state.count, u64::try_from(many).unwrap());
    assert!(state.jobs.len() <= KEPT);
    assert_eq!(state.working, [0; 3]);
    assert_eq!(state.held, []);
}

#[test]
fn a_panic_says_something() {
    let caught = |act: fn()| catch_unwind(act).unwrap_err();
    assert_eq!(words(&*caught(|| panic!("no luck"))), "no luck");
    assert_eq!(words(&*caught(|| panic!("no {}", "luck"))), "no luck");
    let odd = caught(|| std::panic::panic_any(3));
    assert_eq!(words(&*odd), "which it can't explain");
}
