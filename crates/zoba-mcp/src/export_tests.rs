//
//  Zoba
//  export_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for writing layers as files.

use std::fs;

use serde_json::json;
use zoba_doc::testing::map;
use zoba_file::Color;

use super::*;
use crate::testing::{Asks as _, HOME, Office, Pixels, button, office, screen};

fn asked(json: &Json) -> Answer<Order> {
    let read = Asked::read(&mut Args::new(map(json)), |path| PathBuf::from(path));
    read.map(|asked| asked.order)
}

const KNOWN: &str = "png, jpeg, webp, svg, pdf, html, tailwind, css, prototype, dart, swift, rust";

#[test]
fn the_ending_says_what_to_write() {
    let kind = |to: &str| asked(&json!({"to": to})).map(|order| (order.kind, order.to));
    let file = |to: &str| To::File(to.into());
    assert_eq!(kind("a/home.png"), Ok((Kind::Png, file("a/home.png"))));
    assert_eq!(kind("home.JPG"), Ok((Kind::Jpeg, file("home.JPG"))));
    assert_eq!(kind("home.svg"), Ok((Kind::Svg, file("home.svg"))));
    assert_eq!(kind("home.pdf"), Ok((Kind::Pdf, file("home.pdf"))));
    assert_eq!(
        kind("shots/"),
        Err(format!("`format` is missing. It is one of {KNOWN}"))
    );
    let folder = asked(&json!({"to": "shots", "format": ".PNG"})).unwrap();
    assert_eq!(folder, Order::new(Kind::Png, To::Folder("shots".into())));
    assert_eq!(
        asked(&json!({"to": "a", "format": "gif"})).unwrap_err(),
        format!("there is no format `gif`. There are {KNOWN}")
    );
    assert_eq!(
        asked(&json!({"format": "png"})).unwrap_err(),
        "`to` is missing: where to write, a file such as \"shots/home.png\", or a folder"
    );
    // Text can also go in the reply.
    let shown = asked(&json!({"kind": "svg", "to": " "})).unwrap();
    assert_eq!(shown.to, To::Folder(PathBuf::new()));
    // A design is never written over by a picture of it.
    assert_eq!(
        asked(&json!({"to": "home.zob", "format": "png"})).unwrap_err(),
        "home.zob doesn't end the way a .png file does"
    );
}

#[test]
fn sizes_and_colours_are_read() {
    let read = |more: Json| {
        let mut args = json!({"to": "a/", "format": "png"});
        args.as_object_mut().unwrap().extend(map(&more));
        asked(&args)
    };
    assert_eq!(read(json!({"scale": 3})).unwrap().scales, [3.0]);
    assert_eq!(
        read(json!({"scales": [1, 2, 1.5]})).unwrap().scales,
        [1.0, 2.0, 1.5]
    );
    for wrong in [json!(0), json!(17), json!("big"), json!([])] {
        let why = read(json!({"scale": wrong})).unwrap_err();
        assert!(
            why.starts_with("`scale` takes a number up to 16, not "),
            "{why}"
        );
    }
    assert_eq!(read(json!({"quality": 400})).unwrap().quality, 100);
    assert_eq!(read(json!({"quality": 0})).unwrap().quality, 1);
    assert_eq!(
        read(json!({"background": "none"})).unwrap().background,
        None
    );
    let black = read(json!({"background": "#000"})).unwrap().background;
    assert_eq!(black, Some(Color::rgb(0, 0, 0)));
    assert_eq!(
        read(json!({"background": "$ink"})).unwrap_err(),
        "`$ink` isn't a colour"
    );
    let more = read(json!({"shadows": true, "words": true})).unwrap();
    assert_eq!((more.with_shadows, more.letters), (true, Letters::Words));
}

#[expect(clippy::needless_pass_by_value, reason = "it reads better in a test")]
fn export(office: &Office, more: Json) -> String {
    let mut args = json!({"file": HOME});
    args.as_object_mut().unwrap().extend(map(&more));
    let reply = office.agent("Claude").ask("export", args);
    Office::plain(&office.at(""), &reply.words())
}

