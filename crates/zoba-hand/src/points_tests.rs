//
//  Zoba
//  points_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for changing a path point by point.

use proptest::{prelude::*, sample::Index, test_runner::RngSeed};
use serde_json::{Value as Json, json};
use zoba_doc::testing::path;

use super::*;
use crate::{Act, Keys, testing::Table};

const NONE: Keys = Keys {
    shift: false,
    alt: false,
    command: false,
    control: false,
    space: false,
};
const SHIFT: Keys = Keys {
    shift: true,
    ..NONE
};
const ALT: Keys = Keys { alt: true, ..NONE };
const COMMAND: Keys = Keys {
    command: true,
    ..NONE
};
const CONTROL: Keys = Keys {
    control: true,
    ..NONE
};

/// A table with the pen in hand.
fn with_pen(layers: &[Json]) -> Table {
    let mut table = Table::new(layers);
    table.hand.take(Tool::Pen);
    table
}

fn line(id: &str, x: i32, y: i32, d: &str) -> Json {
    let bounds = Curve::read(d).unwrap().bounds().unwrap();
    json!({"id": id, "type": "path", "name": "Line", "x": x, "y": y, "w": bounds.w, "h": bounds.h,
        "d": d, "stroke": "#000000"})
}

/// Where the points of the path are on the page, line by line.
fn places(table: &mut Table) -> Vec<Vec<Place>> {
    let sheet = table.hand.lines().unwrap();
    let strands = sheet.curve.strands.iter().map(|strand| {
        let knots = strand.knots.iter();
        let places = knots.map(|knot| sheet.on_page(knot.at));
        places.map(|(x, y)| (round(x), round(y))).collect()
    });
    strands.collect()
}

/// A point of the first line, on the page.
fn knot(table: &mut Table, at: usize) -> Knot {
    let sheet = table.hand.lines().unwrap();
    let knot = sheet.curve.strands[0].knots[at];
    knot.map(|place| {
        let (x, y) = sheet.on_page(place);
        (round(x), round(y))
    })
}

fn only(table: &Table) -> String {
    let [only] = <[String; 1]>::try_from(table.picked()).unwrap();
    only
}

fn d(table: &Table) -> String {
    let layer = table.keys(&only(table));
    layer["d"].as_str().unwrap().to_owned()
}

/// Changes the design to what it was, the way taking back does.
fn take_back(table: &mut Table, to: &zoba_doc::Document) {
    table.doc = to.clone();
    table.revision += 1;
    table.hand.meet(table.revision, &table.doc);
}

#[test]
fn a_line_is_drawn_point_by_point() {
    let mut table = with_pen(&[]);
    assert!(!table.hand.is_in_points());
    table.click((100.0, 100.0));
    assert!(table.made.is_empty(), "a point by itself is nothing yet");
    table.click((200.0, 100.0));
    table.click((200.0, 150.0));
    assert_eq!(table.made, ["Drew a line", "Added a point to a path"]);
    assert_eq!(d(&table), "M0 0L100 0L100 50");
    assert_eq!(table.place(&only(&table)), [100.0, 100.0, 100.0, 50.0]);
    assert!(table.hand.is_in_points());
    assert_eq!(table.hand.picked_points(), 1);
    // Above where it started, so that its box starts elsewhere.
    table.click((50.0, 60.0));
    assert_eq!(
        places(&mut table),
        [[(100.0, 100.0), (200.0, 100.0), (200.0, 150.0), (50.0, 60.0)]]
    );
    assert_eq!(table.place(&only(&table)), [50.0, 60.0, 150.0, 90.0]);
    // Its first point closes it, and the pen can start another one.
    table.click((100.0, 100.0));
    assert_eq!(table.made.last().unwrap(), "Joined lines of a path");
    assert!(d(&table).ends_with('Z'));
    table.click((300.0, 300.0));
    table.click((320.0, 300.0));
    assert_eq!(places(&mut table).len(), 2, "in the same path");
}

