//
//  Zoba
//  export_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for writing layers as files.

use std::fs;

use proptest::prelude::*;
use serde_json::json;
use zoba_doc::testing::map;

use super::*;
use crate::testing::{Asks as _, HOME, Office, Pixels, button, office, screen};

fn order(json: &Json) -> Answer<Order> {
    Order::read(&mut Args::new(map(json)), |path| PathBuf::from(path))
}

#[test]
fn the_ending_says_what_to_write() {
    let kind = |to: &str| order(&json!({"to": to})).map(|order| (order.kind, order.is_folder));
    assert_eq!(kind("a/home.png"), Ok((Kind::Png, false)));
    assert_eq!(kind("home.JPG"), Ok((Kind::Jpeg, false)));
    assert_eq!(kind("home.webp"), Ok((Kind::Webp, false)));
    assert_eq!(kind("home.pdf"), Ok((Kind::Pdf, false)));
    assert_eq!(
        kind("shots/"),
        Err("`format` is missing. It is one of png, jpeg, jpg, webp, pdf".to_owned())
    );
    let folder = order(&json!({"to": "shots", "format": ".PNG"})).unwrap();
    assert!(folder.is_folder);
    assert_eq!((folder.quality, &folder.scales[..]), (90, &[2.0][..]));
    assert_eq!(
        order(&json!({"to": "a", "format": "gif"})).unwrap_err(),
        "there is no format `gif`. There are png, jpeg, jpg, webp, pdf"
    );
    assert!(
        order(&json!({"format": "png"}))
            .unwrap_err()
            .starts_with("`to` is missing")
    );
}

#[test]
fn other_files_are_never_written_over() {
    for to in ["home.zob", "notes.txt", "home.pdf"] {
        assert_eq!(
            order(&json!({"to": to, "format": "png"})).unwrap_err(),
            format!("{to} doesn't end the way a .png file does")
        );
    }
}

#[test]
fn sizes_and_colours_are_read() {
    let read = |more: Json| {
        let mut args = json!({"to": "a/", "format": "png"});
        args.as_object_mut().unwrap().extend(map(&more));
        order(&args)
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
}

#[expect(clippy::needless_pass_by_value, reason = "it reads better in a test")]
fn export(office: &Office, more: Json) -> String {
    let mut args = json!({"file": HOME});
    args.as_object_mut().unwrap().extend(map(&more));
    let reply = office.agent("Claude").ask("export", args);
    reply
        .words()
        .replace(&office.at("").display().to_string(), "")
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

#[test]
fn jobs_are_done_in_order_until_one_fails() {
    let jobs: Vec<usize> = (0..50).collect();
    let done = side_by_side(&jobs, |job| Ok(job * 2)).unwrap();
    assert_eq!(done, jobs.iter().map(|job| job * 2).collect::<Vec<_>>());
    let none = side_by_side(&[] as &[usize], |job| Ok(*job)).unwrap();
    assert!(none.is_empty());
    let failed = side_by_side(&jobs, |job| {
        if *job == 3 {
            Err("three".to_owned())
        } else {
            Ok(())
        }
    });
    assert_eq!(failed, Err("three".to_owned()));
}

#[test]
fn weights_are_for_people() {
    assert_eq!(weight(0), "0 bytes");
    assert_eq!(weight(999), "999 bytes");
    assert_eq!(weight(1_000), "1 KB");
    assert_eq!(weight(151_600), "152 KB");
    assert_eq!(weight(2_340_000), "2.3 MB");
}

proptest! {
    #![proptest_config(ProptestConfig {
        rng_seed: proptest::test_runner::RngSeed::Fixed(20_261_224),
        ..ProptestConfig::default()
    })]

    /// Whatever layers are called, each gets a file of its own that stays in
    /// the folder.
    #[test]
    fn every_layer_gets_a_file_of_its_own(
        titles in proptest::collection::vec(prop_oneof!["[ab/. ]{0,4}", ".{0,100}"], 1..12),
    ) {
        let mut taken = HashSet::new();
        let names: Vec<String> = titles.iter().map(|title| file_name(title, &mut taken)).collect();
        let different: HashSet<String> = names.iter().map(|name| name.to_lowercase()).collect();
        prop_assert_eq!(different.len(), names.len());
        for name in &names {
            let path = PathBuf::from("out").join(format!("{name}.png"));
            prop_assert_eq!(path.parent(), Some(FilePath::new("out")));
            prop_assert!(!name.starts_with('.') && !name.is_empty() && name.trim() == name);
            prop_assert!(name.chars().count() <= 84);
        }
    }
}