fn pixels(office: &Office, name: &str) -> Pixels {
    Pixels::of(&fs::read(office.at(name)).unwrap())
}

#[test]
fn a_layer_is_written_see_through_and_twice_as_big() {
    let (office, _, _) = office(&[screen(), button()[0].clone()]);
    let said = export(&office, json!({"layers": "Card", "to": "out/card.png"}));
    assert!(
        said.starts_with("Written:\n- out/card.png (frame \"Card\" (card0001), 520×"),
        "{said}"
    );
    let card = pixels(&office, "out/card.png");
    assert_eq!(card.w, 520);
    assert_eq!(card.at(0, 0), "#00000000", "its corners are round");
    assert_eq!(card.at(260, 4), "#EEF2F0");
    export(
        &office,
        json!({"layers": "Card", "to": "card.jpg", "scale": 1, "quality": 100}),
    );
    let card = pixels(&office, "card.jpg");
    assert_eq!((card.w, card.at(0, 0)), (260, "#FFFFFF".to_owned()));
    export(
        &office,
        json!({"layers": "Card", "to": "card.webp", "background": "#000000"}),
    );
    assert_eq!(pixels(&office, "card.webp").at(0, 0), "#000000");
    let said = export(&office, json!({"layers": "Card", "to": "card.svg"}));
    assert!(
        said.starts_with("Written:\n- card.svg (frame \"Card\" (card0001), "),
        "{said}"
    );
    let svg = fs::read_to_string(office.at("card.svg")).unwrap();
    assert!(svg.starts_with("<svg ") && svg.contains("<path"), "{svg}");
}

#[test]
fn a_page_is_a_file_for_each_screen() {
    let mut second = button()[1].clone();
    second["name"] = json!("home");
    let mut hidden = json!({"id": "hidden01", "type": "rect", "w": 5, "h": 5});
    hidden["hidden"] = json!(true);
    let (office, _, _) = office(&[screen(), button()[0].clone(), second, hidden]);
    let said = export(
        &office,
        json!({"layers": "page0001", "to": "all/", "format": "png", "scale": [1, 2]}),
    );
    let names: Vec<&str> = said
        .lines()
        .filter_map(|line| line.strip_prefix("- ")?.split(" (").next())
        .collect();
    assert_eq!(
        names,
        [
            "all/Home.png",
            "all/Home@2x.png",
            "all/Button.png",
            "all/Button@2x.png",
            "all/home 2.png",
            "all/home 2@2x.png"
        ]
    );
    assert_eq!(pixels(&office, "all/Home.png").w, 300);
    assert_eq!(pixels(&office, "all/Home@2x.png").w, 600);
    let why = export(
        &office,
        json!({"layers": ["Home", "Button"], "to": "one.png"}),
    );
    assert_eq!(why, "`to` has to be a folder for 2 files, such as \"\"");
    assert!(!office.at("one.png").exists());
}

#[test]
fn a_pdf_has_a_page_for_each_layer() {
    let (office, _, _) = office(&[screen(), button()[0].clone()]);
    let said = export(
        &office,
        json!({"layers": ["Home", "Button"], "to": "both.pdf"}),
    );
    assert!(
        said.starts_with("Written:\n- both.pdf (2 pages, "),
        "{said}"
    );
    assert!(
        fs::read(office.at("both.pdf"))
            .unwrap()
            .starts_with(b"%PDF-")
    );
    let said = export(
        &office,
        json!({"layers": "Home", "to": "docs/", "format": "pdf"}),
    );
    assert!(
        said.starts_with("Written:\n- docs/Home.pdf (frame \"Home\" (screen01), "),
        "{said}"
    );
}

#[test]
fn a_part_of_a_use_can_be_written() {
    let (office, _, _) = office(&button());
    let said = export(
        &office,
        json!({"layers": "use00001/label001", "to": "parts/", "format": "png"}),
    );
    assert!(said.contains("parts/Label.png"), "{said}");
}

