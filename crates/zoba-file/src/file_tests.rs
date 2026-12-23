//
//  Zoba
//  file_tests.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for whole files, and for what happens to damaged ones.

use std::fmt::Write as _;

use proptest::prelude::*;

use super::*;
use crate::testing::{self, config};

/// The example in the note "Zoba · File format", word for word, except that
/// the picture's data is whole.
const CONTRACT: &str = r##"{"zob":1,"id":"k7q2mx4a","name":"Dueo mobile"}
{"library":"kit","file":"../kit/ui.zob"}
{"axis":"mode","values":["light","dark"]}
{"var":"surface","type":"color","value":"#FFFFFF","when":[{"mode":"dark","value":"#17231F"}]}
{"page":"p1scrn00","name":"Screens"}
{"layer":"h0me1234","in":"p1scrn00","type":"frame","name":"Home","w":402,"h":844,"layout":"column","gap":16,"padding":[24,20],"fill":"$surface"}
{"layer":"t1tle567","in":"h0me1234","type":"text","name":"Heading","text":"Hi Tariro","font":"Inter","size":32,"weight":700,"fill":"#17231F"}
{"layer":"r3nt8901","in":"h0me1234","type":"use","name":"Rent","w":"fill","of":"b1llrow2","set":{"amount":"$450.00","label":"Rent"}}
{"comment":"c0mm3nt1","in":"h0me1234","x":120,"y":48,"by":"Claude Code","agent":true,"at":"2026-12-23T14:30:00Z","text":"Should this say Due or Owed?"}
{"asset":"hero-9f2c41","mime":"image/webp","w":1600,"h":900,"data":"UklGRg=="}
"##;

fn says(reading: &Reading) -> Vec<String> {
    reading
        .problems
        .iter()
        .map(|problem| format!("{}: {}", problem.line, problem.what))
        .collect()
}

#[test]
fn writes_the_contract_exactly_as_the_note_does() {
    let reading = read(CONTRACT).unwrap();
    assert_eq!(says(&reading), Vec::<String>::new());
    assert_eq!(write(&reading.file), CONTRACT);
    let page = &reading.file.pages[0];
    assert_eq!((page.layers.len(), page.comments.len()), (3, 1));
    assert_eq!(
        write_layer(&page.layers[1]),
        CONTRACT.lines().nth(6).unwrap()
    );
    assert_eq!(write_page(&page.page), CONTRACT.lines().nth(4).unwrap());
    assert_eq!(
        write_var(&reading.file.vars[0]),
        CONTRACT.lines().nth(3).unwrap()
    );
    assert_eq!(
        write_comment(&page.comments[0]),
        CONTRACT.lines().nth(8).unwrap()
    );
}

#[test]
fn refuses_what_is_not_a_design() {
    for text in [
        "",
        "\n\n",
        "hello",
        "[1]",
        "{\"version\":\"2.28\",\"children\":[]}",
        "{\"zob\":\"one\"}",
    ] {
        let error = read(text).unwrap_err();
        assert!(error.to_string().contains("{\"zob\":1"), "{text}");
    }
}

#[test]
fn a_damaged_line_costs_only_itself() {
    let text = "{\"zob\":1,\"id\":\"k7q2mx4a\",\"name\":\"A\"}\n\
        {\"page\":\"p1scrn00\",\"name\":\"Screens\"}\n\
        <<<<<<< HEAD\n\
        {\"layer\":\"h0me1234\",\"in\":\"p1scrn00\",\"type\":\"frame\"}\n\
        [1,2]\n\
        {\"layer\":\"t1tle567\",\"in\":\"h0me1234\",\"type\":\"text\",\"size\":\"huge\"}\n\
        {\"layer\":\"bad\",\"in\":\"h0me1234\",\"type\":\"text\"}\n\
        {\"var\":\"ink\",\"type\":\"color\"}\n\
        {\"axis\":\"mode\"}\n\
        {\"library\":\"a:b\",\"file\":\"x\"}\n\
        {\"library\":\"kit\"}\n\
        {\"page\":\"p2\"}\n\
        {\"comment\":\"c0mm3nt1\"}\n\
        {\"asset\":\"a\",\"mime\":\"image/png\"}\n\
        {\"asset\":\"a\",\"data\":\"***\"}\n\
        {\"asset\":\"a b\",\"text\":\"x\"}\n\
        {\"sound\":\"ding\"}\n";
    let reading = read(text).unwrap();
    let said = says(&reading);
    let starts = [
        "3: isn't JSON",
        "5: isn't an object",
        "6: `size`: expected a number",
        "7: `layer`: expected an ID",
        "8: `value`: expected a value",
        "9: `values`: expected a list",
        "10: `library`: expected a name",
        "11: `file`: expected text",
        "12: `page`: expected an ID",
        "13: `in`: expected an ID",
        "14: expected `data`, `text` or `file`",
        "15: `data`: expected a picture in base64",
        "16: `asset`: expected an asset's ID",
    ];
    assert_eq!(said.len(), starts.len(), "{said:#?}");
    for (said, start) in said.iter().zip(starts) {
        assert!(said.starts_with(start), "{said}");
    }
    assert_eq!(reading.file.pages[0].layers.len(), 2);
    // Lines of an unknown kind are kept.
    assert!(write(&reading.file).ends_with("{\"sound\":\"ding\"}\n"));
}

