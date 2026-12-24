//
//  Zoba
//  coat_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for changing paint on the canvas.

use proptest::{prelude::*, sample::Index, test_runner::RngSeed};
use serde_json::{Value as Json, json};
use zoba_doc::testing::path;

use super::*;
use crate::{
    Act, Keys, Ready, Spot,
    testing::{Table, difference},
};

const SHIFT: Keys = Keys {
    shift: true,
    ..NONE
};
const ALT: Keys = Keys { alt: true, ..NONE };
const EXACT: Keys = Keys {
    control: true,
    ..NONE
};
const NONE: Keys = Keys {
    shift: false,
    alt: false,
    control: false,
    command: false,
    space: false,
};

fn stops() -> Json {
    json!([["#FF0000", 0], ["#0000FF", 1]])
}

fn line() -> Json {
    json!({"paint": "linear", "from": [0, 0.5], "to": [1, 0.5], "stops": stops()})
}

/// A layer of 200 by 100 at 100, 60.
fn card(fill: &Json) -> Json {
    json!({"id": "card0000", "type": "rect", "x": 100, "y": 60, "w": 200, "h": 100, "fill": fill})
}

fn table(fill: &Json) -> Table {
    let mut table = Table::new(&[card(fill)]);
    assert!(table.hand.edit_coat(Coat::of_fill(path("card0000"), 0)));
    table
}

fn fill(table: &Table) -> Json {
    table.keys("card0000")["fill"].clone()
}

/// Where a handle is on the canvas.
fn knob(table: &Table, knob: Knob) -> Place {
    let swatch = table.hand.swatch().unwrap();
    let knobs = table.hand.knobs(&swatch);
    let own = knobs.iter().find(|(own, _)| *own == knob);
    own.unwrap_or_else(|| panic!("{knob:?} of {knobs:?}")).1
}

fn is_close(one: Place, other: Place) -> bool {
    (one.0 - other.0).hypot(one.1 - other.1) < 0.02
}

#[test]
fn the_ends_of_a_gradient_are_dragged() {
    let mut table = table(&line());
    assert_eq!(knob(&table, Knob::From), (100.0, 110.0));
    assert_eq!(knob(&table, Knob::To), (300.0, 110.0));
    table.drag((302.0, 111.0), (253.0, 132.0));
    assert_eq!(
        fill(&table)["to"],
        json!([0.755, 0.71]),
        "as far as the pointer went"
    );
    assert_eq!(fill(&table)["from"], json!([0, 0.5]));
    assert_eq!(table.made, ["Changed the gradient of a rectangle"]);
    // Close to the corner it goes into the corner.
    table.start((251.0, 131.0), (296.0, 157.0), NONE);
    assert_eq!(table.hand.shows.caught.len(), 2);
    assert_eq!(table.hand.shows.says.as_deref(), Some("14°"));
    table.finish((296.0, 157.0), NONE);
    assert_eq!(fill(&table)["to"], json!([1, 1]));
    table.drag_with((300.0, 160.0), (296.0, 157.0), EXACT);
    assert_eq!(fill(&table)["to"], json!([0.98, 0.97]));
    // It turns in even steps about its other end.
    table.drag_with((296.0, 157.0), (200.0, 108.0), SHIFT);
    assert_eq!(fill(&table)["to"][1], json!(0.5));
    // A click changes nothing.
    let was = table.made.len();
    table.click(knob(&table, Knob::From));
    assert_eq!(table.made.len(), was);
}

#[test]
fn rings_are_moved_turned_and_stretched() {
    let mut table = table(
        &json!({"paint": "radial", "at": [0.5, 0.5], "size": [0.5, 1],
        "stops": stops()}),
    );
    assert!(is_close(knob(&table, Knob::To), (250.0, 110.0)));
    assert!(is_close(knob(&table, Knob::Side), (200.0, 160.0)));
    table.drag((200.0, 160.0), (207.0, 135.0));
    assert_eq!(fill(&table)["size"], json!([0.5, 0.5]));
    table.drag((250.0, 110.0), (200.0, 142.0));
    assert_eq!(fill(&table)["angle"], json!(90));
    table.drag((200.0, 110.0), (130.0, 80.0));
    assert_eq!(fill(&table)["at"], json!([0.15, 0.2]));
    assert!(is_close(knob(&table, Knob::To), (130.0, 112.0)));

    let mut table = self::table(&json!({"paint": "angular", "stops": stops()}));
    table.drag((200.0, 70.0), (270.0, 111.0));
    assert_eq!(fill(&table)["angle"], json!(90), "it catches on the middle");
    assert!(fill(&table).get("size").is_none(), "it is still round");
}