#[test]
fn dragging_bends_the_line() {
    let mut table = with_pen(&[]);
    table.drag((100.0, 100.0), (150.0, 100.0));
    table.drag((200.0, 200.0), (200.0, 250.0));
    assert_eq!(d(&table), "M0 0C50 0 100 50 100 100");
    // The next piece leaves the way this one came.
    table.click((100.0, 300.0));
    assert_eq!(d(&table), "M0 0C50 0 100 50 100 100C100 150 0 200 0 200");
    let sheet = table.hand.lines().unwrap();
    assert_eq!(
        sheet.curve.strands[0].knots[1].bond(),
        zoba_draw::Bond::Even
    );
    // It is closed as smoothly as it was started.
    table.click((100.0, 100.0));
    assert_eq!(knot(&mut table, 0).before, Some((50.0, 100.0)));
    assert_eq!(table.made.len(), 3);
}

#[test]
fn the_other_handle_stays_with_option() {
    let mut table = with_pen(&[]);
    table.click((100.0, 100.0));
    table.start((200.0, 100.0), (250.0, 100.0), NONE);
    table.finish((200.0, 150.0), ALT);
    // The line comes straight, and leaves down.
    assert_eq!(d(&table), "M0 0L100 0");
    table.click((300.0, 200.0));
    assert_eq!(d(&table), "M0 0L100 0C100 50 200 100 200 100");
    // The last one is pulled in while it is joined.
    table.start((100.0, 100.0), (60.0, 100.0), NONE);
    table.finish((60.0, 100.0), NONE);
    assert_eq!(
        d(&table),
        "M0 0L100 0C100 50 200 100 200 100C200 100 40 0 0 0Z"
    );
}

#[test]
fn a_line_ends_with_escape_or_a_click_on_its_end() {
    let mut table = with_pen(&[]);
    table.click((100.0, 100.0));
    table.hand.escape();
    table.click((200.0, 100.0));
    assert!(table.made.is_empty(), "that was a new first point");
    table.click((200.0, 100.0));
    table.click((300.0, 100.0));
    assert!(table.made.is_empty(), "and that one was given up as well");
    table.click((300.0, 200.0));
    table.click((300.0, 200.0));
    table.click((400.0, 400.0));
    assert_eq!(table.made.len(), 1);
    // First the line, then the pen.
    table.hand.escape();
    assert_eq!(table.hand.tool(), &Tool::Pen);
    table.hand.escape();
    assert_eq!(table.hand.tool(), &Tool::Move);
    assert!(!table.hand.is_in_points());
    assert_eq!(table.picked().len(), 1, "the line is still selected");
}

#[test]
fn a_point_can_be_taken_back() {
    let mut table = with_pen(&[]);
    let empty = table.doc.clone();
    table.click((100.0, 100.0));
    table.click((200.0, 100.0));
    let one = table.doc.clone();
    table.drag((200.0, 200.0), (250.0, 200.0));
    let two = table.doc.clone();
    table.click((100.0, 200.0));
    take_back(&mut table, &two);
    // It goes on from the point before, as smoothly as it came.
    table.click((300.0, 300.0));
    assert_eq!(
        d(&table),
        "M0 0L100 0C100 0 50 100 100 100C150 100 200 200 200 200"
    );
    take_back(&mut table, &one);
    table.click((200.0, 150.0));
    assert_eq!(d(&table), "M0 0L100 0L100 50");
    // Without any line left, the pen starts again.
    take_back(&mut table, &empty);
    assert!(!table.hand.is_in_points());
    assert_eq!(table.hand.tool(), &Tool::Pen);
    table.click((10.0, 10.0));
    table.click((20.0, 10.0));
    assert_eq!(d(&table), "M0 0L10 0");
}

