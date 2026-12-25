//
//  Zoba
//  image_tests.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use zoba_image::{Painter, Photo, Shelf};

use super::*;
use crate::testing::{Asks as _, HOME, Office, drawn, pictures, screen, workshop};

fn web() -> Shelf {
    let photo = |title, size: (u32, u32), licence, color| Photo {
        title,
        size,
        licence,
        file: drawn((300, 200), color, &[]),
    };
    Shelf::default().photos(&[
        photo("Bread on a table", (3_000, 2_000), "CC0", "#C08040"),
        photo("Bread by the sea", (2_000, 3_000), "CC BY 4.0", "#4080C0"),
    ])
}

fn hero() -> Json {
    json!({
        "id": "hero0001", "type": "rect", "name": "Hero", "x": 400, "y": 0, "w": 300, "h": 200,
        "fill": "#CCCCCC",
    })
}

fn shop() -> (Office, Design, Agent) {
    let dot = drawn((300, 200), "#0000", &[(150.0, 100.0, 60.0, "#17231F")]);
    workshop(&[screen(), hero()], web(), &[(Painter::Codex, dot)])
}

#[test]
fn photos_can_be_looked_at_first() {
    let (_office, design, agent) = shop();
    let reply = agent.ask("image", json!({"photo": "bread"}));
    assert!(!reply.is_error);
    let said = reply.words();
    let first = "What there is for \"bread\":\n1. \"Bread on a table\" by Ana, CC0, Wikimedia \
                 Commons, 3000 × 2000\n2. \"Bread by the sea\" by Ana, CC BY 4.0, Wikimedia \
                 Commons, 2000 × 3000. Its maker has to be named where it is shown";
    assert!(said.starts_with(first), "{said}");
    assert!(
        said.contains("use {\"photo\":\"bread\",\"pick\":2} as a fill"),
        "{said}"
    );
    let seen = pictures(&reply);
    assert_eq!((seen.len(), seen[0].w, seen[0].h), (1, 510, 190));
    // Looking changes nothing.
    assert_eq!(design.now().revision, 0);
    let why = agent.refused("image", json!({"art": "bread"}));
    assert!(!why.is_empty());
}

#[test]
fn it_waits_and_shows_how_it_turned_out() {
    let (_office, design, agent) = shop();
    let wish = json!({"file": HOME, "layers": ["Hero"], "photo": "bread", "pick": 1});
    let reply = agent.ask("image", wish);
    let said = reply.words();
    assert!(!reply.is_error, "{said}");
    let start = "What became of pictures you wanted:\n- The photo for “bread” is `bread-";
    assert!(said.starts_with(start), "{said}");
    assert!(
        said.contains("rect \"Hero\" (hero0001): 300×200 at 400,0"),
        "{said}"
    );
    let seen = pictures(&reply);
    assert_eq!(seen[0].at(seen[0].w / 2, seen[0].h / 2), "#C08040");
    // A change that needs nobody is there at once.
    let trace = json!({"file": HOME, "layers": "Hero", "trace": true});
    let said = agent.told("image", trace);
    assert!(
        said.contains("as shapes is there, in frame \"Hero\" (hero0001)"),
        "{said}"
    );
    let notes = design.history(None, 5);
    let what = notes.iter().filter_map(|own| own.note.as_ref());
    let what: Vec<_> = what.map(|note| note.what.to_string()).collect();
    assert_eq!(
        what,
        [
            "Turned a picture into shapes",
            "Asked for `bread` as shapes",
            "Put in the photo for “bread”",
            "Asked for the photo for “bread”",
        ]
    );
}

#[test]
fn nobody_has_to_wait() {
    let (office, design, agent) = shop();
    office.hold(true);
    let wish = json!({"file": HOME, "layers": ["Hero"], "new": "a loaf", "wait": 0});
    let reply = agent.ask("image", wish);
    let said = reply.words();
    assert!(
        said.starts_with("Still on their way:\n- the picture of “a loaf”"),
        "{said}"
    );
    assert!(
        said.contains("go on with something else meanwhile"),
        "{said}"
    );
    assert!(pictures(&reply).is_empty());
    office.hold(false);
    office.land(&design);
    let said = agent.told("screenshot", json!({"file": HOME, "layers": ["Hero"]}));
    assert!(
        said.contains("The picture of “a loaf” is `a-loaf-"),
        "{said}"
    );
}

#[test]
fn a_set_of_icons_is_shown_together() {
    let dots = [200.0, 600.0].map(|y| [200.0, 600.0].map(|x| (x, y, 100.0, "#17231F")));
    let sheet = drawn((800, 800), "#0000", &dots.concat());
    let (_office, design, agent) =
        workshop(&[screen()], Shelf::default(), &[(Painter::Codex, sheet)]);
    let names = ["One", "Two", "Three", "Four"];
    agent.run(
        "for (const name of ['One', 'Two', 'Three', 'Four'])
             insert('Card', {type: 'rect', name, w: 32, h: 32});",
    );
    let wish = json!({"file": HOME, "layers": names, "icons": ["a", "b", "c", "d"], "style": "x"});
    let reply = agent.ask("image", wish);
    assert!(!reply.is_error, "{}", reply.words());
    assert_eq!(pictures(&reply).len(), 1);
    let doc = design.now().doc;
    let is_shape = |name: &&str| {
        let path = Draft::new(&doc).find(name).unwrap();
        doc.layer(path.first()).unwrap().to_json()["type"] == "frame"
    };
    assert!(names.iter().all(is_shape));
}

#[test]
fn it_says_what_is_missing() {
    let (_office, _, agent) = shop();
    for (args, words) in [
        (
            json!({}),
            "say what you want, such as photo: \"bread on a table\"",
        ),
        (json!({"file": HOME}), "say what you want"),
        (
            json!({"new": "a loaf"}),
            "`layers` is missing: what is to show it. Without a layer for it yet, make one with \
             `edit`: insert({type: \"rect\", w: 400, h: 300, fill: {\"new\":\"a loaf\"}})",
        ),
        (
            json!({"layers": ["Hero"], "photo": "bread"}),
            "`file` is missing",
        ),
        (
            json!({"file": HOME, "layers": ["Hero"]}),
            "say what the picture is",
        ),
        (
            json!({"file": HOME, "layers": ["Hero"], "cut": true}),
            "doesn't show a picture",
        ),
        (
            json!({"file": HOME, "layers": ["Hiro"], "photo": "bread"}),
            "Hero",
        ),
        (
            json!({"file": HOME, "layers": ["Hero"], "photo": "bread", "fit": "cover"}),
            "a picture takes photo, art, new",
        ),
        (
            json!({"file": "nowhere.zob", "layers": ["Hero"], "photo": "bread"}),
            "nowhere.zob",
        ),
    ] {
        let why = agent.refused("image", args.clone());
        assert!(why.contains(words), "{args}: {why}");
        assert!(!why.contains("Line 1") && !why.contains("fix:"), "{why}");
    }
}

#[test]
fn a_picture_that_fails_is_said_so() {
    let (office, _, agent) = shop();
    office.exhaust(true);
    let wish = json!({"file": HOME, "layers": ["Hero"], "new": "a loaf"});
    let said = agent.told("image", wish);
    assert!(
        said.contains("There is no picture of “a loaf”: Codex didn't"),
        "{said}"
    );
}

#[test]
fn some_programs_wait_longer_than_others() {
    assert_eq!(patience("Claude"), CLAUDES);
    assert_eq!(patience("Claude 2"), CLAUDES);
    assert_eq!(patience("Codex"), PATIENCE);
}