#[test]
fn the_colours_of_a_gradient_move_along_it() {
    let mut table = table(&line());
    assert!(is_close(knob(&table, Knob::Stop(0)), (100.0, 93.0)));
    assert!(is_close(knob(&table, Knob::Stop(1)), (300.0, 93.0)));
    table.start((300.0, 93.0), (200.9, 20.0), NONE);
    assert_eq!(table.hand.shows.says.as_deref(), Some("50%"));
    table.finish((200.9, 20.0), NONE);
    assert_eq!(
        fill(&table)["stops"],
        json!([["#FF0000", 0], ["#0000FF", 0.5]])
    );
    assert_eq!(table.hand.stop(), Some(1));
    table.drag_with((200.0, 93.0), (212.6, 93.0), EXACT);
    assert_eq!(fill(&table)["stops"][1][1], json!(0.563));
    // Past the ends there is nothing.
    table.drag((212.6, 93.0), (600.0, 93.0));
    assert_eq!(fill(&table)["stops"][1][1], json!(1));
}

#[test]
fn colours_at_the_same_place_are_beside_each_other() {
    let hard = json!([
        ["#FF0000", 0],
        ["#00FF00", 0.5],
        ["#0000FF", 0.5],
        ["#FFFFFF", 0.52]
    ]);
    let mut table =
        table(&json!({"paint": "linear", "from": [0, 0.5], "to": [1, 0.5], "stops": hard}));
    let marks = [0, 1, 2, 3].map(|at| knob(&table, Knob::Stop(at)));
    let wanted = [(100.0, 93.0), (200.0, 93.0), (200.0, 73.0), (204.0, 53.0)];
    assert!(
        marks
            .iter()
            .zip(wanted)
            .all(|(own, wanted)| is_close(*own, wanted)),
        "{marks:?}"
    );
    // Each can be taken hold of.
    table.drag((200.0, 73.0), (240.0, 73.0));
    assert_eq!(fill(&table)["stops"][2], json!(["#0000FF", 0.7]));
    assert_eq!(fill(&table)["stops"][1], json!(["#00FF00", 0.5]));

    let round = self::table(&json!({"paint": "angular", "stops": stops()}));
    let (first, last) = (knob(&round, Knob::Stop(0)), knob(&round, Knob::Stop(1)));
    assert!(
        is_close(first, (200.0, 53.0)) && is_close(last, (200.0, 33.0)),
        "{last:?}"
    );
}

#[test]
fn a_click_on_the_line_adds_the_colour_that_is_there() {
    let mut table = table(&line());
    let before = table.pixels(400, 200);
    table.hand.point((150.4, 112.0), NONE);
    assert!(matches!(
        table.hand.painting.as_ref().unwrap().over,
        Some(Knob::Line(_))
    ));
    table.click((150.4, 112.0));
    assert_eq!(
        fill(&table)["stops"],
        json!([["#FF0000", 0], ["#BF0040", 0.25], ["#0000FF", 1]])
    );
    assert_eq!(table.hand.stop(), Some(1));
    assert_eq!(table.made, ["Added a colour to a rectangle"]);
    assert!(difference(&before, &table.pixels(400, 200)) < 0.001);
    // It can be dragged on at once.
    table.drag((250.0, 110.0), (260.0, 104.0));
    assert_eq!(fill(&table)["stops"][2], json!(["#4000BF", 0.8]));
    assert_eq!(table.hand.stop(), Some(2));

    table.hand.act(Act::Remove);
    table.take_in();
    assert_eq!(fill(&table)["stops"].as_array().unwrap().len(), 3);
    assert_eq!(table.hand.stop(), Some(1));
    table.hand.act(Act::Remove);
    table.take_in();
    assert_eq!(fill(&table)["stops"], stops());
    table.hand.act(Act::Remove);
    table.take_in();
    assert_eq!(fill(&table)["stops"], stops());
    assert_eq!(table.refused, ["A gradient needs at least two colours"]);
}