#[test]
fn a_line_goes_into_the_frame_it_starts_in() {
    let mut table = with_pen(&[json!({
        "id": "screen01", "type": "frame", "x": 100, "y": 100, "w": 200, "h": 200})]);
    table.click((150.0, 150.0));
    table.click((180.0, 170.0));
    let new = only(&table);
    assert_eq!(table.parent(&new), "screen01");
    let keys = table.keys(&new);
    assert_eq!((&keys["x"], &keys["y"]), (&json!(50), &json!(50)));
    assert_eq!(keys["stroke"]["paint"], "#000000");
    // Where a layout says where things are, it only has a size.
    let mut table = with_pen(&[json!({
        "id": "column01", "type": "frame", "layout": "column", "x": 100, "y": 100, "w": 200, "h": 200})]);
    table.click((150.0, 150.0));
    table.click((180.0, 170.0));
    let new = only(&table);
    assert_eq!(table.place(&new), [100.0, 100.0, 30.0, 20.0]);
    assert!(table.keys(&new).get("x").is_none());
    assert_eq!(d(&table), "M0 0L30 20");
}

#[test]
fn points_line_up() {
    let mut table = with_pen(&[]);
    table.click((100.0, 100.0));
    table.click((203.0, 172.0));
    // Close to being straight above the last one and level with the first.
    table.hand.point((206.0, 97.0), NONE);
    assert!(!table.hand.shows.caught.is_empty());
    table.click((206.0, 97.0));
    assert_eq!(places(&mut table)[0][2], (203.0, 100.0));
    table.clicks((300.4, 104.0), 1, CONTROL);
    assert_eq!(places(&mut table)[0][3], (300.4, 104.0), "as it is");
    // ⇧ keeps to eighths of a turn.
    table.hand.keys = SHIFT;
    table.clicks((400.4, 206.0), 1, SHIFT);
    let last = places(&mut table)[0][4];
    let first = places(&mut table)[0][3];
    assert!(
        ((last.0 - first.0) - (last.1 - first.1)).abs() < 0.01,
        "{last:?}"
    );
}

#[test]
fn the_pen_goes_on_from_a_line_that_is_there() {
    let mut table = Table::new(&[line("line0001", 100, 100, "M0 0L100 0")]);
    table.pick(&["line0001"]);
    table.hand.take(Tool::Pen);
    table.click((100.0, 100.0));
    table.click((100.0, 200.0));
    assert_eq!(table.picked(), ["line0001"]);
    assert_eq!(d(&table), "M100 0L0 0L0 100");
    // Dragging from an end says which way it leaves.
    table.hand.escape();
    table.drag((100.0, 200.0), (150.0, 200.0));
    table.click((200.0, 300.0));
    assert_eq!(d(&table), "M100 0L0 0L0 100C50 100 100 200 100 200");
    // Elsewhere it starts a line of its own.
    let mut table = Table::new(&[line("line0001", 100, 100, "M0 0L100 0")]);
    table.pick(&["line0001"]);
    table.hand.take(Tool::Pen);
    table.click((400.0, 400.0));
    table.click((500.0, 400.0));
    assert_ne!(table.picked(), ["line0001"]);
}

#[test]
fn lines_are_joined_with_the_pen() {
    let two = || {
        let mut table = Table::new(&[line("line0001", 100, 100, "M0 0L100 0M0 100L100 100")]);
        assert!(table.hand.edit_points(&path("line0001")));
        table.hand.take(Tool::Pen);
        table
    };
    let mut table = two();
    table.click((200.0, 100.0));
    table.click((200.0, 200.0));
    assert_eq!(d(&table), "M0 0L100 0L100 100L0 100");
    assert_eq!(
        table.made,
        ["Joined lines of a path".replace("a path", "Line")]
    );
    // From its start, and around.
    let mut table = two();
    table.click((100.0, 100.0));
    table.click((200.0, 100.0));
    assert_eq!(d(&table), "M100 0L0 0ZM0 100L100 100");
    // A new point joins it from outside.
    let mut table = two();
    table.click((300.0, 100.0));
    table.click((200.0, 100.0));
    assert_eq!(d(&table), "M200 0L100 0L0 0M0 100L100 100");
    // And in the middle a line isn't joined: that is one more point.
    table.click((250.0, 250.0));
    table.click((200.0, 100.0));
    let count: Vec<usize> = places(&mut table).iter().map(Vec::len).collect();
    assert_eq!(count, [3, 2, 2]);
}

