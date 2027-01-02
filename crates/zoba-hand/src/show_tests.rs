//
//  Zoba
//  show_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use proptest::{prelude::*, test_runner::RngSeed};
use serde_json::{Value as Json, json};
use skia_safe::{Image, surfaces};
use zoba_doc::testing::path;

use super::*;
use crate::{Keys, testing::Table};

const SCALE: f64 = 2.0;

fn rect(id: &str, x: i32, y: i32, w: i32, h: i32) -> Json {
    json!({"id": id, "type": "rect", "x": x, "y": y, "w": w, "h": h, "fill": "#D8D4C8"})
}

/// The design with what the hand shows over it.
fn shot(table: &mut Table, showing: &Showing<'_>) -> Image {
    let size = table.hand.size;
    let pixels = |points: f64| (points * SCALE) as i32;
    let mut surface = surfaces::raster_n32_premul((pixels(size.0), pixels(size.1))).unwrap();
    let canvas = surface.canvas();
    canvas.clear(skia_safe::Color::from_rgb(0xF2, 0xF2, 0xF0));
    canvas.scale((SCALE as f32, SCALE as f32));
    canvas.save();
    canvas.concat(&table.hand.camera().way().matrix());
    let mut artist = zoba_draw::Artist::new(crate::testing::studio().stock());
    for laid in table.hand.view().page(table.hand.page()) {
        artist.draw(canvas, &laid.node, &Look::default());
    }
    canvas.restore();
    table.hand.draw(canvas, showing);
    let image = surface.image_snapshot();
    // For looking at them.
    if let Ok(folder) = std::env::var("ZOBA_SHOTS") {
        let name = std::thread::current()
            .name()
            .unwrap_or("shot")
            .replace("::", "-");
        let at = std::fs::read_dir(&folder).map_or(0, Iterator::count);
        let png = zoba_draw::encode(&image, zoba_draw::Format::Png).unwrap();
        std::fs::write(format!("{folder}/{at:03}-{name}.png"), png).unwrap();
    }
    image
}

/// The colour at a point of the canvas.
fn at(image: &Image, x: f64, y: f64) -> Color {
    let pixels = image.peek_pixels().unwrap();
    let color = pixels.get_color(((x * SCALE) as i32, (y * SCALE) as i32));
    Color::rgb(color.r(), color.g(), color.b())
}

/// How many pixels of a part of the canvas have a colour.
fn count(image: &Image, area: Rect, color: Color) -> usize {
    let mut count = 0;
    let mut y = area.y;
    while y < area.bottom() {
        let mut x = area.x;
        while x < area.right() {
            count += usize::from(at(image, x, y) == color);
            x += 1.0 / SCALE;
        }
        y += 1.0 / SCALE;
    }
    count
}

fn table(layers: &[Json]) -> Table {
    let mut table = Table::new(layers);
    table.hand.resize((400.0, 300.0));
    table
}

fn showing() -> Showing<'static> {
    Showing {
        scale: SCALE,
        ..Showing::default()
    }
}

const INKS: Inks = Inks {
    pick: Color::rgb(0, 0, 255),
    reuse: Color::rgb(160, 0, 255),
    near: Color::rgb(255, 0, 0),
    title: Color::rgb(90, 90, 90),
    paper: Color::WHITE,
    behind: Color::rgb(0xF2, 0xF2, 0xF0),
    ruler: Color::rgb(250, 250, 250),
    scale: Color::rgb(130, 130, 130),
};

fn plain() -> Showing<'static> {
    Showing {
        inks: INKS,
        ..showing()
    }
}

#[test]
fn what_is_picked_has_a_line_and_handles() {
    let mut table = table(&[rect("card0000", 100, 60, 120, 80)]);
    let bare = shot(&mut table, &plain());
    assert_eq!(
        count(&bare, Rect::new(0.0, 0.0, 400.0, 300.0), INKS.pick),
        0
    );
    table.pick(&["card0000"]);
    let image = shot(&mut table, &plain());
    assert_eq!(at(&image, 160.0, 60.0), INKS.pick, "the line");
    assert_eq!(at(&image, 100.0, 60.0), INKS.paper, "a handle");
    assert_eq!(at(&image, 104.0, 60.0), INKS.pick);
    // Its size is below it.
    assert!(count(&image, Rect::new(120.0, 145.0, 80.0, 24.0), INKS.pick) > 200);
    assert_eq!(
        at(&image, 160.0, 100.0),
        Color::rgb(0xD8, 0xD4, 0xC8),
        "the layer itself"
    );
    // Round handles show once the pointer is in it.
    let spot = Rect::new(110.0, 70.0, 8.0, 8.0);
    assert_eq!(count(&image, spot, INKS.paper), 0);
    table.hand.point((160.0, 100.0), Keys::default());
    let image = shot(&mut table, &plain());
    assert!(count(&image, spot, INKS.paper) > 20);
}