#[test]
fn colours_that_follow_variables_still_do() {
    let mut table = table(&json!({"paint": "linear", "stops": [["$ink", 0], ["$paper", 1]]}));
    table.edit(|draft| {
        draft.set_vars(
            json!({"ink": "#101010", "paper": "#F0F0F0"})
                .as_object()
                .unwrap(),
        )
    });
    let middle = {
        let swatch = table.hand.swatch().unwrap();
        let (x, y) = swatch.ramp().unwrap().place(0.5);
        swatch.way().apply(x, y)
    };
    table.click(middle);
    assert_eq!(
        fill(&table)["stops"],
        json!([["$ink", 0], ["#808080", 0.5], ["$paper", 1]])
    );
}

#[test]
fn keys_go_from_colour_to_colour_and_move_them() {
    let mut table = table(&json!({"paint": "linear", "from": [0, 0.5], "to": [1, 0.5],
        "stops": [["#0000FF", 1], ["#FF0000", 0], ["#00FF00", 0.4]]}));
    assert_eq!(table.hand.stop(), Some(0));
    let mut next = |act: Act| {
        table.hand.act(act);
        table.hand.stop().unwrap()
    };
    assert_eq!(
        [
            next(Act::SelectNext),
            next(Act::SelectNext),
            next(Act::SelectNext)
        ],
        [1, 2, 0],
        "in the order they are seen in"
    );
    assert_eq!(next(Act::SelectPrevious), 2);

    table.hand.nudge((1.0, 0.0));
    table.take_in();
    table.hand.nudge((10.0, 0.0));
    table.take_in();
    assert_eq!(fill(&table)["stops"][2], json!(["#00FF00", 0.51]));
    table.hand.nudge((-1.0, 0.0));
    table.take_in();
    assert_eq!(fill(&table)["stops"][2], json!(["#00FF00", 0.5]));
    // Up and down is across this line.
    table.hand.nudge((0.0, 1.0));
    table.take_in();
    assert_eq!(table.made.len(), 3);
    assert_eq!(table.at("card0000"), (100.0, 60.0));
}

#[test]
fn an_arrow_key_goes_the_way_it_points() {
    let mut table = table(&json!({"paint": "linear", "from": [0.5, 1], "to": [0.5, 0],
        "stops": [["#0000FF", 0.5], ["#FF0000", 1]]}));
    table.hand.nudge((0.0, 1.0));
    table.take_in();
    assert_eq!(
        fill(&table)["stops"][0][1],
        json!(0.49),
        "down is back to the start"
    );
}

#[test]
fn it_ends_with_escape_enter_or_a_click_elsewhere() {
    let mut table = table(&line());
    table.hand.escape();
    assert!(table.hand.coat().is_none());
    assert_eq!(table.picked(), ["card0000"]);

    let coat = || Coat::of_fill(path("card0000"), 0);
    for act in [Act::SelectInside, Act::SelectAround] {
        assert!(table.hand.edit_coat(coat()));
        table.hand.act(act);
        assert!(table.hand.coat().is_none());
        assert_eq!(table.picked(), ["card0000"]);
    }
    assert!(table.hand.edit_coat(coat()));
    table.click((600.0, 500.0));
    assert!(table.hand.coat().is_none());
    assert_eq!(table.picked(), [""; 0]);
    assert!(table.hand.edit_coat(coat()));
    table.hand.pick(Vec::new());
    assert!(table.hand.coat().is_none(), "something else is selected");
    assert!(table.hand.edit_coat(coat()));
    table.hand.take(Tool::Hand);
    assert!(table.hand.coat().is_none());
    assert!(table.made.is_empty());

    // While something is dragged, only that is given up.
    table.hand.take(Tool::Move);
    assert!(table.hand.edit_coat(coat()));
    table.start((150.0, 110.0), (160.0, 110.0), NONE);
    assert_eq!(table.hand.stop(), Some(1));
    table.hand.escape();
    table.take_in();
    assert_eq!(table.hand.stop(), Some(0));
    assert!(table.hand.coat().is_some() && table.made.is_empty());
}

