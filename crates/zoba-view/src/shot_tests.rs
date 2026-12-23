//
//  Zoba
//  shot_tests.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for pictures of what is in a design.

use serde_json::{Value as Json, json};
use zoba_doc::testing::{map, path};

use super::*;
use crate::testing::{changed, page, screen, view};

/// A colour in a picture, by where it is on the page.
fn at(taken: &Taken, x: f64, y: f64) -> String {
    let pixels = taken.image.peek_pixels().unwrap();
    #[expect(clippy::cast_possible_truncation, reason = "inside a small picture")]
    let place = |at: f64, start: f64| ((at - start) * f64::from(taken.scale)) as i32;
    let color = pixels.get_color((place(x, taken.area.x), place(y, taken.area.y)));
    if color.a() == 0 {
        return "clear".to_owned();
    }
    format!("#{:02X}{:02X}{:02X}", color.r(), color.g(), color.b())
}

fn take(view: &View, subject: &Subject, wish: &Wish) -> Taken {
    view.picture(subject, wish, &Look::default()).unwrap()
}

fn paths(all: &[&str]) -> Vec<Path> {
    all.iter().map(|text| path(text)).collect()
}

/// A dark card with a light square in it, in a turned frame.
fn turned() -> Json {
    json!({"id": "turn0001", "type": "frame", "w": 100, "h": 100, "rotate": 90,
           "fill": "#17231F", "children": [
        {"id": "l1ght001", "type": "rect", "x": 10, "y": 60, "w": 20, "h": 20, "fill": "#E6EDEA"},
        {"id": "0ver0001", "type": "rect", "x": 20, "y": 70, "w": 20, "h": 20, "fill": "#FF0000"},
    ]})
}

#[test]
fn a_page_is_shown_with_what_is_behind_it() {
    let one = view(&[screen("screen01", 0.0), screen("screen02", 300.0)]);
    let taken = take(&one, &Subject::Page(page()), &Wish::default());
    assert_eq!(taken.area, Rect::new(0.0, 0.0, 500.0, 300.0));
    assert_eq!((taken.image.width(), taken.image.height()), (1_000, 600));
    assert_eq!(at(&taken, 100.0, 100.0), "#17231F");
    assert_eq!(at(&taken, 250.0, 100.0), "#F2F2F0");
    let dark = changed(one.doc(), |draft| {
        draft.update(&path("page0001"), &map(&json!({"background": "#101010"})))
    });
    let dark = crate::Views::new(one.studio()).of(&dark);
    let area = Subject::Area(page(), Rect::new(190.0, 0.0, 20.0, 20.0));
    let taken = take(&dark, &area, &Wish::default());
    assert_eq!(
        (at(&taken, 195.0, 5.0), at(&taken, 205.0, 5.0)),
        ("#FFFFFF".into(), "#101010".into())
    );
    let blank = view(&[]).picture(&Subject::Page(page()), &Wish::default(), &Look::default());
    assert_eq!(blank.unwrap_err(), NoPicture::Blank);
}

#[test]
fn a_layer_is_shown_as_it_is_or_by_itself() {
    let view = view(&[turned()]);
    let light = paths(&["l1ght001"]);
    let taken = take(&view, &Subject::InPlace(light.clone()), &Wish::default());
    // The frame is turned, so 10, 60 in it is 40, 10 from its top right.
    let area = taken.area;
    let round = |at: f64| (at * 100.0).round() / 100.0;
    assert_eq!(
        [area.x, area.y, area.w, area.h].map(round),
        [20.0, 10.0, 20.0, 20.0]
    );
    assert_eq!(at(&taken, 35.0, 15.0), "#E6EDEA");
    assert_eq!(
        at(&taken, 25.0, 25.0),
        "#FF0000",
        "what is on it is there too"
    );
    let taken = take(&view, &Subject::Alone(light), &Wish::default());
    assert_eq!(at(&taken, 25.0, 25.0), "#E6EDEA");
    let both = Subject::Alone(paths(&["l1ght001", "0ver0001"]));
    let clear = Wish {
        behind: Behind::Nothing,
        margin: 2.0,
        ..Wish::default()
    };
    let taken = take(&view, &both, &clear);
    assert_eq!(at(&taken, 39.0, 39.0), "clear");
    assert_eq!(at(&taken, 25.0, 25.0), "#FF0000");
    assert_eq!(at(&taken, 9.0, 21.0), "clear");
    let red = Wish {
        behind: Behind::Color(Color::rgb(0, 0, 255)),
        ..clear
    };
    assert_eq!(at(&take(&view, &both, &red), 9.0, 21.0), "#0000FF");
}

