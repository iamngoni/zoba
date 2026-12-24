//
//  Zoba
//  typing_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use proptest::{prelude::*, test_runner::RngSeed};
use serde_json::{Value as Json, json};
use zoba_doc::testing::{map, path};

use super::*;
use crate::{Keys, Shape as Draws, Showing, Tool, testing::Table};

fn text(words: &str) -> Json {
    json!({"id": "words000", "type": "text", "x": 100, "y": 100, "text": words, "size": 20})
}

fn table(layer: Json) -> Table {
    let mut table = Table::new(&[layer]);
    table.hand.write_in(&path("words000"));
    table
}

fn says(table: &Table) -> Json {
    let keys = table.keys("words000");
    keys.get("runs")
        .or_else(|| keys.get("text"))
        .cloned()
        .unwrap_or_default()
}

/// The text with `|` where the caret is, or `[` and `]` around what is
/// selected.
fn caret(table: &mut Table) -> String {
    let writing = table.hand.writing().unwrap();
    let mut text = writing.text.clone();
    if writing.picked.is_empty() {
        text.insert(writing.picked.start, '|');
    } else {
        text.insert(writing.picked.end, ']');
        text.insert(writing.picked.start, '[');
    }
    text
}

const SHIFT: Keys = Keys {
    shift: true,
    alt: false,
    command: false,
    control: false,
    space: false,
};

#[test]
fn letters_go_where_the_caret_is() {
    let mut table = table(text("Rent"));
    assert!(table.hand.is_typing());
    assert_eq!(caret(&mut table), "[Rent]", "all of it is selected first");
    table.hand.write("B");
    table.hand.write("ills");
    table.take_in();
    assert_eq!(says(&table), json!("Bills"));
    assert_eq!(table.made, ["Typed", "Typed"]);
    table.hand.step(Step::Left, false);
    table.hand.write(" due\r\n");
    assert_eq!(caret(&mut table), "Bill due\n|s");
    table.hand.rub_out(Step::Left);
    table.hand.rub_out(Step::WordLeft);
    assert_eq!(caret(&mut table), "Bill |s");
    table.hand.rub_out(Step::Right);
    table.hand.rub_out(Step::Right);
    assert_eq!(caret(&mut table), "Bill |");
    table.hand.step(Step::Start, true);
    assert_eq!(table.hand.writing().unwrap().picked_text(), "Bill ");
    assert!(table.hand.writing().unwrap().is_back);
    table.hand.rub_out(Step::Left);
    assert_eq!(caret(&mut table), "|");
    table.hand.escape();
    assert!(!table.hand.is_typing());
    assert_eq!(
        table.picked(),
        ["words000"],
        "it was there before, so it stays"
    );
}

#[test]
fn it_steps_by_letter_word_line_and_all() {
    let mut table = table(text("One two, three\nfour"));
    let mut go = |step, selects| {
        table.hand.step(step, selects);
        caret(&mut table)
    };
    // Arrows leave what is selected at one of its ends.
    assert_eq!(go(Step::Left, false), "|One two, three\nfour");
    assert_eq!(go(Step::Left, false), "|One two, three\nfour");
    assert_eq!(go(Step::WordRight, false), "One| two, three\nfour");
    assert_eq!(go(Step::WordRight, false), "One two|, three\nfour");
    assert_eq!(go(Step::WordRight, true), "One two[, three]\nfour");
    assert_eq!(go(Step::Right, false), "One two, three|\nfour");
    assert_eq!(go(Step::WordLeft, false), "One two, |three\nfour");
    assert_eq!(go(Step::LineStart, false), "|One two, three\nfour");
    assert_eq!(go(Step::LineEnd, false), "One two, three|\nfour");
    assert_eq!(go(Step::Down, false), "One two, three\nfour|");
    // It remembers how far across it was.
    assert_eq!(go(Step::Up, false), "One two, three|\nfour");
    assert_eq!(go(Step::Up, false), "|One two, three\nfour");
    assert_eq!(go(Step::End, false), "One two, three\nfour|");
    assert_eq!(go(Step::Down, false), "One two, three\nfour|");
    assert_eq!(go(Step::Start, true), "[One two, three\nfour]");
    table.hand.select_text();
    assert_eq!(caret(&mut table), "[One two, three\nfour]");
}