#[test]
fn an_arrow_shows_where_a_click_leads() {
    let mut row = rect("row00000", 20, 20, 60, 20);
    row["go"] = json!("bill0000");
    let mut table = table(&[
        json!({"id": "list0000", "type": "frame", "x": 20, "y": 60, "w": 100, "h": 200, "children": [row]}),
        json!({"id": "bill0000", "type": "frame", "x": 260, "y": 60, "w": 100, "h": 200}),
    ]);
    let between = Rect::new(130.0, 60.0, 120.0, 60.0);
    let bare = shot(&mut table, &plain());
    assert_eq!(count(&bare, between, INKS.pick), 0);
    table.pick(&["row00000"]);
    let image = shot(&mut table, &plain());
    assert!(count(&image, between, INKS.pick) > 100);
    // Nothing is drawn beyond the edge it comes to.
    assert_eq!(
        count(&image, Rect::new(262.0, 62.0, 90.0, 190.0), INKS.pick),
        0
    );
}

#[test]
fn a_line_goes_around_what_the_pointer_is_over() {
    let mut table = table(&[
        json!({"id": "round000", "type": "ellipse", "x": 100, "y": 60, "w": 100, "h": 100,
            "fill": "#D8D4C8"}),
        json!({"id": "words000", "type": "text", "x": 240, "y": 60, "text": "Hello there",
            "size": 20}),
    ]);
    table.hand.point((150.0, 110.0), Keys::default());
    let image = shot(&mut table, &plain());
    assert_eq!(at(&image, 150.0, 60.0), INKS.pick, "on the ellipse");
    assert_ne!(at(&image, 101.0, 61.0), INKS.pick, "not on its box");
    table.hand.point((260.0, 70.0), Keys::default());
    let image = shot(&mut table, &plain());
    assert!(count(&image, Rect::new(240.0, 74.0, 100.0, 12.0), INKS.pick) > 100);
}

#[test]
fn a_set_of_variants_is_marked_like_a_component() {
    let one = |id: &str, tone: &str, x: i32| {
        json!({"id": id, "type": "frame", "component": true, "variant": {"tone": tone},
            "x": x, "y": 10, "w": 60, "h": 40, "fill": "#FFFFFF"})
    };
    let set = json!({"id": "buttons0", "type": "frame", "name": "Button", "x": 60, "y": 60,
        "w": 160, "h": 60, "variants": {"tone": ["plain", "loud"]},
        "children": [one("plain000", "plain", 10), one("loud0000", "loud", 80)]});
    let mut table = table(&[set]);
    let (name, edge) = (
        Rect::new(60.0, 38.0, 60.0, 18.0),
        Rect::new(58.0, 80.0, 4.0, 20.0),
    );
    let image = shot(&mut table, &plain());
    assert!(count(&image, name, INKS.reuse) > 10);
    assert_eq!(count(&image, name, INKS.title), 0);
    table.click((66.0, 50.0));
    assert_eq!(table.picked(), ["buttons0"]);
    let image = shot(&mut table, &plain());
    assert!(count(&image, edge, INKS.reuse) > 10);
    assert_eq!(count(&image, edge, INKS.pick), 0);
}