#[test]
fn the_pen_adds_points_and_takes_them_out() {
    let mut table = Table::new(&[line("line0001", 100, 100, "M0 0L100 0L100 100")]);
    table.hand.edit_points(&path("line0001"));
    table.hand.take(Tool::Pen);
    table.click((140.0, 102.0));
    assert_eq!(d(&table), "M0 0L40 0L100 0L100 100");
    assert_eq!(table.made, ["Added a point to Line"]);
    // It can be moved while it is added.
    table.drag((200.0, 150.0), (240.0, 150.0));
    assert_eq!(d(&table), "M0 0L40 0L100 0L140 50L100 100");
    table.drag((140.0, 100.0), (140.0, 80.0));
    assert_eq!(places(&mut table)[0][1], (140.0, 80.0));
    table.clicks((140.0, 80.0), 1, ALT);
    assert_eq!(d(&table), "M0 0L100 0L140 50L100 100");
    assert_eq!(table.made.last().unwrap(), "Removed a point of Line");
    table.click((200.0, 100.0));
    assert_eq!(table.hand.picked_points(), 1, "a click selects it");
}

fn square() -> Table {
    let mut table = Table::new(&[line("line0001", 100, 100, "M0 0L100 0L100 100L0 100Z")]);
    assert!(table.hand.edit_points(&path("line0001")));
    table
}

#[test]
fn points_are_moved() {
    let mut table = square();
    table.drag((200.0, 200.0), (240.0, 260.0));
    assert_eq!(
        places(&mut table),
        [[
            (100.0, 100.0),
            (200.0, 100.0),
            (240.0, 260.0),
            (100.0, 200.0)
        ]]
    );
    assert_eq!(table.place("line0001"), [100.0, 100.0, 140.0, 160.0]);
    assert_eq!(table.made, ["Moved a point of Line"]);
    // Past the others, so that the box starts elsewhere.
    table.drag((100.0, 100.0), (60.0, 40.0));
    assert_eq!(places(&mut table)[0][0], (60.0, 40.0));
    assert_eq!(places(&mut table)[0][2], (240.0, 260.0));
    // Several at once, and only one way with ⇧.
    table.click((200.0, 100.0));
    table.clicks((240.0, 260.0), 1, SHIFT);
    assert_eq!(table.hand.picked_points(), 2);
    table.drag_with((200.0, 100.0), (290.0, 107.0), SHIFT);
    let now = places(&mut table);
    assert_eq!((now[0][1], now[0][2]), ((290.0, 100.0), (330.0, 260.0)));
    // A click on one of them selects only that, and ⇧ lets go of it.
    table.click((290.0, 100.0));
    assert_eq!(table.hand.picked_points(), 1);
    table.clicks((290.0, 100.0), 1, SHIFT);
    assert_eq!(table.hand.picked_points(), 0);
}

#[test]
fn a_moved_point_catches_on_the_others() {
    let mut table = square();
    table.start((200.0, 200.0), (240.0, 103.0), NONE);
    assert!(!table.hand.shows.caught.is_empty());
    table.finish((240.0, 103.0), NONE);
    assert_eq!(places(&mut table)[0][2], (240.0, 100.0));
    // What is let go of halfway is where it was.
    let was = places(&mut table);
    table.start((240.0, 100.0), (300.0, 300.0), NONE);
    assert_ne!(places(&mut table), was);
    table.hand.cancel();
    table.finish((300.0, 300.0), NONE);
    assert_eq!(places(&mut table), was);
    assert_eq!(table.made.len(), 1);
}