#[test]
fn where_a_line_breaks_by_itself_the_caret_has_two_places() {
    let mut own = text("Somebody pays for all of this");
    own["w"] = json!(120);
    let mut table = table(own);
    table.hand.step(Step::Start, false);
    table.hand.step(Step::LineEnd, false);
    let end = table.hand.writing().unwrap().picked.start;
    let line = |table: &mut Table| {
        let sheet = table.hand.sheet().unwrap();
        let typing = table.hand.typing.clone().unwrap();
        sheet.set.line_of(typing.caret, typing.leans)
    };
    assert_eq!(line(&mut table), 0);
    table.hand.step(Step::Right, false);
    table.hand.step(Step::Left, false);
    assert_eq!(table.hand.writing().unwrap().picked.start, end);
    assert_eq!(line(&mut table), 1, "the same place, a line further");
    table.hand.step(Step::LineStart, false);
    assert_eq!(table.hand.writing().unwrap().picked.start, end);
}

#[test]
fn the_pointer_puts_the_caret_and_selects() {
    let mut table = table(text("One two, three\nfour"));
    let place = |table: &mut Table, at: usize| {
        let own = table.hand.text_place(&(at..at)).unwrap();
        (own.x, own.y + own.h / 2.0)
    };
    let two = place(&mut table, 5);
    table.click(two);
    assert_eq!(caret(&mut table), "One t|wo, three\nfour");
    assert_eq!(table.hand.text_at(two), Some(5));
    let four = place(&mut table, 17);
    table.clicks(four, 1, SHIFT);
    assert_eq!(caret(&mut table), "One t[wo, three\nfo]ur");
    table.drag(four, two);
    assert_eq!(caret(&mut table), "One t[wo, three\nfo]ur");
    assert!(table.hand.writing().unwrap().is_back);
    // Twice takes a word at a time, and three times a line.
    table.clicks((two.0 + 1.0, two.1), 2, Keys::default());
    assert_eq!(caret(&mut table), "One [two], three\nfour");
    let press = |clicks, at| Press {
        at,
        clicks,
        ..Press::default()
    };
    table.hand.press(press(2, (two.0 + 1.0, two.1)));
    let three = place(&mut table, 11);
    table.hand.drag(three, Keys::default());
    assert_eq!(caret(&mut table), "One [two, three]\nfour");
    let one = place(&mut table, 1);
    table.hand.drag(one, Keys::default());
    assert_eq!(caret(&mut table), "[One two], three\nfour");
    table.finish(one, Keys::default());
    table.hand.press(press(3, two));
    assert_eq!(caret(&mut table), "[One two, three\n]four");
    table.finish(two, Keys::default());
    // Beside the text, it ends.
    table.click((600.0, 600.0));
    assert!(!table.hand.is_typing());
    assert_eq!(table.picked(), [""; 0]);
}

#[test]
fn two_clicks_on_a_text_start_typing() {
    let mut table = Table::new(&[
        text("Rent"),
        json!({"id": "note0000", "type": "note", "x": 400,
        "y": 100, "text": "Ask Rudo"}),
    ]);
    table.clicks((110.0, 110.0), 2, Keys::default());
    assert_eq!(caret(&mut table), "[Rent]");
    table.clicks((430.0, 126.0), 2, Keys::default());
    assert_eq!(caret(&mut table), "[Ask Rudo]");
    table.hand.write("Ask Tino");
    table.take_in();
    assert_eq!(table.keys("note0000")["text"], json!("Ask Tino"));
    table.hand.take(Tool::Move);
    assert!(!table.hand.write_in(&path("n0where1")));
    assert!(!table.hand.is_typing());
}

#[test]
fn new_text_goes_when_nothing_is_typed() {
    let mut table = Table::new(&[]);
    table.hand.take(Tool::Draw(Draws::Text));
    table.click((100.0, 100.0));
    assert!(table.hand.is_typing());
    let id = table.picked()[0].clone();
    table.hand.write("Hello");
    table.take_in();
    assert_eq!(table.keys(&id)["text"], json!("Hello"));
    table.hand.escape();
    table.take_in();
    assert_eq!(table.doc.layer_count(), 1);
    // The next one stays empty.
    table.hand.take(Tool::Draw(Draws::Text));
    table.click((300.0, 100.0));
    assert_eq!(table.doc.layer_count(), 2);
    table.click((700.0, 700.0));
    table.take_in();
    assert_eq!(table.doc.layer_count(), 1);
    assert_eq!(table.made.last().unwrap(), "Left a text empty");
}

