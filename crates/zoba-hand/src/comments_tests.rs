//
//  Zoba
//  comments_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use proptest::prelude::*;
use serde_json::json;
use zoba_draw::Look;

use super::*;
use crate::{
    Extras, Keys, Showing, Tool,
    testing::{Table, page, studio},
};

const THEN: &str = "2026-12-24T03:00:00Z";

fn table() -> Table {
    let turned = json!({"id": "two00000", "type": "frame", "x": 400, "y": 300, "w": 200, "h": 100,
        "rotate": 30, "fill": "#D8D4C8", "children": [
            {"id": "in000000", "type": "rect", "x": 20, "y": 20, "w": 50, "h": 50}]});
    let one = json!({"id": "one00000", "type": "rect", "x": 100, "y": 100, "w": 100, "h": 60,
        "fill": "#D8D4C8"});
    Table::new(&[one, turned])
}

fn id(text: &str) -> Id {
    text.parse().unwrap()
}

/// Has somebody else write a comment.
fn remark(table: &mut Table, on: Id, x: f64, y: f64) -> Id {
    let mut made = None;
    table.edit(|draft| {
        let first = Reply {
            by: "Rudo".into(),
            agent: false,
            at: THEN.into(),
            text: "Too close".into(),
        };
        made = Some(draft.add_comment(NewComment { on, x, y, first })?);
        Ok(())
    });
    made.unwrap()
}

/// The colour at a point of the canvas, with nothing but what the hand shows.
fn color_at(table: &mut Table, x: i32, y: i32) -> Color {
    let mut surface = skia_safe::surfaces::raster_n32_premul((1000, 800)).unwrap();
    let canvas = surface.canvas();
    canvas.clear(skia_safe::Color::WHITE);
    let mut artist = zoba_draw::Artist::new(studio().stock());
    canvas.save();
    canvas.concat(&table.hand.camera().way().matrix());
    for laid in table.hand.view().page(table.hand.page()) {
        artist.draw(canvas, &laid.node, &Look::default());
    }
    canvas.restore();
    table.hand.draw(canvas, &Showing::default());
    let color = surface.peek_pixels().unwrap().get_color((x, y));
    Color::rgb(color.r(), color.g(), color.b())
}

#[test]
fn comments_have_marks_one_can_press() {
    let mut table = table();
    let one = remark(&mut table, id("one00000"), 20.0, 30.0);
    let two = remark(&mut table, page(), 30.0, 30.0);
    let color = Busy::color_of("Rudo");
    assert_eq!(color_at(&mut table, 124, 126), color, "on the layer");
    assert_eq!(color_at(&mut table, 34, 26), color, "on the page");
    assert_eq!(table.hand.comment_at((130.0, 120.0)), Some(one));
    assert_eq!(
        table.hand.comment_place(Remark::Old(two)),
        Some(Rect::new(30.0, 4.0, 26.0, 26.0))
    );
    table.hand.point((130.0, 120.0), Keys::default());
    assert_eq!(table.hand.hovered(), None);
    table.click((130.0, 120.0));
    assert_eq!(table.asked, [format!("read {one}")]);
    assert_eq!(table.picked(), [""; 0]);
    table.edit(|draft| draft.resolve(one, true));
    assert_eq!(table.hand.comment_at((130.0, 120.0)), None);
    // One that is read is there anyway.
    table.hand.attend(Some(Remark::Old(one)));
    assert_eq!(table.hand.comment_at((130.0, 120.0)), Some(one));
    table.hand.show_extras(Extras {
        comments: false,
        ..Extras::default()
    });
    assert_eq!(table.hand.comment_at((36.0, 20.0)), None);
    assert_eq!(table.hand.comment_at((130.0, 120.0)), Some(one));
    table.hand.attend(None);
    assert_eq!(table.hand.comment_at((130.0, 120.0)), None);
}

