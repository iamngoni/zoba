//
//  Zoba
//  import_tests.rs
//
//  Created by Ngonidzashe Mangudya on 26/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for bringing in web pages.

use std::fs;

use serde_json::{Value as Json, json};
use zoba_web::Site;

use super::*;
use crate::testing::{Asks as _, HOME, Office, office, png, screen};

/// A page that nobody has made for phones.
const BILLS: &str = "<!doctype html><title>Bills</title><body style='margin:0;font:16px Arial'>\
                     <h1>Bills</h1><p id=rent>Rent</p>";

fn plain(office: &Office, text: &str) -> String {
    Office::plain(&office.folder, text)
}

#[test]
fn html_goes_into_a_design() {
    let (office, design, agent) = office(&[screen()]);
    fs::write(office.at("bills.html"), BILLS).unwrap();
    let args = json!({"from": "bills.html", "file": HOME, "device": "phone", "name": "On a phone"});
    let said = plain(&office, &agent.told("import", args));
    assert!(said.starts_with("In /project/home.zob:\nMade "), "{said}");
    assert!(said.contains("frame \"On a phone\""), "{said}");
    // Somebody should know why it looks the way it does.
    assert!(
        said.contains("What came out different:\n- It isn't made for phones"),
        "{said}"
    );
    let latest = || design.history(None, 1).remove(0).note.unwrap().what;
    assert_eq!(&*latest(), "Imported bills.html");
    // What an agent writes needs no file.
    let piece = "<div style='padding:20px;background:#17231F;color:#FFF;font:16px Arial'>Gas</div>";
    let args = json!({"html": piece, "file": HOME, "into": "Card", "name": "Gas", "x": 7, "y": 9});
    let said = agent.told("import", args);
    assert!(said.contains("frame \"Gas\""), "{said}");
    assert_eq!(&*latest(), "Imported HTML");
    let doc = design.now().doc;
    let gas = doc.layers().find(|layer| layer.name() == "Gas").unwrap();
    let gas = gas.to_json();
    assert_eq!((&gas["x"], &gas["y"]), (&json!(7), &json!(9)));
    assert_eq!(gas["padding"], 20);
    let bills = || {
        let doc = design.now().doc;
        let words = doc.layers();
        let words = words.filter_map(|layer| layer.to_json().shift_remove("text"));
        words.filter(|words| words == "Bills").count()
    };
    let before = bills();
    let args = json!({"from": "bills.html", "file": HOME, "part": "#rent", "name": "Only rent"});
    let said = agent.told("import", args);
    assert!(said.contains("frame \"Only rent\""), "{said}");
    assert_eq!(bills(), before, "the title isn't a part of it");
}

#[test]
fn a_page_without_a_design_becomes_one() {
    let (office, _, agent) = office(&[]);
    let site = Site::new(&[("/shop/bread.html", BILLS), ("/", BILLS)]);
    let port = site.at("").rsplit(':').next().unwrap().to_owned();
    let made = |args: Json| {
        let said = plain(&office, &agent.told("import", args));
        let (_, path) = said.split_once("/project/").unwrap();
        path.split(":\n").next().unwrap().to_owned()
    };
    // The way people write an address, too.
    let front = format!("localhost:{port}");
    assert_eq!(
        made(json!({"from": front})),
        format!("localhost {port}.zob")
    );
    let bread = site.at("/shop/bread.html?a=1.b#c");
    assert_eq!(
        made(json!({"from": bread})),
        format!("127.0.0.1 {port} shop bread.zob")
    );
    assert_eq!(made(json!({"html": BILLS})), "page.zob");
    assert_eq!(made(json!({"html": BILLS, "to": "b"})), "b.zob");
    fs::create_dir(office.at("site")).unwrap();
    fs::write(office.at("site/index.html"), BILLS).unwrap();
    assert_eq!(made(json!({"from": "site"})), "site.zob");
    // Nobody waits for a page only to hear that there is no place for it.
    let asked = site.asked().len();
    let said = agent.refused("import", json!({"from": front}));
    assert!(said.contains("already"), "{said}");
    assert_eq!(site.asked().len(), asked);
}