#[test]
fn some_words_can_look_different() {
    let mut table = table(text("Due on Friday"));
    table.hand.step(Step::End, false);
    table.hand.step(Step::WordLeft, true);
    table
        .hand
        .style_text("Made bold", &map(&json!({"weight": 700})));
    table.take_in();
    let two = json!([{"text": "Due on "}, {"text": "Friday", "weight": 700}]);
    assert_eq!(says(&table), two);
    assert_eq!(table.made, ["Made bold"]);
    assert_eq!(table.hand.text_style(), Some(map(&json!({"weight": 700}))));
    // What is typed there is bold too, unless something else is chosen.
    table.hand.step(Step::End, false);
    table.hand.write("s");
    table
        .hand
        .style_text("Made plain", &map(&json!({"weight": null, "italic": true})));
    assert_eq!(table.hand.text_style(), Some(map(&json!({"italic": true}))));
    table.hand.write("!");
    table.take_in();
    assert_eq!(says(&table)[1], json!({"text": "Fridays", "weight": 700}));
    assert_eq!(says(&table)[2], json!({"text": "!", "italic": true}));
    // All of it is what the layer looks like.
    table.hand.select_text();
    table
        .hand
        .style_text("Made heavy", &map(&json!({"weight": 800})));
    table.take_in();
    let keys = table.keys("words000");
    assert_eq!(keys["weight"], json!(800));
    assert_eq!(keys["runs"][0], json!({"text": "Due on Fridays"}));
    // Bold words that are rubbed out leave their style behind.
    table.hand.step(Step::End, false);
    table.hand.rub_out(Step::Left);
    table.hand.write("?");
    table.take_in();
    assert_eq!(says(&table)[1], json!({"text": "?", "italic": true}));
}

#[test]
fn input_methods_put_letters_together_first() {
    let mut table = table(text("🎄 "));
    table.hand.step(Step::End, false);
    table.hand.compose(None, "´", Some(1..1));
    let writing = table.hand.writing().unwrap();
    assert_eq!(writing.marked, Some(5..7));
    assert_eq!(writing.in_utf16(&(5..7)), 3..4);
    assert_eq!(writing.in_bytes(&(3..4)), 5..7);
    // What is put together takes the place of what was there.
    table.hand.compose(None, "é", Some(0..1));
    assert_eq!(caret(&mut table), "🎄 [é]");
    table.hand.compose(None, "ét", None);
    assert_eq!(caret(&mut table), "🎄 ét|");
    let place = table.hand.text_place(&(3..4)).unwrap();
    assert!(place.w > 5.0 && place.x > 110.0);
    let mut surface = skia_safe::surfaces::raster_n32_premul((400, 300)).unwrap();
    table.hand.draw(surface.canvas(), &Showing::default());
    table.hand.composed();
    assert_eq!(table.hand.writing().unwrap().marked, None);
    table.hand.compose(Some(0..2), "", None);
    assert_eq!(table.hand.writing().unwrap().text, " ét");
    table.take_in();
    assert_eq!(says(&table), json!(" ét"));
}

#[test]
fn words_in_capitals_are_typed_as_they_are() {
    let mut own = text("straße frei");
    own["case"] = json!("upper");
    let mut table = table(own);
    table.hand.step(Step::End, false);
    table.hand.step(Step::WordLeft, false);
    assert_eq!(caret(&mut table), "straße |frei");
    table.hand.write("ist ");
    table.take_in();
    assert_eq!(says(&table), json!("straße ist frei"));
}

#[test]
fn arrows_follow_what_one_sees() {
    let mut table = table(text("שלום"));
    table.hand.step(Step::Start, false);
    table.hand.step(Step::Left, false);
    assert_eq!(table.hand.writing().unwrap().picked, 2..2);
    table.hand.step(Step::WordLeft, false);
    assert_eq!(table.hand.writing().unwrap().picked, 8..8);
    table.hand.step(Step::WordRight, false);
    assert_eq!(table.hand.writing().unwrap().picked, 0..0);
    table.hand.step(Step::Right, false);
    assert_eq!(table.hand.writing().unwrap().picked, 0..0);
}

#[test]
fn others_can_change_the_text_meanwhile() {
    let mut table = table(text("Rent is due"));
    table.hand.step(Step::End, false);
    table.edit(|draft| draft.update(&path("words000"), &map(&json!({"text": "Rent"}))));
    assert_eq!(caret(&mut table), "Rent|");
    table.hand.write("!");
    table.take_in();
    assert_eq!(says(&table), json!("Rent!"));
    table.edit(|draft| draft.remove(&path("words000"), Users::Refuse));
    assert!(!table.hand.is_typing());
    // Without a text there is nothing to do any of this to.
    table.hand.write("a");
    table.hand.step(Step::Left, false);
    table.hand.rub_out(Step::Left);
    table.hand.select_text();
    table.hand.style_text("x", &JsonMap::new());
    table.hand.composed();
    table.hand.compose(Some(0..1), "a", None);
    assert_eq!(table.hand.writing(), None);
    assert_eq!(table.hand.text_style(), None);
    assert_eq!(table.hand.text_place(&(0..0)), None);
    assert_eq!(table.hand.text_at((0.0, 0.0)), None);
    assert!(table.hand.deeds().is_empty());
}