#[test]
fn handles_bend_the_line() {
    let mut table = square();
    // ⌘ pulls them out of a point.
    table.drag_with((200.0, 100.0), (230.0, 100.0), COMMAND);
    assert_eq!(table.made, ["Bent Line"]);
    assert_eq!(knot(&mut table, 1).before, Some((170.0, 100.0)));
    assert_eq!(knot(&mut table, 1).after, Some((230.0, 100.0)));
    // One takes the other with it, unless ⌥ is held.
    table.drag((230.0, 100.0), (200.0, 140.0));
    assert_eq!(knot(&mut table, 1).before, Some((200.0, 60.0)));
    table.drag_with((200.0, 140.0), (240.0, 140.0), ALT);
    assert_eq!(knot(&mut table, 1).before, Some((200.0, 60.0)));
    assert_eq!(knot(&mut table, 1).after, Some((240.0, 140.0)));
    // Once they are loose they stay that way.
    table.drag((240.0, 140.0), (250.0, 100.0));
    assert_eq!(knot(&mut table, 1).before, Some((200.0, 60.0)));
    table.drag_with((250.0, 100.0), (260.0, 155.0), SHIFT);
    let after = knot(&mut table, 1).after.unwrap();
    assert!(
        ((after.0 - 200.0) - (after.1 - 100.0)).abs() < 0.01,
        "{after:?}"
    );
    // The box follows the line and not its handles.
    let bounds = table.place("line0001");
    assert!(bounds[1] < 100.0 && bounds[1] > 60.0, "{bounds:?}");
}

#[test]
fn a_point_becomes_round_and_sharp_again() {
    let mut table = square();
    table.clicks((200.0, 100.0), 2, NONE);
    assert_eq!(table.made, ["Rounded points of Line"]);
    assert!(d(&table).contains('C'));
    table.clicks((200.0, 100.0), 1, COMMAND);
    assert_eq!(d(&table), "M0 0L100 0L100 100L0 100Z");
    // All of them, when none is selected.
    table.hand.points.as_mut().unwrap().picked.clear();
    table.hand.act(Act::Round);
    table.take_in();
    assert_eq!(d(&table).matches('C').count(), 4);
    table.hand.act(Act::Sharpen);
    table.take_in();
    assert_eq!(d(&table), "M0 0L100 0L100 100L0 100Z");
    assert!(table.hand.can(Act::Round));
    table.hand.stop_points();
    assert!(!table.hand.can(Act::Round));
}

#[test]
fn a_line_between_two_points_is_moved_or_bent() {
    let mut table = square();
    table.drag((150.0, 100.0), (150.0, 60.0));
    assert_eq!(
        places(&mut table),
        [[(100.0, 60.0), (200.0, 60.0), (200.0, 200.0), (100.0, 200.0)]]
    );
    assert_eq!(table.hand.picked_points(), 2);
    table.drag_with((200.0, 130.0), (240.0, 130.0), COMMAND);
    let sheet = table.hand.lines().unwrap();
    let middle = sheet.curve.strands[0].piece(1).unwrap().at(0.5);
    let (x, y) = sheet.on_page(middle);
    assert_eq!((round(x), round(y)), (240.0, 130.0));
    // The line from the last point to the first is one as well.
    table.click((100.0, 130.0));
    let points = table.hand.points.as_ref().unwrap();
    assert_eq!(points.picked, [Spot::new(0, 3), Spot::new(0, 0)]);
}