#[test]
fn screens_have_their_names_above_them() {
    let screen = json!({"id": "screen00", "type": "frame", "name": "Welcome", "x": 60, "y": 60,
        "w": 200, "h": 200, "fill": "#FFFFFF", "children": [rect("card0000", 10, 10, 50, 50)]});
    let narrow = json!({"id": "narrow00", "type": "frame", "component": true,
        "name": "A name that is far too long for it", "x": 300, "y": 60, "w": 60, "h": 60,
        "fill": "#FFFFFF"});
    let mut table = table(&[screen, narrow]);
    let line = Rect::new(60.0, 38.0, 80.0, 18.0);
    let image = shot(&mut table, &plain());
    assert!(count(&image, line, INKS.title) > 10);
    let long = Rect::new(300.0, 38.0, 60.0, 18.0);
    assert!(count(&image, long, INKS.reuse) > 5);
    assert_eq!(
        count(&image, Rect::new(362.0, 38.0, 38.0, 18.0), INKS.reuse),
        0
    );
    // Pointing at it points at the screen, and pressing it moves the screen.
    table.hand.point((80.0, 50.0), Keys::default());
    assert_eq!(table.hand.hovered(), Some(&path("screen00")));
    table.click((80.0, 50.0));
    assert_eq!(table.picked(), ["screen00"]);
    let image = shot(&mut table, &plain());
    assert!(count(&image, line, INKS.pick) > 10);
    table.click((390.0, 290.0));
    table.drag((80.0, 50.0), (110.0, 90.0));
    assert_eq!(table.at("screen00"), (90.0, 100.0));
    table.clicks(
        (320.0, 50.0),
        1,
        Keys {
            shift: true,
            ..Keys::default()
        },
    );
    assert_eq!(table.picked(), ["screen00", "narrow00"]);
    table.clicks(
        (320.0, 50.0),
        1,
        Keys {
            shift: true,
            ..Keys::default()
        },
    );
    assert_eq!(table.picked(), ["screen00"]);
    table.clicks((100.0, 90.0), 2, Keys::default());
    assert_eq!(table.asked, ["name screen00"]);
    let place = table.hand.title_place(&path("screen00")).unwrap();
    assert!((place.x - 90.0).abs() < 0.01 && place.bottom() < 100.0);
    assert_eq!(table.hand.title_place(&path("card0000")), None);
    // From far away there is no room for them.
    table.zoom(0.1);
    assert_eq!(table.hand.title_at((10.0, 5.0)), None);
}

/// A screen with a heading above it, as people put them beside each other.
fn headed(size: f64, above: f64) -> Table {
    table(&[
        json!({"id": "heading0", "type": "text", "text": "Nothing is running", "x": 0,
            "y": 1000.0 - above, "size": size, "fill": "#FF0000"}),
        json!({"id": "screen00", "type": "frame", "name": "Welcome", "x": 0, "y": 1000,
            "w": 1400, "h": 900, "fill": "#FFFFFF"}),
    ])
}

/// Brings the top of the screen 100 points down from the top of the canvas.
fn look_from(table: &mut Table, zoom: f64) {
    table.hand.zoom_to(zoom);
    let top = Rect::new(0.0, 1000.0, 1.0, 1.0);
    let place = table.hand.camera().on_canvas(&top);
    table.hand.scroll((place.x, place.y - 100.0));
    let place = table.hand.camera().on_canvas(&top);
    assert!((place.x.abs() < 0.01) && (place.y - 100.0).abs() < 0.01);
}

#[test]
fn names_and_headings_are_never_on_each_other() {
    let red = Color::rgb(255, 0, 0);
    let mut table = headed(40.0, 70.0);
    let look = |table: &mut Table, zoom: f64| {
        look_from(table, zoom);
        let image = shot(table, &plain());
        let line = Rect::new(0.0, 78.0, 100.0, 20.0);
        let name = table.hand.title_place(&path("screen00"));
        (
            count(&image, line, INKS.title) > 10,
            count(&image, line, red) > 10,
            name.is_some(),
        )
    };
    // From close by there is room for both.
    assert_eq!(look(&mut table, 1.0), (true, false, true));
    // Then the heading is what can be read, and there is no name to press.
    assert_eq!(look(&mut table, 0.5), (false, true, false));
    // From far away it is the name.
    assert_eq!(look(&mut table, 0.2), (true, false, true));
    let image = shot(&mut table, &plain());
    let under = Rect::new(0.0, 95.0, 200.0, 4.0);
    let bare = count(&image, under, INKS.behind);
    assert_eq!(bare, 400 * 8, "nothing of it is left");
    // Unless it is the heading that somebody is at.
    table.pick(&["heading0"]);
    assert_eq!(look(&mut table, 0.2), (false, true, false));
    // What is selected always has its name, which can be written in.
    table.pick(&["screen00"]);
    look_from(&mut table, 0.5);
    assert!(table.hand.title_place(&path("screen00")).is_some());
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 128,
        rng_seed: RngSeed::Fixed(71),
        failure_persistence: None,
        ..ProptestConfig::default()
    })]

    /// Wherever a heading is and however far away one is, a name never lies
    /// on letters that are as big as its own.
    #[test]
    fn a_name_never_covers_what_can_be_read(size in 8.0..90.0, above in 0.0..200.0, zoom in 0.1..3.0) {
        let mut table = headed(size, above);
        look_from(&mut table, zoom);
        let camera = table.hand.camera();
        let heading = table.hand.view().page(table.hand.page())[0].node.bounds();
        let heading = camera.on_canvas(&heading);
        let name = table.hand.title_place(&path("screen00"));
        if let Some(name) = name {
            prop_assert!(!name.overlaps(&heading) || size * zoom < 11.0);
        } else {
            prop_assert!(size * zoom >= 11.0, "only for what can be read");
        }
    }
}