#[test]
fn several_come_at_once_and_one_that_cant_holds_up_nobody() {
    let (office, design, agent) = office(&[]);
    fs::write(office.at("bills.html"), BILLS).unwrap();
    fs::write(office.at("bread.png"), png(60, 30)).unwrap();
    let site = Site::new(&[]);
    site.send("/gone", 404, "text/html", BILLS.as_bytes());
    let from = json!([
        "bills.html",
        site.at("/gone"),
        "none.html",
        "bread.png",
        BILLS
    ]);
    let said = agent.told("import", json!({"from": from, "file": HOME}));
    let port = site.at("").rsplit(':').next().unwrap().to_owned();
    assert!(
        said.contains(&format!(
            "What came out different:\n- 127.0.0.1 {port} gone: The server answered 404"
        )),
        "{said}"
    );
    assert!(said.contains("These couldn't be brought in:\n- "), "{said}");
    assert!(said.contains("none.html can't be opened"), "{said}");
    let doc = design.now().doc;
    let page = doc.pages()[0].id;
    let names = doc.children(&page.into()).iter();
    let names: Vec<_> = names
        .map(|id| doc.layer(*id).unwrap().name().to_string())
        .collect();
    assert_eq!(names, ["Bills", "Bills", "Bread", "Bills"]);
    let last = design.history(None, 1).remove(0);
    assert_eq!(&*last.note.unwrap().what, "Imported bills.html and 3 more");
}

#[test]
fn what_cant_be_brought_in_makes_no_design() {
    let (office, _, agent) = office(&[]);
    fs::write(office.at("notes.txt"), "Rent").unwrap();
    fs::write(office.at("old.zob"), "").unwrap();
    fs::create_dir(office.at("photos")).unwrap();
    for (args, why) in [
        (json!({}), "`from` is missing: the file or web page"),
        (
            json!({"from": "gone.html"}),
            "gone.html can't be opened: there is no such file",
        ),
        (
            json!({"html": "<p></p>"}),
            "The HTML shows nothing that could become a layer",
        ),
        (
            json!({"html": "<p>a", "part": "#b"}),
            "nothing on the page fits `#b`",
        ),
        (
            json!({"html": "<p>a", "device": "watch"}),
            "`device` is one of",
        ),
        (
            json!({"from": ["notes.svg", "gone.webp"]}),
            "notes.svg can't be read: there is no such file",
        ),
        (
            json!({"from": "chrome://settings"}),
            "chrome://settings isn't a .pen file, a web page, an SVG or a picture",
        ),
        (
            json!({"from": "notes.txt"}),
            "notes.txt isn't a .pen file, a web page, an SVG or a picture",
        ),
        (json!({"from": "photos"}), "photos isn't a .pen file, a web"),
        (
            json!({"from": "old.zob"}),
            "old.zob is a design of Zoba's already",
        ),
        (
            json!({"from": ["a.pen", "gone.html"]}),
            "a .pen file is a design of its own",
        ),
    ] {
        let said = agent.refused("import", args.clone());
        assert!(said.contains(why), "{args}: {said}");
    }
    let there = fs::read_dir(office.at("")).unwrap().flatten();
    let there = there.map(|own| own.file_name().into_string().unwrap());
    let mut there: Vec<_> = there.collect();
    there.sort_unstable();
    assert_eq!(there, ["home.zob", "notes.txt", "old.zob", "photos"]);
}

#[test]
fn what_something_is_shows_in_its_name() {
    let (office, _, agent) = office(&[]);
    for name in ["a.pen", "b #1.html", "c.html"] {
        fs::write(office.at(name), "").unwrap();
    }
    for (from, sort, name, beside) in [
        ("a.pen", Sort::Pen, "a.pen", "a.zob"),
        ("c.html#rent", Sort::Page, "c.html", "c.zob"),
        ("b #1.html", Sort::Page, "b #1.html", "b #1.zob"),
        ("mark.SVG", Sort::Svg, "mark.SVG", "mark.zob"),
        ("stripe.com", Sort::Page, "stripe.com", "stripe.com.zob"),
        (
            "stripe.com/a.pen",
            Sort::Page,
            "stripe.com a.pen",
            "stripe.com a.pen.zob",
        ),
        ("stripe.com/mark.svg?v=2", Sort::Svg, "mark.svg", "mark.zob"),
        (
            "https://a.dev/b/bread.png",
            Sort::Picture,
            "bread.png",
            "bread.zob",
        ),
        ("gone.webp", Sort::Picture, "gone.webp", "gone.zob"),
        ("data:text/html,Rent", Sort::Page, "Page", "Page.zob"),
        ("<p>Rent", Sort::Page, "HTML", "page.zob"),
    ] {
        let own = Brought::of(&agent, from).unwrap();
        let is = (own.sort, &*own.name, own.beside);
        assert_eq!(is, (sort, name, office.at(beside)), "{from}");
    }
    let of = |from: &str| Brought::of(&agent, from).unwrap().text;
    assert_eq!(of("stripe.com/mark.svg"), "https://stripe.com/mark.svg");
    assert_eq!(
        of("c.html#rent"),
        format!("{}#rent", office.at("c.html").display())
    );
}