#[test]
fn what_others_do_is_taken_in() {
    let mut table = table(
        &json!({"paint": "linear", "stops": [["#0000FF", 0], ["#FF0000", 0.5],
        ["#00FF00", 1]]}),
    );
    table.hand.pick_stop(2);
    table.edit(|draft| {
        let fill = json!({"fill": {"paint": "linear", "stops": stops()}});
        draft.update(&path("card0000"), fill.as_object().unwrap())
    });
    assert_eq!(table.hand.stop(), Some(1), "there are only two left");
    table.edit(|draft| {
        let fill = json!({"fill": "#FFFFFF"});
        draft.update(&path("card0000"), fill.as_object().unwrap())
    });
    assert!(table.hand.coat().is_none());
    assert_eq!(table.hand.stop(), None);
    // With nothing to change these do nothing.
    table.hand.pick_stop(3);
    table.hand.step_stops(1);
    assert!(!table.hand.remove_stop() && !table.hand.nudge_paint((1.0, 0.0)));
}

#[test]
fn only_what_has_handles_can_be_changed() {
    let mut table = Table::new(&[card(&json!([
        "#FFFFFF",
        {"paint": "linear", "stops": stops(), "hidden": true},
        {"paint": "radial", "stops": stops()},
    ]))]);
    let mut edit = |id: &str, at: usize| table.hand.edit_coat(Coat::of_fill(path(id), at));
    assert!(!edit("card0000", 0), "one colour");
    assert!(!edit("card0000", 1), "it can't be seen");
    assert!(edit("card0000", 2));
    assert!(!edit("card0000", 3));
    assert!(!edit("gone0000", 0));
    let border = Coat {
        path: path("card0000"),
        border: Some(0),
        at: 0,
    };
    assert!(!table.hand.edit_coat(border));
    assert_eq!(
        table.hand.coat().map(|own| own.at),
        Some(2),
        "the last one that could be"
    );
    assert!(!table.hand.crop(&path("card0000")));
    assert!(!table.hand.crop(&path("gone0000")));
}

#[test]
fn a_coat_that_a_variable_hides_is_counted() {
    let paint =
        |kind: &str, hidden: Json| json!({"paint": kind, "stops": stops(), "hidden": hidden});
    let mut table = Table::new(&[card(&json!([
        paint("linear", json!("$flat")),
        paint("radial", json!(false)),
    ]))]);
    for flat in [true, false] {
        table.edit(|draft| draft.set_vars(json!({"flat": flat}).as_object().unwrap()));
        let coat = |at| Coat::of_fill(path("card0000"), at);
        assert_eq!(table.hand.edit_coat(coat(0)), !flat);
        assert!(table.hand.edit_coat(coat(1)));
        assert!(
            table
                .hand
                .swatch()
                .unwrap()
                .ramp()
                .unwrap()
                .edge()
                .is_some()
        );
    }
}

#[test]
fn the_paint_of_a_border_is_changed_too() {
    let mut own = card(&json!("#FFFFFF"));
    own["stroke"] = json!([{"paint": "#000000", "width": 1}, {"paint": ["#FFFFFF", line()], "width": 8,
        "dash": [4, 4]}]);
    let mut table = Table::new(&[own]);
    let coat = Coat {
        path: path("card0000"),
        border: Some(1),
        at: 1,
    };
    assert!(table.hand.edit_coat(coat));
    table.drag((300.0, 110.0), (250.0, 131.0));
    let own = table.keys("card0000");
    assert_eq!(own["stroke"][1]["paint"][1]["to"], json!([0.75, 0.71]));
    assert_eq!(own["stroke"][1]["dash"], json!([4, 4]));
    assert_eq!(own["stroke"][0]["width"], json!(1));
    assert_eq!(own["fill"], json!("#FFFFFF"));
}