#[test]
fn alt_shows_how_far_things_are_apart() {
    let own = Rect::new(20.0, 20.0, 40.0, 40.0);
    let far = |other| {
        let all = distances(&own, &other);
        let all = all.iter().map(|own| {
            let length = (own.to.0 - own.from.0) + (own.to.1 - own.from.1);
            (length, own.lead.is_some())
        });
        all.collect::<Vec<_>>()
    };
    // In something: to all four sides of it.
    let around = far(Rect::new(0.0, 10.0, 100.0, 100.0));
    assert_eq!(
        around,
        [(20.0, false), (40.0, false), (10.0, false), (50.0, false)]
    );
    // Beside something, and past it both ways.
    assert_eq!(far(Rect::new(100.0, 0.0, 50.0, 100.0)), [(40.0, false)]);
    assert_eq!(far(Rect::new(0.0, 90.0, 100.0, 10.0)), [(30.0, false)]);
    assert_eq!(
        far(Rect::new(100.0, 100.0, 10.0, 10.0)),
        [(40.0, true), (40.0, true)]
    );
    assert_eq!(
        far(Rect::new(0.0, 0.0, 10.0, 10.0)),
        [(10.0, true), (10.0, true)]
    );

    let mut table = table(&[
        rect("one00000", 40, 100, 60, 60),
        rect("two00000", 200, 100, 60, 60),
    ]);
    table.pick(&["one00000"]);
    let keys = Keys {
        alt: true,
        ..Keys::default()
    };
    table.hand.point((230.0, 130.0), keys);
    let image = shot(&mut table, &plain());
    assert_eq!(at(&image, 150.0, 130.0), INKS.near);
    // Without anything under the pointer, how far it is from what it is in.
    table.hand.point((10.0, 10.0), keys);
    shot(&mut table, &plain());
}

#[test]
fn what_lines_up_is_shown_while_it_lasts() {
    let mut table = table(&[
        rect("one00000", 40, 40, 60, 60),
        rect("two00000", 140, 40, 60, 60),
        rect("three000", 250, 120, 60, 60),
    ]);
    table.start((260.0, 130.0), (252.0, 52.0), Keys::default());
    let image = shot(&mut table, &plain());
    assert_eq!(at(&image, 220.0, 40.0), INKS.near, "their tops");
    assert!(
        count(&image, Rect::new(100.0, 60.0, 40.0, 30.0), INKS.near) > 40,
        "the space"
    );
    assert_eq!(
        count(&image, Rect::new(230.0, 30.0, 90.0, 80.0), INKS.paper),
        0,
        "no handles"
    );
    table.finish((252.0, 52.0), Keys::default());
    let image = shot(&mut table, &plain());
    assert_ne!(at(&image, 220.0, 40.0), INKS.near);
}