#[test]
fn a_picture_is_no_bigger_than_it_may_be() {
    let view = view(&[screen("screen01", 0.0)]);
    let subject = Subject::InPlace(paths(&["screen01"]));
    let scale = |scale: Option<f32>, most: u32| {
        let taken = take(
            &view,
            &subject,
            &Wish {
                scale,
                most,
                ..Wish::default()
            },
        );
        (taken.scale, taken.image.height())
    };
    assert_eq!(scale(None, 2_000), (2.0, 600));
    assert_eq!(scale(None, 150), (0.5, 150));
    assert_eq!(scale(Some(3.0), 2_000), (3.0, 900));
    assert_eq!(scale(Some(30.0), 1_200), (4.0, 1_200));
}

#[test]
fn shadows_can_be_part_of_it() {
    let view = view(&[json!({
        "id": "home0001", "type": "frame", "w": 200, "h": 200, "children": [
            {"id": "card0001", "type": "rect", "x": 50, "y": 50, "w": 20, "h": 20, "fill": "#FFFFFF",
             "effects": [{"effect": "shadow", "y": 10, "blur": 4, "color": "#000000"}]},
        ],
    })]);
    let wish = Wish {
        with_shadows: true,
        ..Wish::default()
    };
    for subject in [
        Subject::InPlace(paths(&["card0001"])),
        Subject::Alone(paths(&["card0001"])),
    ] {
        assert_eq!(take(&view, &subject, &Wish::default()).area.h, 20.0);
        let taken = take(&view, &subject, &wish);
        assert!(taken.area.bottom() > 82.0, "{:?}", taken.area);
        assert!(at(&taken, 60.0, 75.0).starts_with("#0"), "it is dark there");
    }
    let whole = take(&view, &Subject::Page(page()), &wish);
    assert_eq!(whole.area.w, 200.0);
}

#[test]
fn what_is_not_there_cannot_be_drawn() {
    let view = view(&[
        json!({"id": "hidden01", "type": "rect", "w": 5, "h": 5, "hidden": true}),
        json!({"id": "empty001", "type": "group"}),
        screen("screen01", 0.0),
    ]);
    let picture = |id: &str| {
        let subject = Subject::InPlace(paths(&["screen01", id]));
        view.picture(&subject, &Wish::default(), &Look::default())
            .map(|_| ())
    };
    for id in ["hidden01", "n0ne0001"] {
        let error = picture(id).unwrap_err();
        assert_eq!(
            error.to_string(),
            format!("{id} isn't there to be drawn. It may be hidden")
        );
    }
    let empty = Subject::Alone(paths(&["empty001"]));
    let error = view
        .picture(&empty, &Wish::default(), &Look::default())
        .unwrap_err();
    assert_eq!(error, NoPicture::CantExport(CantExport::Empty));
}

#[test]
fn a_pdf_has_a_page_for_each_layer() {
    let view = view(&[screen("screen01", 0.0), turned()]);
    let layers = paths(&["screen01", "l1ght001"]);
    for behind in [Behind::Page, Behind::Nothing, Behind::Color(Color::WHITE)] {
        let pdf = view
            .pdf("Bills", &layers, behind, &Look::default())
            .unwrap();
        assert!(pdf.starts_with(b"%PDF"));
        let text = String::from_utf8_lossy(&pdf);
        assert!(text.contains("/Count 2"), "two pages");
        assert!(
            text.contains("/MediaBox [0 0 20 20]"),
            "as big as the layer"
        );
    }
    let none = view.pdf("Bills", &[], Behind::Page, &Look::default());
    assert_eq!(none.unwrap_err(), NoPicture::Blank);
}