#[test]
fn lost_and_looping_layers_go_to_a_page_of_their_own() {
    let text = "{\"zob\":1,\"id\":\"k7q2mx4a\",\"name\":\"A\"}\n\
        {\"page\":\"p1scrn00\",\"name\":\"Screens\"}\n\
        {\"layer\":\"aaaaaaa1\",\"in\":\"g0ne0000\",\"type\":\"frame\",\"name\":\"Lost\"}\n\
        {\"layer\":\"aaaaaaa2\",\"in\":\"aaaaaaa1\",\"type\":\"rect\"}\n\
        {\"layer\":\"bbbbbbb1\",\"in\":\"bbbbbbb2\",\"type\":\"frame\",\"name\":\"Loop\"}\n\
        {\"layer\":\"bbbbbbb2\",\"in\":\"bbbbbbb1\",\"type\":\"frame\"}\n\
        {\"layer\":\"ccccccc1\",\"in\":\"p1scrn00\",\"type\":\"rect\"}\n\
        {\"comment\":\"c0mm3nt1\",\"in\":\"g0ne0000\",\"by\":\"You\",\"at\":\"now\",\"text\":\"Hi\"}\n";
    let reading = read(text).unwrap();
    let [screens, recovered] = reading.file.pages.as_slice() else {
        panic!("two pages")
    };
    assert_eq!(&*recovered.page.name, "Recovered");
    let ids = |page: &PageLines| {
        page.layers
            .iter()
            .map(|layer| layer.id.to_string())
            .collect::<Vec<_>>()
    };
    assert_eq!(ids(screens), ["ccccccc1"]);
    assert_eq!(
        ids(recovered),
        ["aaaaaaa1", "aaaaaaa2", "bbbbbbb1", "bbbbbbb2"]
    );
    assert_eq!(screens.comments[0].on, screens.page.id);
    assert_eq!(reading.problems.len(), 3, "{:#?}", says(&reading));
    // What was recovered is a sound design from then on.
    let again = read(&write(&reading.file)).unwrap();
    assert_eq!((again.problems.len(), &again.file), (0, &reading.file));
}

#[test]
fn an_id_belongs_to_one_layer() {
    let text = "{\"zob\":1,\"name\":\"A\"}\n\
        {\"page\":\"p1scrn00\"}\n\
        {\"layer\":\"aaaaaaa1\",\"in\":\"p1scrn00\",\"type\":\"rect\"}\n\
        {\"layer\":\"aaaaaaa1\",\"in\":\"p1scrn00\",\"type\":\"rect\"}\n\
        {\"var\":\"ink\",\"type\":\"color\",\"value\":\"#000\"}\n\
        {\"var\":\"ink\",\"type\":\"color\",\"value\":\"#FFF\"}\n\
        {\"axis\":\"mode\",\"values\":[\"light\"]}\n\
        {\"axis\":\"mode\",\"values\":[\"dark\"]}\n\
        {\"asset\":\"a\",\"text\":\"x\"}\n\
        {\"asset\":\"a\",\"text\":\"x\"}\n";
    let reading = read(text).unwrap();
    let layers = &reading.file.pages[0].layers;
    assert_eq!(layers.len(), 2);
    assert_ne!(layers[0].id, layers[1].id);
    assert_eq!(
        (
            reading.file.vars.len(),
            reading.file.axes.len(),
            reading.file.assets.len()
        ),
        (1, 1, 1)
    );
    assert_eq!(reading.problems.len(), 4, "{:#?}", says(&reading));
    assert_eq!(
        read(text).unwrap().file,
        reading.file,
        "the same file always reads the same way"
    );
}

#[test]
fn layers_can_come_before_their_parents() {
    // Two branches merged by git can leave lines out of order.
    let text = "{\"zob\":1,\"id\":\"k7q2mx4a\",\"name\":\"A\"}\n\
        {\"layer\":\"ccccccc2\",\"in\":\"ccccccc1\",\"type\":\"rect\"}\n\
        {\"layer\":\"ccccccc1\",\"in\":\"p1scrn00\",\"type\":\"frame\"}\n\
        {\"page\":\"p1scrn00\",\"name\":\"Screens\"}\n";
    let reading = read(text).unwrap();
    assert_eq!(says(&reading), Vec::<String>::new());
    let ids: Vec<_> = reading.file.pages[0]
        .layers
        .iter()
        .map(|layer| layer.id.to_string())
        .collect();
    assert_eq!(ids, ["ccccccc1", "ccccccc2"]);
}