#[test]
fn what_cannot_be_written_is_said() {
    let (office, _, _) = office(&[screen()]);
    assert_eq!(
        export(&office, json!({"to": "a.png"})),
        "there is nothing to export. `layers` takes IDs, paths or names"
    );
    office.agent("Claude").run("update('Rent', {hidden: true})");
    let why = export(&office, json!({"layers": "Rent", "to": "a.png"}));
    assert!(why.starts_with("text \"Rent\" (rent0001): "), "{why}");
    let scales = vec![1; 501];
    let why = export(
        &office,
        json!({"layers": "Home", "to": "a/", "format": "png", "scale": scales}),
    );
    assert_eq!(why, "that is 501 files, and 500 is the most at a time");
    // A file where a folder should be.
    fs::write(office.at("taken"), "").unwrap();
    let why = export(&office, json!({"layers": "Home", "to": "taken/home.png"}));
    assert!(
        why.starts_with("taken/home.png can't be written: "),
        "{why}"
    );
}

#[test]
fn text_comes_back_when_nobody_says_where_to_write_it() {
    let (office, _, agent) = office(&[screen()]);
    let said = export(&office, json!({"layers": "Card", "format": "svg"}));
    assert!(
        said.starts_with("<svg ") && said.ends_with("</svg>"),
        "{said}"
    );
    let said = export(
        &office,
        json!({"layers": ["Rent", "Fibre"], "format": "svg", "words": true}),
    );
    assert!(
        said.starts_with("Rent.svg (text \"Rent\" (rent0001)):\n<svg "),
        "{said}"
    );
    assert!(said.contains("\n\nFibre.svg (text \"Fibre\" (fibre001)):\n<svg "));
    let svg = agent.value("return exportTo('Card', 'svg')");
    assert!(svg.as_str().unwrap().starts_with("<svg "), "{svg}");
}

#[test]
fn layers_can_be_read_as_web_pages() {
    let (office, _, agent) = office(&[screen()]);
    let page = export(&office, json!({"layers": "Home", "format": "html"}));
    assert!(page.starts_with("<!doctype html>\n") && page.ends_with("</html>"));
    assert!(page.contains("\n    .card {\n"), "{page}");
    let page = export(&office, json!({"layers": "Card", "format": "tailwind"}));
    assert!(page.contains(" class=\"flex flex-col "), "{page}");
    let rules = export(&office, json!({"layers": "Rent", "format": "css"}));
    assert!(
        rules.starts_with(".rent {\n") && rules.ends_with('}'),
        "{rules}"
    );
    // What isn't the same on a page is said.
    agent.run("update('Rent', {font: 'Georgia'})");
    let rent = json!({"layers": "Rent", "format": "html"});
    let note = "\nWhat to know:\n- Google Fonts has no \"Georgia\", so it only shows where it is installed";
    assert!(export(&office, rent).ends_with(note));
    let said = agent.run("return exportTo('Rent', 'css').length > 50");
    assert!(said.contains("true"), "{said}");
    let said = agent.run("exportTo('Rent', 'html')");
    assert!(
        said.contains("\nTake note:\n- Google Fonts has no \"Georgia\""),
        "{said}"
    );
}

#[test]
fn a_page_that_is_too_long_to_read_goes_in_a_file() {
    let (office, _, agent) = office(&[screen()]);
    // Each says something else about itself, so each has its own rule.
    agent.run(
        "for (let n = 0; n < 400; n++) {
            insert('Home', {kind: 'text', name: `Line ${n}`, text: 'Rent '.repeat(9), size: 8 + n / 10})
        }",
    );
    let args = json!({"file": HOME, "layers": "Home", "format": "html"});
    let reply = office.agent("Claude").ask("export", args);
    assert!(reply.is_error);
    let why = reply.words();
    assert!(
        why.starts_with("that is ") && why.contains(" KB of code, too much"),
        "{why}"
    );
    assert!(
        why.ends_with("Write it to a file with `to`, or ask for a smaller part of it"),
        "{why}"
    );
    let written = export(&office, json!({"layers": "Home", "to": "home.html"}));
    assert!(written.starts_with("Written:\n- home.html "), "{written}");
}