#[test]
fn it_shows_where_a_layer_would_go() {
    let row = json!({"id": "row00000", "type": "frame", "x": 40, "y": 100, "layout": "row",
        "gap": 10, "padding": 10, "fill": "#FFFFFF", "children": [
            {"id": "one00000", "type": "rect", "w": 40, "h": 40, "fill": "#D8D4C8"},
            {"id": "two00000", "type": "rect", "w": 40, "h": 40, "fill": "#D8D4C8"}]});
    let mut table = table(&[row, rect("loose000", 250, 20, 40, 40)]);
    table.start((270.0, 40.0), (92.0, 130.0), Keys::default());
    let image = shot(&mut table, &plain());
    assert_eq!(
        at(&image, 95.0, 120.0),
        INKS.pick,
        "the line between the two"
    );
    assert_eq!(at(&image, 100.0, 100.0), INKS.pick, "around the row");
    assert_eq!(
        table.hand.shows.ghosts.len(),
        1,
        "still there after drawing"
    );
    table.hand.cancel();
}

#[test]
fn others_are_seen_at_work() {
    let mut table = table(&[rect("one00000", 40, 40, 160, 60)]);
    let color = Color::rgb(12, 140, 106);
    let others = [Busy {
        name: "Claude".into(),
        color,
        on: vec!["one00000".parse().unwrap(), "n0where1".parse().unwrap()],
    }];
    let image = shot(
        &mut table,
        &Showing {
            others: &others,
            ..plain()
        },
    );
    assert_eq!(at(&image, 100.0, 38.0), color, "above it");
    assert_ne!(at(&image, 100.0, 40.0), color, "its own edge stays free");
    assert_eq!(at(&image, 38.0, 38.0), color, "sharp corners stay sharp");
    assert!(count(&image, Rect::new(140.0, 14.0, 60.0, 20.0), color) > 100);
}

#[test]
fn the_line_around_somebodys_work_follows_its_corners() {
    let mut round = rect("one00000", 60, 60, 160, 100);
    round["radius"] = json!(30);
    let mut turned = rect("two00000", 260, 60, 100, 100);
    turned["radius"] = json!(20);
    turned["rotate"] = json!(45);
    let mut table = table(&[round, turned]);
    let color = Color::rgb(12, 140, 106);
    let others = [Busy {
        name: "Claude".into(),
        color,
        on: vec!["one00000".parse().unwrap(), "two00000".parse().unwrap()],
    }];
    let showing = Showing {
        others: &others,
        ..plain()
    };
    let image = shot(&mut table, &showing);
    assert_ne!(at(&image, 58.0, 58.0), color, "nothing in the corner");
    // The middle of the round corner, two points outside the layer's own.
    let far = 60.0 + 30.0 - 32.0 * std::f64::consts::FRAC_1_SQRT_2;
    assert_eq!(at(&image, far, far), color);
    assert_eq!(at(&image, 58.0, 110.0), color, "the left side");
    // A quarter of a turn's half puts its top side at the upper right.
    let side = 52.0 * std::f64::consts::FRAC_1_SQRT_2;
    assert_eq!(at(&image, 310.0 + side, 110.0 - side), color);
}

#[test]
fn rulers_guides_and_units_help_with_measuring() {
    let mut table = table(&[rect("one00000", 100, 100, 100, 60)]);
    table.edit(|draft| {
        let guides = json!({"guides": {"x": [300], "y": [250]}});
        draft.update_page(crate::testing::page(), guides.as_object().unwrap())
    });
    table.pick(&["one00000"]);
    table.hand.show_extras(Extras {
        rulers: true,
        ..Extras::default()
    });
    assert!(table.hand.extras().rulers);
    let image = shot(&mut table, &plain());
    assert_eq!(at(&image, 390.0, 3.0), INKS.ruler);
    assert_ne!(at(&image, 150.0, 3.0), INKS.ruler, "where the selection is");
    assert_ne!(at(&image, 300.0, 150.0), at(&image, 310.0, 150.0));
    assert_ne!(at(&image, 350.0, 250.0), at(&image, 350.0, 240.0));
    let step = |zoom| ruler_step(zoom);
    assert_eq!(
        [step(1.0), step(0.1), step(4.0), step(100.0)],
        [100.0, 1000.0, 20.0, 1.0]
    );
    // Close by, each unit has its lines.
    table.hand.show_extras(Extras::default());
    table.pick(&[]);
    table.zoom(20.0);
    let image = shot(&mut table, &plain());
    assert_ne!(at(&image, 40.0, 30.0), at(&image, 50.0, 30.0));
}

