//
//  Zoba
//  covers_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use serde_json::{Value as Json, json};
use zoba_doc::testing::PAGE;
use zoba_view::Views;

use super::*;
use crate::testing::{Room, rect};

fn view(room: &Room, name: &str, layers: &[Json]) -> Arc<View> {
    let design = room.add(name, layers);
    Views::new(room.desk.studio()).of(&design.now().doc)
}

fn page() -> Id {
    PAGE.parse().unwrap()
}

#[test]
fn a_cover_shows_the_first_row() {
    let room = Room::new();
    let screen = |id, x, y| rect(id, x, y, 400.0, 800.0);
    let layers = [
        screen("one00000", 0.0, 0.0),
        screen("two00000", 450.0, 0.0),
        screen("three000", 900.0, 0.0),
        screen("four0000", 1350.0, 0.0),
        screen("five0000", 0.0, 1000.0),
    ];
    let view = view(&room, "home.zob", &layers);
    let own = area(&view, page()).unwrap();
    assert_eq!(own, Rect::new(0.0, 0.0, 1300.0, 800.0));
    // One that is wide enough is all there is to see.
    let wide = self::view(
        &room,
        "wide.zob",
        &[
            rect("one00000", 0.0, 0.0, 1440.0, 900.0),
            rect("two00000", 1500.0, 0.0, 1440.0, 900.0),
        ],
    );
    assert_eq!(
        area(&wide, page()),
        Some(Rect::new(0.0, 0.0, 1440.0, 900.0))
    );
}

#[test]
fn covers_are_kept_and_read() {
    let room = Room::new();
    let folder = folder(room.desk.engine().places());
    let own = view(
        &room,
        "home.zob",
        &[rect("one00000", 0.0, 0.0, 300.0, 200.0)],
    );
    let design = room.folder.join("home.zob");
    let other = room.folder.join("other.zob");
    make(&own, page(), &design, &folder).unwrap();
    let covers = read(&folder, &[design.clone(), other.clone()]);
    assert_eq!(covers.keys().collect::<Vec<_>>(), [&design]);
    let size = covers[&design].size(0);
    // With a little of what is around it.
    assert_eq!((size.width.0, size.height.0), (648, 448));
    // Once everything is gone, so is the picture.
    let empty = view(&room, "empty.zob", &[]);
    make(&empty, page(), &design, &folder).unwrap();
    make(&empty, page(), &other, &folder).unwrap();
    assert!(read(&folder, &[design, other]).is_empty());
}

#[test]
fn a_damaged_cover_is_none() {
    let room = Room::new();
    let folder = folder(room.desk.engine().places());
    let design = room.folder.join("home.zob");
    fs::create_dir_all(&folder).unwrap();
    fs::write(place(&folder, &design), json!({}).to_string()).unwrap();
    assert!(read(&folder, &[design]).is_empty());
}
