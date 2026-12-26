//
//  Zoba
//  pictures_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use std::{fs, thread, time::Duration};

use serde_json::{Value as Json, json};
use zoba_doc::{
    Draft, EditError,
    testing::{map, path},
};
use zoba_engine::Author;
use zoba_web::Site;

use super::named;
use crate::testing::{Asks, HOME, office, png, screen};

const LOGO: &str = "<svg viewBox='0 0 24 24'><path d='M2 2h20v20H2z' fill='#1E4B3C'/><circle cx='12' cy='12' r='5' fill='#FFF'/></svg>";

/// What the system says about a file that isn't there.
const GONE: &str = if cfg!(windows) {
    "The system cannot find the file"
} else {
    "No such file"
};

#[test]
fn an_svg_goes_in_as_layers() {
    let (_office, design, agent) = office(&[screen()]);
    let said = agent.run(&format!("insert(\"Card\", \"{LOGO}\", 0)"));
    assert!(said.contains("Drawing"), "{said}");
    let found = agent.value("get(\"Drawing\")");
    assert_eq!(
        (&found["type"], &found["w"], &found["h"], &found["clip"]),
        (&json!("frame"), &json!(24), &json!(24), &json!(true))
    );
    assert_eq!(found["children"][0]["type"], "rect");
    assert_eq!(found["children"][1]["type"], "ellipse");
    // It can also be part of something larger, have keys of its own, and take
    // the place of another layer.
    agent.run(&format!(
        "const row = insert(\"Card\", {{type: \"frame\", name: \"Row\", layout: \"row\", children: [\"{LOGO}\", {{type: \"text\", text: \"Bills\"}}]}});
        insert(svg(\"{LOGO}\", {{w: 48, name: \"Large\", opacity: 0.5}}));
        replace(\"Rent\", \"{LOGO}\")"
    ));
    let doc = design.now().doc;
    let layers = doc.layers().filter(|layer| layer.name() == "Drawing");
    assert_eq!(layers.count(), 3);
    let large = agent.value("get(\"Large\")");
    assert_eq!((&large["w"], &large["opacity"]), (&json!(48), &json!(0.5)));
    assert_eq!(large["children"][1]["w"], 20);
}

#[test]
fn an_svg_comes_from_anywhere() {
    let (office, _design, agent) = office(&[screen()]);
    fs::write(office.at("wave-logo.svg"), LOGO).unwrap();
    let name = |code: &str| agent.value(&format!("insert({code}); ({code}).name"));
    assert_eq!(name("svg(\"wave-logo.svg\", {w: 12})"), "Wave logo");
    let kept = agent.value(&format!(
        "const id = writeAsset(\"mark.svg\", \"{LOGO}\"); insert({{type: \"rect\", name: \"Shown\", w: 20, h: 20, fill: {{paint: \"image\", asset: id}}}}); id"
    ));
    assert_eq!(name(&format!("svg({kept})")), "Mark");
    assert_eq!(name("svg(find(\"Shown\"))"), "Mark");
}

#[test]
fn html_goes_in_as_layers() {
    let (office, design, agent) = office(&[screen()]);
    // As it is, as a part of something larger, and with keys of its own.
    let row = "<div style='display:flex;gap:8px;padding:12px;background:#eee'><b>Gas</b><svg width=20 height=20><circle cx=10 cy=10 r=8 /></svg></div>";
    let said = agent.run(&format!(
        "insert(\"Card\", \"{row}\");
         insert(\"Card\", {{type: \"frame\", name: \"Held\", children: [\"{row}\"]}});
         insert(html(\"{row}\", {{name: \"Alone\", x: 900, y: 0, w: \"fill\", opacity: 0.5}}));
         replace(\"Rent\", \"<!-- a note --> <p style='margin:0;color:#111'>Water</p>\")"
    ));
    assert!(!said.contains("different"), "{said}");
    let alone = agent.value("get(\"Alone\")");
    assert_eq!(
        (
            &alone["layout"],
            &alone["gap"],
            &alone["w"],
            &alone["opacity"]
        ),
        (&json!("row"), &json!(8), &json!("fill"), &json!(0.5))
    );
    assert_eq!(alone["children"].as_array().unwrap().len(), 2);
    assert_eq!(
        agent.value("findAll({type: \"text\", text: \"Gas\"}).length"),
        3
    );
    assert_eq!(agent.value("findAll({text: \"Water\"}).length"), 1);
    // The whole page, with what isn't quite the same.
    fs::write(
        office.at("bills.html"),
        "<!doctype html><title>Bills</title><body style='margin:0'><h1>Bills</h1>",
    )
    .unwrap();
    let revision = design.now().revision;
    let page = agent.value("const own = insert(html(\"bills.html\", {w: 402})); get(own).w");
    assert_eq!(page, 402);
    assert_eq!(design.now().revision, revision + 1);
    let why = agent.fail("insert(html(\"bill.html\"))");
    assert!(
        why.contains("bill.html can't be opened: there is no such file"),
        "{why}"
    );
    let why = agent.fail("__given(0)");
    assert!(why.contains("there is nothing like that"), "{why}");
}

#[test]
fn somebody_elses_page_is_the_way_it_is() {
    let (office, _, agent) = office(&[]);
    // Nobody could read that.
    let page = "<!doctype html><body style='margin:0;background:#fff'>\
                <p style='color:#f4f4f4;font:16px Arial'>Rent is due</p>";
    fs::write(office.at("bills.html"), page).unwrap();
    let is_told = |code: &str, check: Json| {
        let args = json!({"file": HOME, "code": code, "check": check});
        agent.told("edit", args).contains("This looks wrong now:")
    };
    assert!(!is_told("insert(html('bills.html'))", Json::Null));
    assert!(is_told("insert(html('bills.html'))", json!(true)));
    let own = format!("insert({})", json!(page));
    assert!(is_told(&own, Json::Null));
}

#[test]
fn a_page_is_only_read_once_when_a_snippet_has_to_run_again() {
    let (_office, design, agent) = office(&[screen()]);
    let site = Site::new(&[("/", "<!doctype html><title>Bills</title><h1>Bills</h1>")]);
    let code = format!(
        "insert(html({}, {{name: \"Old\"}})); 
         update(\"Card\", {{opacity: (get(\"Card\").opacity ?? 1) / 2}})",
        json!(site.at("/"))
    );
    thread::scope(|scope| {
        let snippet = scope.spawn(|| agent.run(&code));
        while site.asked().is_empty() {
            thread::sleep(Duration::from_millis(5));
        }
        // Somebody changes the same meanwhile, and the agent sees that.
        let done = design.edit(&Author::User, "Paler", |now| {
            let mut draft = Draft::new(&now.doc);
            draft.update(&path("card0001"), &map(&json!({"opacity": 0.8})))?;
            Ok::<_, EditError>(draft.finish().0)
        });
        done.unwrap();
        agent.told("read", json!({"file": HOME, "layers": ["Card"]}));
        snippet.join().unwrap();
    });
    let now = agent.value("[get('Card').opacity, findAll('Old').length]");
    assert_eq!(now, json!([0.4, 1]));
    let pages = site.asked();
    let pages = pages.iter().filter(|asked| asked.starts_with("GET / "));
    assert_eq!(pages.count(), 1);
}

#[test]
fn a_picture_goes_in_as_large_as_it_is() {
    let (office, design, agent) = office(&[screen()]);
    fs::write(office.at("bread.png"), png(60, 30)).unwrap();
    let size = |code: &str| {
        let code = format!(
            "const made = insert(\"Card\", {code}); const {{name, w, h}} = get(made); [name, w, h]"
        );
        agent.value(&code)
    };
    assert_eq!(size("picture(\"bread.png\")"), json!(["Bread", 60, 30]));
    assert_eq!(
        size("picture(\"bread.png\", {h: 60, name: \"Loaf\"})"),
        json!(["Loaf", 120, 60])
    );
    assert_eq!(
        size("picture(addPicture(\"bread.png\"), {w: 20, h: 20})"),
        json!(["Bread", 20, 20])
    );
    assert_eq!(design.now().doc.assets().count(), 1);
    assert!(
        agent
            .fail("picture(\"gone.png\")")
            .contains(&format!("gone.png: {GONE}"))
    );
}

#[test]
fn what_has_no_layers_is_said() {
    let (office, _design, agent) = office(&[screen()]);
    fs::write(office.at("notes.txt"), "Rent").unwrap();
    for (code, why) in [
        ("svg(\"no.svg\")", &*format!("no.svg: {GONE}")),
        ("svg(\"notes.txt\")", "the SVG can't be read"),
        (
            "svg(\"Heading\")",
            "\"Heading\" (heading1) doesn't show an SVG",
        ),
        (
            "svg(12)",
            "an SVG: its text, a file, an asset or a layer that shows it, is missing",
        ),
        (
            "svg(\"<svg/>\", {w: \"fill\"})",
            "svg takes a size in numbers",
        ),
        (
            "svg(writeAsset(\"dots.js\", \"// dots\"))",
            "only an SVG has layers",
        ),
    ] {
        let said = agent.fail(code);
        assert!(said.contains(why), "{code}: {said}");
    }
    assert!(agent.told("read", json!({"file": HOME})).contains("Home"));
}

#[test]
fn files_have_names_for_people() {
    assert_eq!(named("wave-logo.svg"), "Wave logo");
    assert_eq!(named("Bill_icon.svgz"), "Bill icon");
    assert_eq!(named(".svg"), "Drawing");
}