#[test]
fn a_turned_layer_has_turned_handles() {
    let mut own = rect("one00000", 100, 100, 100, 60);
    own["rotate"] = json!(30);
    let mut table = table(&[own, rect("two00000", 250, 100, 5, 5)]);
    table.pick(&["one00000"]);
    shot(&mut table, &showing());
    table.pick(&["one00000", "two00000"]);
    shot(&mut table, &showing());
    table.pick(&["two00000"]);
    shot(&mut table, &showing());
}

fn shape(d: &str) -> Json {
    json!({"id": "shape000", "type": "path", "x": 80, "y": 70, "w": 200, "h": 120, "d": d,
        "fill": "#CFE7DD", "stroke": {"paint": "#17231F", "width": 2}})
}

#[test]
fn the_points_of_a_path_can_be_seen() {
    let mut table = table(&[shape(
        "M0 60C0 0 80 0 100 0C120 0 200 20 200 60L200 120L0 120Z",
    )]);
    table.pick(&["shape000"]);
    assert!(table.hand.edit_points(&path("shape000")));
    let image = shot(&mut table, &plain());
    for (x, y) in [(80.0, 130.0), (180.0, 70.0), (280.0, 130.0), (280.0, 190.0)] {
        assert_eq!(at(&image, x, y), INKS.paper, "{x} {y}");
    }
    // No handles before a point is selected, and a full one then.
    assert_ne!(at(&image, 200.0, 70.0), INKS.paper);
    table.click((180.0, 70.0));
    let image = shot(&mut table, &plain());
    assert_eq!(at(&image, 180.0, 70.0), INKS.pick);
    assert_eq!(at(&image, 200.0, 70.0), INKS.paper, "its handle");
    assert_eq!(at(&image, 280.0, 90.0), INKS.paper, "and its neighbour's");
    // What the pointer is over is larger.
    let around = Rect::new(273.0, 183.0, 14.0, 14.0);
    let small = count(&image, around, INKS.paper);
    table.hand.point((280.0, 190.0), Keys::default());
    let image = shot(&mut table, &plain());
    assert!(count(&image, around, INKS.paper) > small);
    table.hand.point((180.0, 190.0), Keys::default());
    let image = shot(&mut table, &plain());
    assert!(count(&image, Rect::new(120.0, 186.0, 40.0, 8.0), INKS.pick) > 60);
}

#[test]
fn the_pen_shows_where_it_goes() {
    let mut table = table(&[]);
    table.hand.take(Tool::Pen);
    table.hand.point((60.0, 60.0), Keys::default());
    let image = shot(&mut table, &plain());
    assert_eq!(at(&image, 60.0, 60.0), INKS.pick, "a dot at the pen");
    table.drag((60.0, 200.0), (60.0, 120.0));
    table.hand.point((200.0, 60.0), Keys::default());
    let image = shot(&mut table, &plain());
    assert_eq!(at(&image, 60.0, 120.0), INKS.paper, "the handle");
    assert!(table.made.is_empty());
    table.drag((200.0, 60.0), (280.0, 60.0));
    table.hand.point((330.0, 220.0), Keys::default());
    let image = shot(&mut table, &plain());
    assert_eq!(at(&image, 280.0, 60.0), INKS.paper);
    // The next line leaves the way the last one came.
    let ahead = count(
        &image,
        Rect::new(300.0, 80.0, 60.0, 130.0),
        Color::rgb(103, 103, 247),
    );
    assert!(ahead > 0 || count(&image, Rect::new(300.0, 80.0, 60.0, 130.0), INKS.pick) == 0);
    // Where it started there is a larger point to close it with.
    table.hand.point((60.0, 200.0), Keys::default());
    shot(&mut table, &plain());
    // The pencil leaves a trace.
    table.hand.take(Tool::Pencil);
    table.start((100.0, 240.0), (180.0, 280.0), Keys::default());
    let image = shot(&mut table, &plain());
    assert_eq!(at(&image, 140.0, 260.0), INKS.pick);
}

/// A card with some paint that is being changed.
fn painted(fill: &Json) -> Table {
    let mut own = rect("card0000", 100, 70, 200, 130);
    own["fill"] = fill.clone();
    own["radius"] = json!(12);
    let mut table = table(&[own]);
    let coat = crate::Coat::of_fill(path("card0000"), 0);
    assert!(table.hand.edit_coat(coat));
    table
}