#[test]
fn what_fills_a_slot_follows_its_use() {
    let text = "{\"zob\":1,\"id\":\"k7q2mx4a\",\"name\":\"A\"}\n\
        {\"page\":\"p1scrn00\",\"name\":\"Screens\"}\n\
        {\"layer\":\"ccccccc1\",\"in\":\"p1scrn00\",\"type\":\"use\",\"of\":\"c0mp0001\"}\n\
        {\"layer\":\"ccccccc3\",\"in\":\"ccccccc1\",\"type\":\"icon\",\"replaces\":\"ccccccc1/ic0n4567\",\"icon\":\"house\"}\n\
        {\"layer\":\"ccccccc2\",\"in\":\"ccccccc1/sl0t0001\",\"type\":\"text\",\"text\":\"In the slot\"}\n";
    let reading = read(text).unwrap();
    assert_eq!(says(&reading), Vec::<String>::new());
    assert_eq!(write(&reading.file), text);
}

#[test]
fn nesting_has_a_floor() {
    let mut text = String::from(
        "{\"zob\":1,\"id\":\"k7q2mx4a\",\"name\":\"A\"}\n{\"page\":\"p1scrn00\",\"name\":\"Screens\"}\n",
    );
    let mut parent = "p1scrn00".to_owned();
    for depth in 0..1000 {
        let id = format!("{depth:08}");
        writeln!(
            text,
            "{{\"layer\":\"{id}\",\"in\":\"{parent}\",\"type\":\"frame\"}}"
        )
        .unwrap();
        parent = id;
    }
    let reading = read(&text).unwrap();
    let kept: usize = reading
        .file
        .pages
        .iter()
        .map(|page| page.layers.len())
        .sum();
    assert_eq!(kept, 1000, "nothing is lost");
    assert_eq!(reading.file.pages[0].layers.len(), DEEPEST);
    let again = read(&write(&reading.file)).unwrap();
    assert_eq!(says(&again), Vec::<String>::new());
}

#[test]
fn keeps_every_kind_of_asset() {
    let script = Asset::text("rope.js", "text/javascript", "return []");
    let picture = Asset::picture("hero.png", "image/png", (2, 1), vec![1, 2, 3]);
    let beside = Asset {
        data: AssetData::File("images/big.png".into()),
        ..script.clone()
    };
    for asset in [script, picture, beside] {
        assert_eq!(Asset::from_json(&asset.to_json()).unwrap(), asset);
        assert!(!format!("{asset:?}").contains("[1, 2, 3]"));
    }
    let id = "k7q2mx4a".parse().unwrap();
    let new = File::new(id, "New", Id::from_hash("page"));
    assert_eq!(read(&write(&new)).unwrap().file, new);
}

#[test]
fn a_file_without_pages_gets_one() {
    let reading = read("{\"zob\":1,\"id\":\"k7q2mx4a\",\"name\":\"A\",\"theme\":\"x\"}\n").unwrap();
    assert_eq!(&*reading.file.pages[0].page.name, "Page 1");
    assert!(
        write(&reading.file)
            .starts_with("{\"zob\":1,\"id\":\"k7q2mx4a\",\"name\":\"A\",\"theme\":\"x\"}\n")
    );
}

proptest! {
    #![proptest_config(config(200))]

    #[test]
    fn saving_and_opening_gives_the_same_design(file in testing::file(40)) {
        let text = write(&file);
        let reading = read(&text).unwrap();
        prop_assert!(reading.problems.is_empty(), "{:?}", reading.problems);
        prop_assert_eq!(&reading.file, &file);
        prop_assert_eq!(write(&reading.file), text);
    }

    #[test]
    fn cutting_a_file_anywhere_never_loses_whole_lines(file in testing::file(20), cut: prop::sample::Index) {
        let text = write(&file);
        let mut end = cut.index(text.len());
        while !text.is_char_boundary(end) {
            end -= 1;
        }
        let kept = &text[..end];
        if let Ok(reading) = read(kept) {
            let whole = kept.lines().filter(|line| line.starts_with("{\"layer\"") && serde_json::from_str::<Json>(line).is_ok()).count();
            let read: usize = reading.file.pages.iter().map(|page| page.layers.len()).sum();
            prop_assert_eq!(read, whole);
        }
    }

    #[test]
    fn shuffled_lines_never_crash_or_lose_layers(file in testing::file(20), seed: u64) {
        let text = write(&file);
        let (header, rest) = text.split_once('\n').unwrap();
        let mut lines: Vec<&str> = rest.lines().collect();
        fastrand::Rng::with_seed(seed).shuffle(&mut lines);
        let reading = read(&format!("{header}\n{}", lines.join("\n"))).unwrap();
        let count = |file: &File| file.pages.iter().map(|page| page.layers.len()).sum::<usize>();
        prop_assert_eq!(count(&reading.file), count(&file));
        prop_assert_eq!(read(&write(&reading.file)).unwrap().file, reading.file);
    }
}