#[test]
fn points_are_selected_with_a_box() {
    let mut table = square();
    table.start((180.0, 80.0), (220.0, 220.0), NONE);
    assert!(table.hand.shows.select.is_some());
    table.finish((220.0, 220.0), NONE);
    assert_eq!(table.hand.picked_points(), 2);
    table.drag_with((80.0, 80.0), (120.0, 120.0), SHIFT);
    assert_eq!(table.hand.picked_points(), 3);
    table.start((80.0, 180.0), (120.0, 220.0), SHIFT);
    assert_eq!(table.hand.picked_points(), 4);
    table.hand.cancel();
    assert_eq!(table.hand.picked_points(), 3);
    // A click beside them lets go of all, and two leave the path.
    table.click((400.0, 400.0));
    assert_eq!(table.hand.picked_points(), 0);
    assert!(table.hand.is_in_points());
    table.clicks((400.0, 400.0), 2, NONE);
    assert!(!table.hand.is_in_points());
    assert!(table.made.is_empty());
}

#[test]
fn the_keyboard_changes_points() {
    let mut table = square();
    table.hand.act(Act::SelectNext);
    table.hand.act(Act::SelectNext);
    table.hand.nudge((10.0, 0.0));
    table.hand.nudge((0.0, -5.0));
    table.take_in();
    assert_eq!(places(&mut table)[0][1], (210.0, 95.0));
    assert_eq!(table.made, ["Moved points of Line", "Moved points of Line"]);
    table.hand.act(Act::SelectPrevious);
    table.hand.act(Act::Remove);
    table.take_in();
    assert_eq!(
        places(&mut table),
        [[(210.0, 95.0), (200.0, 200.0), (100.0, 200.0)]]
    );
    // Without a selected point the arrows move all of it.
    table.hand.nudge((1.0, 0.0));
    table.take_in();
    assert_eq!(places(&mut table)[0][0], (211.0, 95.0));
    table.hand.act(Act::SelectAll);
    assert_eq!(table.hand.picked_points(), 3);
    table.hand.act(Act::Remove);
    table.take_in();
    assert!(table.doc.layer(path("line0001").first()).is_none());
    assert!(!table.hand.is_in_points());
}

#[test]
fn going_in_and_out() {
    let mut shape = line("line0001", 100, 100, "M0 0L100 0L100 100Z");
    shape["fill"] = json!("#2F9E80");
    let mut table = Table::new(&[
        shape,
        json!({"id": "text0001", "type": "text", "text": "Rent", "x": 300}),
        json!({"id": "frame001", "type": "frame", "x": 400, "w": 50, "h": 50}),
        json!({"id": "broken01", "type": "path", "x": 500, "w": 50, "h": 50}),
    ]);
    table.pick(&["line0001"]);
    table.hand.act(Act::SelectInside);
    assert!(table.hand.is_in_points());
    table.hand.act(Act::SelectInside);
    assert!(!table.hand.is_in_points());
    table.clicks((180.0, 120.0), 2, NONE);
    assert!(table.hand.is_in_points());
    table.hand.act(Act::SelectAround);
    assert!(!table.hand.is_in_points());
    assert_eq!(table.picked(), ["line0001"]);
    // Only what has points.
    for other in ["text0001", "frame001", "broken01", "nothing1"] {
        assert!(!table.hand.edit_points(&path(other)), "{other}");
    }
    // Something else that is selected, or gone, ends it.
    table.hand.edit_points(&path("line0001"));
    table.pick(&["text0001"]);
    assert!(!table.hand.is_in_points());
    table.hand.edit_points(&path("line0001"));
    table.edit(|draft| draft.remove(&path("line0001"), zoba_doc::Users::Refuse));
    assert!(!table.hand.is_in_points());
    table.hand.select_points();
    table.hand.step_points(1);
    assert!(!table.hand.remove_points() && !table.hand.nudge_points((1.0, 0.0)));
}

#[test]
fn other_tools_leave_the_points() {
    let mut table = square();
    table.click((100.0, 100.0));
    table.hand.take(Tool::Pen);
    assert_eq!(table.hand.picked_points(), 1);
    table.hand.take(Tool::Move);
    assert!(table.hand.is_in_points());
    table.hand.take(Tool::Draw(crate::Shape::Rect));
    assert!(!table.hand.is_in_points());
    table.hand.take(Tool::Pen);
    table.hand.take(Tool::Move);
    assert!(table.hand.points.is_none(), "there was no path yet");
}