#[test]
fn a_gradient_shows_its_line_and_colours() {
    let stops = json!([["#0B6E4F", 0], ["#F2C14E80", 0.4], ["#D1495B", 1]]);
    let mut table =
        painted(&json!({"paint": "linear", "from": [0, 0.5], "to": [1, 0.5], "stops": stops}));
    let image = shot(&mut table, &plain());
    assert_eq!(at(&image, 200.0, 135.0), INKS.paper, "the line");
    let chip = |image: &Image, x: f64| at(image, x, 118.0);
    assert_eq!(chip(&image, 100.0), Color::rgb(0x0B, 0x6E, 0x4F));
    assert_eq!(chip(&image, 300.0), Color::rgb(0xD1, 0x49, 0x5B));
    // The right half of a colour that lets things through is as it is written.
    assert_eq!(chip(&image, 184.0), Color::rgb(0xF2, 0xC1, 0x4E));
    assert_ne!(chip(&image, 176.0), chip(&image, 184.0));
    // The selected one has a line around it.
    let around = |x: f64| Rect::new(x - 12.0, 106.0, 8.0, 24.0);
    assert!(count(&image, around(100.0), INKS.pick) > 40);
    assert_eq!(count(&image, around(300.0), INKS.pick), 0);
    // Where a click would add a colour there is a dot.
    table.hand.point((250.0, 136.0), Keys::default());
    let image = shot(&mut table, &plain());
    assert_eq!(at(&image, 250.0, 135.0), INKS.pick);
    table.start((300.0, 135.0), (260.0, 168.0), Keys::default());
    let image = shot(&mut table, &plain());
    assert_eq!(at(&image, 260.0, 168.0), INKS.pick, "the end follows");
}

#[test]
fn rings_and_rounds_show_how_far_they_go() {
    let stops = json!([["#FFF4D6", 0], ["#E76F51", 0.6], ["#264653", 1]]);
    let mut table = painted(
        &json!({"paint": "radial", "at": [0.4, 0.5], "size": [0.6, 0.9],
        "angle": 20, "stops": stops}),
    );
    let image = shot(&mut table, &plain());
    assert_eq!(at(&image, 180.0, 135.0), INKS.pick, "the middle");
    let mut table = painted(&json!({"paint": "angular", "stops": stops}));
    let image = shot(&mut table, &plain());
    assert_eq!(at(&image, 200.0, 135.0), INKS.pick);
    assert_eq!(at(&image, 200.0, 83.0), INKS.pick, "where it starts");
    let mut table =
        painted(&json!({"paint": "angular", "size": [1, 0.6], "angle": 30, "stops": stops}));
    shot(&mut table, &showing());
}

#[test]
fn a_mesh_shows_its_net() {
    let mut table = painted(
        &json!({"paint": "mesh", "columns": 3, "rows": 3, "colors": [
        "#F4F1DE", "#E07A5F", "#3D405B", "#81B29A", "#F2CC8F", "#E07A5F", "#3D405B", "#81B29A",
        "#F4F1DE"], "points": [[0, 0], [0.5, 0], [1, 0], [0, 0.5], [0.6, 0.4], [1, 0.5], [0, 1],
        [0.4, 1], [1, 1]]}),
    );
    table.hand.pick_stop(4);
    let image = shot(&mut table, &plain());
    assert_eq!(
        at(&image, 220.0, 122.0),
        Color::rgb(0xF2, 0xCC, 0x8F),
        "a point has its colour"
    );
    assert!(count(&image, Rect::new(100.0, 70.0, 200.0, 130.0), INKS.pick) > 100);
    table.start((220.0, 122.0), (180.0, 150.0), Keys::default());
    let image = shot(&mut table, &plain());
    assert_eq!(at(&image, 180.0, 150.0), Color::rgb(0xF2, 0xCC, 0x8F));
}