#[test]
fn the_words_of_a_use_are_its_own() {
    let mut table = Table::new(&[
        json!({"id": "button00", "type": "frame", "component": true, "x": 400, "y": 0, "w": 200,
            "h": 60, "children": [
                {"id": "label000", "type": "text", "name": "Label", "text": "Pay", "size": 20}]}),
        json!({"id": "use00000", "type": "use", "of": "button00", "x": 0, "y": 0}),
    ]);
    assert!(table.hand.write_in(&path("use00000/label000")));
    table.hand.write("Pay now");
    table.take_in();
    assert_eq!(table.keys("label000")["text"], json!("Pay"));
    let view = Arc::clone(table.hand.view());
    let own = path("use00000/label000");
    let laid = view.holder(&own).unwrap();
    let words = words_in(laid.find(&own).unwrap().node).unwrap().words;
    assert_eq!(words.text(), "Pay now");
}

fn any_step() -> impl Strategy<Value = Step> {
    prop::sample::select(vec![
        Step::Left,
        Step::Right,
        Step::Up,
        Step::Down,
        Step::WordLeft,
        Step::WordRight,
        Step::LineStart,
        Step::LineEnd,
        Step::Start,
        Step::End,
    ])
}

#[derive(Clone, Debug)]
enum Did {
    Write(&'static str),
    Step(Step, bool),
    RubOut(Step),
    Press(f64, f64, usize),
    Style(i32),
}

fn did() -> impl Strategy<Value = Did> {
    let words = prop::sample::select(vec![
        "a",
        "Due ",
        "\n",
        "é",
        "👩‍🚀",
        "ß",
        "שלום",
        "fi",
        "1,200",
        " ",
    ]);
    prop_oneof![
        4 => words.prop_map(Did::Write),
        4 => (any_step(), any::<bool>()).prop_map(|(step, selects)| Did::Step(step, selects)),
        2 => any_step().prop_map(Did::RubOut),
        2 => (95.0_f64..260.0, 95.0_f64..200.0, 1_usize..4)
            .prop_map(|(x, y, clicks)| Did::Press(x, y, clicks)),
        1 => (1_i32..5).prop_map(|weight| Did::Style(weight * 200)),
    ]
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 60,
        rng_seed: RngSeed::Fixed(24),
        ..ProptestConfig::default()
    })]

    /// Whatever somebody types and wherever the caret goes, it stays between
    /// two characters, and what is typed is what the design says.
    #[test]
    fn typing_never_breaks_a_character(
        all in prop::collection::vec(did(), 1..30),
        width in prop::option::of(60_i32..200),
        case in prop::sample::select(vec![None, Some("upper"), Some("title")]),
    ) {
        let mut own = text("Somebody pays for this");
        if let Some(width) = width {
            own["w"] = json!(width);
        }
        if let Some(case) = case {
            own["case"] = json!(case);
        }
        let mut table = table(own);
        for did in &all {
            let Some(before) = table.hand.writing() else { break };
            match did {
                Did::Write(words) => {
                    table.hand.write(words);
                    let mut text = before.text.clone();
                    let picked = settle(&text, before.picked.start)..before.picked.end;
                    text.replace_range(picked, words);
                    prop_assert_eq!(table.hand.writing().unwrap().text, text);
                }
                Did::Step(step, selects) => {
                    table.hand.step(*step, *selects);
                    prop_assert_eq!(&table.hand.writing().unwrap().text, &before.text);
                }
                Did::RubOut(step) => {
                    table.hand.rub_out(*step);
                    let after = table.hand.writing().unwrap();
                    prop_assert!(after.text.len() <= before.text.len());
                }
                Did::Press(x, y, clicks) => table.clicks((*x, *y), *clicks, Keys::default()),
                Did::Style(weight) => {
                    table.hand.style_text("Styled", &map(&json!({"weight": weight})));
                }
            }
            table.take_in();
            let Some(now) = table.hand.writing() else { break };
            for place in [now.picked.start, now.picked.end] {
                prop_assert_eq!(settle(&now.text, place), place, "{:?} in {:?}", did, now.text);
            }
        }
    }
}