#[test]
fn a_shape_becomes_a_path_once_it_is_changed() {
    let mut table = Table::new(&[
        json!({"id": "rect0001", "type": "rect", "x": 100, "y": 100, "w": 100, "h": 50, "radius": 10, "fill": "#17231F"}),
        json!({"id": "oval0001", "type": "ellipse", "x": 300, "y": 100, "w": 100, "h": 50}),
        json!({"id": "poly0001", "type": "polygon", "sides": 3, "x": 500, "y": 100, "w": 100, "h": 80}),
    ]);
    table.clicks((150.0, 120.0), 2, NONE);
    assert!(table.hand.is_in_points());
    assert_eq!(places(&mut table)[0].len(), 8);
    assert_eq!(table.keys("rect0001")["type"], "rect", "not before");
    table.drag((190.0, 150.0), (220.0, 190.0));
    let keys = table.keys("rect0001");
    assert_eq!(
        (&keys["type"], &keys["fill"]),
        (&json!("path"), &json!("#17231F"))
    );
    assert!(keys.get("radius").is_none());
    for (id, count) in [("oval0001", 4), ("poly0001", 3)] {
        assert!(table.hand.edit_points(&path(id)));
        assert_eq!(places(&mut table)[0].len(), count, "{id}");
        let last = places(&mut table)[0][0];
        table.drag(last, (last.0 + 20.0, last.1 - 20.0));
        assert_eq!(table.keys(id)["type"], "path");
        assert!(table.keys(id).get("sides").is_none());
    }
}

#[test]
fn a_path_in_another_scale_is_written_as_it_is_shown() {
    let mut table = Table::new(
        &[json!({"id": "logo0001", "type": "path", "x": 100, "y": 100,
        "w": 200, "h": 100, "box": [0, 0, 20, 10], "d": "M5 5L15 5L15 10", "fill": "#000000"})],
    );
    table.hand.edit_points(&path("logo0001"));
    assert_eq!(
        places(&mut table),
        [[(150.0, 150.0), (250.0, 150.0), (250.0, 200.0)]]
    );
    table.drag((250.0, 200.0), (270.0, 220.0));
    assert_eq!(
        places(&mut table),
        [[(150.0, 150.0), (250.0, 150.0), (270.0, 220.0)]]
    );
    assert!(table.keys("logo0001").get("box").is_none());
    assert_eq!(table.place("logo0001"), [150.0, 150.0, 120.0, 70.0]);
}

#[test]
fn the_part_of_a_component_is_changed_there_only() {
    let mut table = Table::new(&[
        json!({"id": "mark0001", "type": "frame", "component": true, "w": 100, "h": 100, "children": [
            line("line0001", 10, 10, "M0 0L50 0")]}),
        json!({"id": "use00001", "type": "use", "of": "mark0001", "x": 200}),
    ]);
    assert!(table.hand.edit_points(&path("use00001/line0001")));
    table.drag((260.0, 10.0), (260.0, 60.0));
    assert!(table.refused.is_empty(), "{:?}", table.refused);
    assert_eq!(places(&mut table), [[(210.0, 10.0), (260.0, 60.0)]]);
    assert_eq!(table.keys("line0001")["d"], "M0 0L50 0");
}

#[test]
fn what_the_pointer_is_over_is_known() {
    let mut table = square();
    let over = |table: &Table| table.hand.points.as_ref().unwrap().over;
    table.hand.point((101.0, 102.0), NONE);
    assert_eq!(over(&table), Some(Over::Knot(Spot::new(0, 0))));
    table.hand.point((150.0, 103.0), NONE);
    assert!(matches!(over(&table), Some(Over::Piece(_))));
    table.hand.point((150.0, 150.0), NONE);
    assert_eq!(over(&table), None);
    table.hand.point((101.0, 102.0), NONE);
    table.hand.leave();
    assert_eq!(over(&table), None);
    // From close by, the same distance is a longer one on the canvas.
    table.zoom(4.0);
    table.hand.point((410.0, 400.0), NONE);
    assert!(matches!(over(&table), Some(Over::Piece(_))));
}