#[test]
fn a_part_of_a_use_gets_paint_of_its_own() {
    let mut table = Table::new(&[
        json!({"id": "main0000", "type": "frame", "component": true, "x": 500, "y": 60, "w": 200, "h": 100,
            "children": [{"id": "face0000", "type": "rect", "w": 200, "h": 100, "fill": line()}]}),
        json!({"id": "uses0000", "type": "use", "of": "main0000", "x": 100, "y": 60}),
    ]);
    let part = path("uses0000/face0000");
    assert!(table.hand.edit_coat(Coat::of_fill(part.clone(), 0)));
    table.drag((300.0, 110.0), (250.0, 131.0));
    let own = table.keys("uses0000");
    assert_eq!(
        own["override"]["face0000"]["fill"]["to"],
        json!([0.75, 0.71])
    );
    assert_eq!(table.keys("face0000")["fill"], line());
    assert_eq!(table.hand.coat().unwrap().path, part);
}

fn mesh() -> Json {
    json!({"paint": "mesh", "columns": 3, "rows": 2,
        "colors": ["#FF0000", "#00FF00", "#0000FF", "#FFFF00", "#00FFFF", "#FF00FF"]})
}

#[test]
fn the_points_of_a_mesh_are_dragged() {
    let mut table = table(&mesh());
    assert_eq!(knob(&table, Knob::Stop(1)), (200.0, 60.0));
    table.drag((200.0, 160.0), (221.0, 131.0));
    assert_eq!(table.hand.stop(), Some(4));
    let points = &fill(&table)["points"];
    assert_eq!(points[4], json!([0.605, 0.71]));
    assert_eq!(points[1], json!([0.5, 0]), "the others stay");
    assert_eq!(table.made, ["Changed the mesh of a rectangle"]);

    // The handles bend the lines that go through it.
    let (x, y) = knob(&table, Knob::Bend(4, 1));
    table.drag((x, y), (x + 5.0, y - 30.0));
    let own = fill(&table)["points"][4].clone();
    assert!(own["right"][1].as_f64().unwrap() < -0.2, "{own}");
    assert!(
        own["left"][1].as_f64().unwrap() > 0.1,
        "it turns along: {own}"
    );
    let (x, y) = knob(&table, Knob::Bend(4, 0));
    table.drag_with((x, y), (x, y - 40.0), ALT);
    let now = fill(&table)["points"][4].clone();
    assert_eq!(now["right"], own["right"]);
    assert_ne!(now["left"], own["left"]);

    let twice = |table: &mut Table, knob: Knob| {
        let at = self::knob(table, knob);
        table.clicks(at, 2, NONE);
        fill(table)["points"][4].clone()
    };
    assert!(twice(&mut table, Knob::Bend(4, 0)).get("left").is_none());
    assert_eq!(twice(&mut table, Knob::Stop(4)), json!([0.605, 0.71]));
    let was = table.made.len();
    twice(&mut table, Knob::Stop(4));
    assert_eq!(table.made.len(), was, "it is smooth already");

    table.hand.act(Act::SelectNext);
    assert_eq!(table.hand.stop(), Some(5));
    table.hand.nudge((-10.0, 0.0));
    table.take_in();
    assert_eq!(fill(&table)["points"][5], json!([0.95, 1]));
    table.hand.act(Act::Remove);
    table.take_in();
    assert_eq!(table.refused.len(), 1);
    assert_eq!(table.at("card0000"), (100.0, 60.0));
}

/// A picture of 400 by 100, at 300, 350.
fn photo() -> (Table, String) {
    let mut table = Table::new(&[]);
    let drawing = b"<svg viewBox=\"0 0 400 100\"/>".to_vec();
    let ready = Ready::picture("Logo", drawing, 2000.0).unwrap();
    table.hand.put(&ready, Spot::At(500.0, 400.0));
    table.take_in();
    table.made.clear();
    let [id] = <[String; 1]>::try_from(table.picked()).unwrap();
    (table, id)
}

fn crop_of(table: &Table, id: &str) -> Json {
    table.keys(id)["fill"]
        .get("crop")
        .cloned()
        .unwrap_or_default()
}