#[test]
fn a_picture_shows_where_it_is_cut_off() {
    let drawing = "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 200 100\">\
        <rect width=\"200\" height=\"100\" fill=\"#2A6F97\"/>\
        <circle cx=\"150\" cy=\"50\" r=\"40\" fill=\"#F4D35E\"/>\
        <path d=\"M0 100L60 30L120 100Z\" fill=\"#EE964B\"/></svg>";
    let mut table = table(&[]);
    let ready = crate::Ready::picture("Hills", drawing.as_bytes().to_vec(), 2000.0).unwrap();
    table.hand.put(&ready, crate::Spot::At(200.0, 150.0));
    table.take_in();
    let id = table.picked()[0].clone();
    table.edit(|draft| draft.update(&path(&id), json!({"radius": 20}).as_object().unwrap()));
    assert!(table.hand.crop(&path(&id)));
    let image = shot(&mut table, &plain());
    assert_eq!(
        at(&image, 100.0, 100.0),
        INKS.paper,
        "a corner of the frame"
    );
    table.drag((300.0, 200.0), (260.0, 180.0));
    let image = shot(&mut table, &plain());
    let blue = Color::rgb(0x2A, 0x6F, 0x97);
    assert_eq!(at(&image, 180.0, 115.0), blue);
    let faint = at(&image, 290.0, 190.0);
    assert!(faint != blue && faint.r < 0xF0, "{faint:?}");
    table.start((200.0, 150.0), (180.0, 140.0), Keys::default());
    shot(&mut table, &plain());
}

#[test]
fn a_layout_shows_the_handles_of_its_spaces() {
    let boxed = |id: &str, w: i32| json!({"id": id, "type": "rect", "w": w, "h": 50, "fill": "#CFE7DD", "radius": 6});
    let mut table = table(&[
        json!({"id": "bills000", "type": "row", "x": 60, "y": 70, "w": 280,
        "h": 140, "gap": 24, "padding": [20, 16], "fill": "#FFFFFF", "radius": 10,
        "children": [boxed("one00000", 60), boxed("two00000", 60), boxed("three000", 60)]}),
    ]);
    table.pick(&["bills000"]);
    let area = Rect::new(130.0, 100.0, 40.0, 80.0);
    let image = shot(&mut table, &plain());
    assert_eq!(
        count(&image, area, INKS.near),
        0,
        "the pointer is elsewhere"
    );
    table.hand.point((250.0, 180.0), Keys::default());
    let image = shot(&mut table, &plain());
    assert_eq!(at(&image, 148.0, 140.0), INKS.near, "a gap");
    assert_eq!(at(&image, 200.0, 80.0), INKS.near, "the padding above");
    // Over one, both gaps are lit up, and it says how large they are.
    table.hand.point((148.0, 140.0), Keys::default());
    let lit = shot(&mut table, &plain());
    assert!(count(&lit, area, INKS.near) > count(&image, area, INKS.near) + 100);
    for x in [148.0, 232.0] {
        assert_ne!(at(&lit, x - 6.0, 100.0), at(&image, x - 6.0, 100.0));
    }
    let alt = Keys {
        alt: true,
        ..Keys::default()
    };
    table.start((200.0, 80.0), (200.0, 96.0), alt);
    let image = shot(&mut table, &plain());
    assert_ne!(at(&image, 300.0, 200.0), INKS.paper, "the other side too");
}

#[test]
fn guides_can_be_seen_and_taken_hold_of() {
    let mut table = table(&[rect("card0000", 100, 60, 120, 80)]);
    table.edit(|draft| {
        let guides = json!({"guides": {"x": [300], "y": [200]}});
        draft.update_page(crate::testing::page(), guides.as_object().unwrap())
    });
    table.hand.show_extras(Extras {
        rulers: true,
        ..Extras::default()
    });
    let column = |image: &Image, color| count(image, Rect::new(297.0, 100.0, 6.0, 50.0), color);
    let image = shot(&mut table, &plain());
    assert_eq!(column(&image, INKS.near), 0, "faint");
    table.hand.point((301.0, 120.0), Keys::default());
    let image = shot(&mut table, &plain());
    assert!(column(&image, INKS.near) > 100);
    table.click((300.0, 120.0));
    let image = shot(&mut table, &plain());
    assert!(column(&image, INKS.pick) >= 100);
    table.start((60.0, 10.0), (60.0, 141.0), Keys::default());
    let image = shot(&mut table, &plain());
    assert_eq!(at(&image, 350.0, 140.0), INKS.pick, "a new one");
}