/// Where every handle and point is on the page.
fn all_places(table: &mut Table) -> Vec<Place> {
    let sheet = table.hand.lines().unwrap();
    let places = sheet.curve.spots().flat_map(|(_, knot)| {
        let all = [Some(knot.at), knot.before, knot.after];
        all.map(|place| place.map(|place| sheet.on_page(place)))
    });
    places.map(Option::unwrap_or_default).collect()
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 60,
        rng_seed: RngSeed::Fixed(24),
        ..ProptestConfig::default()
    })]

    /// However a path is turned and mirrored, and whatever it is in, a point
    /// goes where it is dragged and everything else stays.
    #[test]
    fn only_what_is_dragged_moves(
        knots in prop::collection::vec((0_i32..200, 0_i32..200), 3..7),
        is_closed: bool,
        is_round: bool,
        angle in prop::sample::select(vec![0, 30, 90, 180, 217]),
        flip in prop::sample::select(vec!["none", "x", "y", "xy"]),
        outer in prop::sample::select(vec![0, 45, 270]),
        at in any::<Index>(),
        by in (-60_i32..60, -60_i32..60),
    ) {
        let mut own = Strand2::of(&knots, is_closed);
        if is_round {
            for at in 0..own.0.knots.len() {
                own.0.smooth(at);
            }
        }
        let curve = Curve { strands: vec![own.0] };
        let bounds = curve.bounds().unwrap();
        prop_assume!(bounds.w > 1.0 && bounds.h > 1.0);
        let d = curve.map(|(x, y)| (x - bounds.x, y - bounds.y)).svg();
        let mut table = Table::new(&[json!({
            "id": "group001", "type": "frame", "x": 300, "y": 200, "w": 400, "h": 400, "rotate": outer,
            "children": [{"id": "line0001", "type": "path", "x": 50, "y": 60, "w": bounds.w, "h": bounds.h,
                "d": d, "rotate": angle, "flip": flip}]})]);
        table.hand.edit_points(&path("line0001"));
        let was = all_places(&mut table);
        let knot = at.index(was.len() / 3);
        let from = was[knot * 3];
        // Points on top of each other are told apart by nobody.
        let beside = was.iter().step_by(3).filter(|own| (own.0 - from.0).hypot(own.1 - from.1) < 8.0);
        prop_assume!(beside.count() == 1);
        let to = (from.0 + f64::from(by.0), from.1 + f64::from(by.1));
        table.drag_with(from, to, CONTROL);
        let now = all_places(&mut table);
        prop_assert_eq!(now.len(), was.len());
        let moved = (by.0 != 0 || by.1 != 0) && f64::from(by.0).hypot(f64::from(by.1)) >= 3.0;
        for (index, (now, was)) in now.iter().zip(&was).enumerate() {
            let goes = moved && index / 3 == knot && *was != (0.0, 0.0);
            let aim = if goes { (was.0 + f64::from(by.0), was.1 + f64::from(by.1)) } else { *was };
            let off = (now.0 - aim.0).hypot(now.1 - aim.1);
            prop_assert!(off < 0.02, "{index}: {now:?} is not {aim:?}");
        }
    }
}

/// A line past some places, for the test above.
struct Strand2(zoba_draw::Strand);

impl Strand2 {
    fn of(places: &[(i32, i32)], is_closed: bool) -> Self {
        let knots = places
            .iter()
            .map(|(x, y)| Knot::new((f64::from(*x), f64::from(*y))));
        Self(zoba_draw::Strand {
            knots: knots.collect(),
            is_closed,
        })
    }
}