#[test]
fn a_picture_is_cropped() {
    let (mut table, id) = photo();
    table.clicks((500.0, 400.0), 2, NONE);
    assert_eq!(table.hand.coat(), Some(&Coat::of_fill(path(&id), 0)));
    // The corner of the frame, and the picture stays where it is.
    table.drag((700.0, 450.0), (600.4, 450.0));
    assert_eq!(table.place(&id), [300.0, 350.0, 300.0, 100.0]);
    assert_eq!(crop_of(&table, &id), json!([0, 0, 0.75, 1]));
    table.drag((300.0, 380.0), (340.0, 380.0));
    assert_eq!(table.place(&id), [340.0, 350.0, 260.0, 100.0]);
    assert_eq!(crop_of(&table, &id), json!([0.1, 0, 0.75, 1]));
    assert_eq!(table.made, ["Cropped Logo", "Cropped Logo"]);
    assert_eq!(
        table.keys(&id)["h"],
        json!(100),
        "only what has changed is written"
    );

    // Now the picture under it.
    table.drag((400.0, 400.0), (460.0, 700.0));
    assert_eq!(crop_of(&table, &id), json!([0, 0, 0.65, 1]));
    assert_eq!(table.place(&id), [340.0, 350.0, 260.0, 100.0]);
    table.hand.nudge((-20.0, 0.0));
    table.take_in();
    assert_eq!(crop_of(&table, &id), json!([0.05, 0, 0.7, 1]));
    let was = table.made.len();
    table.hand.nudge((0.0, 1.0));
    table.take_in();
    assert_eq!(table.made.len(), was, "it reaches no further");

    // Twice as large from the corner that can be seen.
    let from = knob(&table, Knob::Corner(Grip::new(1, 1)));
    assert!(is_close(from, (720.0, 450.0)), "{from:?}");
    table.drag(from, (1120.0, 550.0));
    assert_eq!(crop_of(&table, &id), json!([0.025, 0, 0.35, 0.5]));

    table.clicks((450.0, 400.0), 2, NONE);
    assert!(table.hand.coat().is_none(), "a double click ends it");
}

#[test]
fn a_frame_around_a_picture_keeps_its_shape_with_shift() {
    let (mut table, id) = photo();
    assert!(table.hand.can(Act::Crop));
    table.hand.act(Act::Crop);
    table.drag_with((700.0, 450.0), (500.0, 440.0), SHIFT);
    assert_eq!(table.place(&id), [300.0, 350.0, 360.0, 90.0]);
    table.drag_with((660.0, 400.0), (600.0, 400.0), ALT);
    assert_eq!(table.place(&id), [360.0, 350.0, 240.0, 90.0]);
    assert_eq!(crop_of(&table, &id), json!([0.15, 0, 0.75, 0.9]));
    table.hand.act(Act::Remove);
    table.take_in();
    assert!(table.picked().is_empty(), "the whole layer goes");
    assert!(!table.hand.can(Act::Crop));
    table.hand.act(Act::Crop);
    table.take_in();
    assert_eq!(table.refused.len(), 1);
}

#[test]
fn a_cropped_picture_looks_the_same() {
    // Only what the frame shows can be told apart.
    let drawing = "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 200 100\">\
        <rect width=\"100\" height=\"100\" fill=\"#f00\"/>\
        <rect x=\"100\" width=\"100\" height=\"50\" fill=\"#0a0\"/>\
        <rect x=\"100\" y=\"50\" width=\"100\" height=\"50\" fill=\"#00f\"/></svg>";
    let mut table = Table::new(&[]);
    let ready = Ready::picture("Flag", drawing.as_bytes().to_vec(), 2000.0).unwrap();
    table.hand.put(&ready, Spot::At(100.0, 50.0));
    table.take_in();
    table.clicks((100.0, 50.0), 2, NONE);
    let before = table.pixels(200, 100);
    table.drag((200.0, 100.0), (150.0, 80.0));
    let after = table.pixels(200, 100);
    let rows = |pixels: &[u8]| -> Vec<u8> {
        let row = |y: usize| pixels[y * 1600..y * 1600 + 1160].to_vec();
        (0..156).flat_map(row).collect()
    };
    assert!(difference(&rows(&before), &rows(&after)) < 0.004);
    assert!(difference(&before, &after) > 0.1);
}