#[test]
fn a_comment_is_written_answered_and_dealt_with() {
    let mut table = table();
    table.hand.take(Tool::Comment);
    table.click((150.0, 120.0));
    let (on, x, y) = table.comments.pop().unwrap();
    assert_eq!((on.as_str(), x, y), ("one00000", 50.0, 20.0));
    let new = Remark::New { on: id(&on), x, y };
    table.hand.attend(Some(new));
    // Its mark is there while it is written, and isn't one to read.
    let place = Rect::new(150.0, 94.0, 26.0, 26.0);
    assert_eq!(table.hand.comment_place(new), Some(place));
    assert_eq!(table.hand.comment_at((160.0, 110.0)), None);
    assert!(
        table
            .hand
            .add_comment((id(&on), x, y), " Too close \n", THEN)
    );
    table.take_in();
    let Some(Remark::Old(own)) = table.hand.remark() else {
        panic!("it is read from now on");
    };
    let comment = table.doc.comment(own).unwrap();
    assert_eq!(
        (&*comment.first.by, &*comment.first.text),
        (YOU, "Too close")
    );
    assert_eq!((&*comment.first.at, comment.first.agent), (THEN, false));
    assert!(table.hand.answer_comment(own, "Not any more", THEN));
    table.take_in();
    assert!(table.hand.reword_comment(own, "Too far"));
    table.take_in();
    assert!(table.hand.resolve_comment(own, true));
    table.take_in();
    let comment = table.doc.comment(own).unwrap();
    assert_eq!(&*comment.first.text, "Too far");
    assert_eq!(&*comment.replies[0].text, "Not any more");
    assert!(comment.resolved);
    assert!(table.hand.resolve_comment(own, false));
    table.take_in();
    assert!(table.hand.remove_comment(own));
    table.take_in();
    assert!(table.doc.comment(own).is_none());
    assert_eq!(
        table.made,
        [
            "Commented on a rectangle",
            "Answered a comment",
            "Changed a comment",
            "Dealt with a comment",
            "Opened a comment again",
            "Removed a comment",
        ]
    );
    // There is nothing to answer any more.
    assert!(!table.hand.answer_comment(own, "Hello?", THEN));
    table.take_in();
    assert_eq!(table.refused.len(), 1);
    assert!(table.hand.add_comment((page(), 3.0, 4.0), "Page", THEN));
    table.take_in();
    assert_eq!(table.made.last().unwrap(), "Commented on Page 1");
    assert!(
        !table
            .hand
            .add_comment((id("gone0000"), 3.0, 4.0), "Page", THEN)
    );
    assert_eq!(table.hand.remark(), None);
}

#[test]
fn a_mark_is_dragged_to_another_place() {
    let mut table = table();
    let own = remark(&mut table, id("one00000"), 20.0, 30.0);
    // Its point is at 120, 130 and it is pressed 10 right and 10 up of that.
    table.drag((130.0, 120.0), (330.0, 120.0));
    let comment = table.doc.comment(own).unwrap();
    assert_eq!(comment.on, page());
    assert_eq!((comment.x.get(), comment.y.get()), (320.0, 130.0));
    table.drag((330.0, 120.0), (160.0, 130.0));
    let comment = table.doc.comment(own).unwrap();
    assert_eq!(comment.on, id("one00000"));
    assert_eq!((comment.x.get(), comment.y.get()), (50.0, 40.0));
    assert_eq!(table.made, ["Moved a comment", "Moved a comment"]);
    assert!(table.asked.is_empty(), "it isn't read");
    // Esc leaves it where it was.
    table.start((160.0, 130.0), (500.0, 500.0), Keys::default());
    table.hand.cancel();
    table.take_in();
    assert_eq!(table.doc.comment(own).unwrap().on, id("one00000"));
    assert_eq!(table.hand.comment_at((160.0, 130.0)), Some(own));
}

#[test]
fn what_is_read_comes_into_view_with_room_beside_it() {
    let mut table = table();
    let far = remark(&mut table, page(), 3000.0, 2000.0);
    table.hand.attend(Some(Remark::Old(far)));
    table.hand.show_remark();
    let place = table.hand.comment_place(Remark::Old(far)).unwrap();
    assert!(place.x >= MARGIN && place.y >= MARGIN);
    assert!(place.right() + ROOM.0 <= 1000.0 - MARGIN + 0.01);
    assert!(place.bottom() + ROOM.1 <= 800.0 - MARGIN + 0.01);
    // It doesn't move when there is room already.
    let before = table.hand.camera();
    table.hand.show_remark();
    assert_eq!(table.hand.camera(), before);
    // One on another page isn't anywhere here.
    table.edit(|draft| {
        draft.add_page("Other", None);
        Ok(())
    });
    let other = table.doc.pages()[1].id;
    table.hand.turn_to(other);
    assert_eq!(table.hand.comment_place(Remark::Old(far)), None);
    table.hand.show_remark();
}

proptest! {
    #![proptest_config(zoba_file::testing::config(200))]

    /// A comment is where somebody clicked, whatever it is on and from
    /// wherever they look.
    #[test]
    fn a_comment_is_where_somebody_clicked(
        x in 0.0..1000.0_f64,
        y in 0.0..800.0_f64,
        zoom in 0.3..3.0_f64,
    ) {
        let mut table = table();
        table.hand.zoom(zoom, (400.0, 300.0));
        let (on, left, top) = table.hand.remark_at((x, y));
        let place = table.hand.place_on(on, (left, top)).unwrap();
        prop_assert!((place.0 - x).abs() < 1e-6 && (place.1 - y).abs() < 1e-6);
        // Never on what only a use shows.
        prop_assert!(table.doc.page_of(on).is_some());
    }
}

#[test]
fn a_comment_is_on_the_innermost_layer() {
    let table = table();
    let on = |x: f64, y: f64| table.hand.remark_at((x, y)).0.to_string();
    assert_eq!(on(150.0, 130.0), "one00000");
    assert_eq!(on(500.0, 350.0), "two00000");
}