#[test]
fn a_web_page_has_its_pictures_beside_it() {
    let (office, _, agent) = office(&[screen()]);
    agent.run("exportTo('Home', 'png', 'a.png', {scale: 1}); exportTo('Card', 'png', 'b.png')");
    let shows = |file: &str, layer: &str| {
        agent.run(&format!(
            "update('{layer}', {{fill: {{paint: 'image', asset: addPicture('{file}'), fit: 'tile'}}}})"
        ));
    };
    shows("a.png", "Home");
    let read = export(&office, json!({"layers": "Home", "format": "html"}));
    assert!(read.contains("url(\"assets/a-"), "{read}");
    let note = "\nWhat to know:\n- The pictures in assets/ are only written when `to` says where";
    assert!(read.ends_with(note), "{read}");
    let one = export(&office, json!({"layers": "Home", "to": "web/index.html"}));
    let [title, page, picture] = one.lines().collect::<Vec<_>>()[..] else {
        panic!("{one}");
    };
    assert_eq!(title, "Written:");
    assert!(
        page.starts_with("- web/index.html (frame \"Home\" (screen01), "),
        "{page}"
    );
    assert!(picture.starts_with("- web/assets/a-") && picture.contains(".png (a picture, "));
    let file = picture[2..].split(' ').next().unwrap();
    assert_eq!(
        fs::read(office.at(file)).unwrap(),
        fs::read(office.at("a.png")).unwrap()
    );
    // Several are counted, because the page names them.
    shows("b.png", "Card");
    let both = export(
        &office,
        json!({"layers": "Home", "to": "site/", "format": "tailwind"}),
    );
    assert!(
        both.starts_with("Written:\n- site/home.html (frame"),
        "{both}"
    );
    assert!(both.contains("\n- site/assets/ (2 pictures, "), "{both}");
    let said = agent.run("return exportTo('Home', 'html', 'again/')");
    let said = Office::plain(&office.at(""), &said.replace(r"\\", r"\"));
    assert!(said.contains("[\"again/home.html\"]"), "{said}");
    assert_eq!(fs::read_dir(office.at("again/assets")).unwrap().count(), 2);
}

#[test]
fn variables_are_written_as_code() {
    let (office, _, agent) = office(&[screen()]);
    let none = export(&office, json!({"format": "dart"}));
    assert_eq!(none, "the design has no variables");
    agent.run("setVariables({ink: {light: '#111111', dark: '#EEEEEE'}, gap: 8})");
    let css = export(&office, json!({"format": "css"}));
    assert!(
        css.contains("\n  --ink: #111111;\n  --gap: 8px;\n"),
        "{css}"
    );
    let said = export(&office, json!({"to": "lib/look.dart"}));
    assert!(
        said.starts_with("Written:\n- lib/look.dart (2 variables, "),
        "{said}"
    );
    let dart = fs::read_to_string(office.at("lib/look.dart")).unwrap();
    assert!(dart.contains("class Look {"), "{dart}");
    let why = export(&office, json!({"layers": "Home", "format": "swift"}));
    assert_eq!(
        why,
        "swift is for a design's variables. Leave out `layers` to have them"
    );
    agent.run("setVariables({edge: '$gap'}); exportTo(null, 'rust', 'src/look.rs')");
    let rust = fs::read_to_string(office.at("src/look.rs")).unwrap();
    assert!(rust.contains("pub edge: f32,"), "{rust}");
    let css = export(&office, json!({"format": "tailwind"}));
    assert!(css.contains("--color-ink"), "{css}");
}

#[test]
fn an_earlier_version_and_another_theme_can_be_written() {
    let (office, design, agent) = office(&[screen()]);
    let before = design.now().revision;
    agent.run("setVariables({paper: {light: '#FAFAFA', dark: '#111111'}}); update('Home', {fill: '$paper'})");
    let corner = |more: Json| {
        let mut args = json!({"layers": "Home", "to": "home.png"});
        args.as_object_mut().unwrap().extend(map(&more));
        export(&office, args);
        pixels(&office, "home.png").at(3, 3)
    };
    assert_eq!(corner(json!({})), "#FAFAFA");
    assert_eq!(corner(json!({"theme": {"mode": "dark"}})), "#111111");
    assert_eq!(corner(json!({"version": before})), "#FFFFFF");
}