fn paint() -> impl Strategy<Value = Json> {
    let share = || {
        (0_i32..=10, 0_i32..=10)
            .prop_map(|(x, y)| json!([f64::from(x) / 10.0, f64::from(y) / 10.0]))
    };
    let size = || {
        (3_i32..=20, 3_i32..=20)
            .prop_map(|(x, y)| json!([f64::from(x) / 10.0, f64::from(y) / 10.0]))
    };
    let angle = || prop::sample::select(vec![0, 30, 90, 200]);
    let stops = json!([["#FF0000", 0], ["#00FF00", 0.4], ["#0000FF", 1]]);
    let (one, two) = (stops.clone(), stops.clone());
    prop_oneof![
        (share(), share(), any::<bool>())
            .prop_filter("a line", |(from, to, _)| from != to)
            .prop_map(
                move |(from, to, stretch)| json!({"paint": "linear", "from": from, "to": to,
                "stretch": stretch, "stops": one})
            ),
        (share(), size(), angle(), any::<bool>()).prop_map(
            move |(at, size, angle, stretch)| json!({"paint": "radial", "at": at,
                "size": size, "angle": angle, "stretch": stretch, "stops": two})
        ),
        (share(), size(), angle(), any::<bool>()).prop_map(
            move |(at, size, angle, stretch)| json!({"paint": "angular", "at": at,
                "size": size, "angle": angle, "stretch": stretch, "stops": stops})
        ),
        Just(mesh()),
    ]
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 80,
        rng_seed: RngSeed::Fixed(24),
        ..ProptestConfig::default()
    })]

    /// However a layer is turned and mirrored, and whatever it is in, a handle
    /// goes where it is dragged, and nothing but the paint is another one.
    #[test]
    fn a_handle_follows_the_pointer(
        paint in paint(),
        angle in prop::sample::select(vec![0, 30, 90, 180, 217]),
        flip in prop::sample::select(vec!["none", "x", "y", "xy"]),
        outer in prop::sample::select(vec![0, 45, 270]),
        zoom in prop::sample::select(vec![0.5, 1.0, 2.0]),
        which in any::<Index>(),
        by in (-60_i32..60, -60_i32..60),
    ) {
        let mut own = card(&paint);
        own["rotate"] = json!(angle);
        own["flip"] = json!(flip);
        let mut table = Table::new(&[json!({
            "id": "group000", "type": "group", "x": 200, "y": 100, "rotate": outer, "children": [own],
        })]);
        prop_assert!(table.hand.edit_coat(Coat::of_fill(path("card0000"), 0)));
        table.zoom(zoom);
        let was = table.keys("card0000");
        let knobs = table.hand.knobs(&table.hand.swatch().unwrap());
        // One that nothing else is close to.
        let away = |one: Place, other: Place| (one.0 - other.0).hypot(one.1 - other.1);
        let alone: Vec<_> = knobs.iter().filter(|(_, at)| {
            knobs.iter().filter(|(_, other)| away(*at, *other) < 9.0).count() == 1
        }).collect();
        prop_assume!(!alone.is_empty());
        let (knob, from) = *alone[which.index(alone.len())];
        let to = (from.0 + f64::from(by.0), from.1 + f64::from(by.1));
        table.drag_with(from, to, EXACT);
        prop_assert!(table.hand.coat().is_some());
        let now = self::knob(&table, knob);
        match knob {
            // These keep to a line of their own.
            Knob::Stop(_) if table.hand.swatch().unwrap().ramp().is_some() => {}
            Knob::Side => {}
            _ => prop_assert!(away(now, to) < 0.05 + zoom * 0.02, "{knob:?} {now:?} {to:?}"),
        }
        let mut same = table.keys("card0000");
        same["fill"] = was["fill"].clone();
        prop_assert_eq!(same, was);
        // The others are where they were, unless they belong together.
        let is_mesh = table.hand.swatch().unwrap().ramp().is_none();
        if let Knob::Stop(index) = knob
            && is_mesh
        {
            let after = table.hand.knobs(&table.hand.swatch().unwrap());
            for (other, at) in &knobs {
                let is_bend = matches!(other, Knob::Bend(..)) || matches!(knob, Knob::Bend(..));
                if *other == Knob::Stop(index) || is_bend {
                    continue;
                }
                let now = after.iter().find(|(own, _)| own == other).unwrap().1;
                prop_assert!(away(*at, now) < 0.05, "{other:?} {at:?} {now:?}");
            }
        }
    }
}
