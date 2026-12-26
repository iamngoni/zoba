//
//  Zoba
//  land_tests.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use proptest::prelude::*;
use serde_json::json;
use zoba_file::testing::config;
use zoba_image::{Care, Pixels, trace};

use super::*;
use crate::{
    Tint,
    easel::Kind,
    testing::{Asks as _, HOME, drawn, office, screen},
};

fn wish(colors: &[(&str, &str)]) -> Wish {
    let tints = colors.iter().map(|(name, color)| Tint {
        color: color.parse().unwrap(),
        name: (!name.is_empty()).then(|| (*name).into()),
    });
    Wish {
        kind: Kind::Drawing("a loaf".to_owned()),
        is_cut: false,
        holes: None,
        pick: None,
        painter: None,
        colors: tints.collect(),
    }
}

#[test]
fn shapes_follow_the_colours_they_were_drawn_with() {
    let wish = wish(&[("ink", "#17231F"), ("", "#FFFFFF"), ("accent", "#C8562F80")]);
    let mut layers = json!([
        {"type": "path", "fill": "#17231F", "stroke": {"paint": "#C8562F80", "width": 2}},
        {"type": "group", "children": [
            {"type": "path", "fill": ["#FFFFFF", {"paint": "solid", "color": "#17231F"}]},
            {"type": "rect", "fill": {"paint": "image", "asset": "a-1", "color": "#17231F"}},
        ]},
        {"type": "text", "text": "#17231F", "fill": "#17231E"},
    ]);
    follow(&mut layers, &wish);
    assert_eq!(
        layers,
        json!([
            {"type": "path", "fill": "$ink", "stroke": {"paint": "$accent", "width": 2}},
            {"type": "group", "children": [
                {"type": "path", "fill": ["#FFFFFF", {"paint": "solid", "color": "$ink"}]},
                {"type": "rect", "fill": {"paint": "image", "asset": "a-1", "color": "#17231F"}},
            ]},
            {"type": "text", "text": "#17231F", "fill": "#17231E"},
        ])
    );
}

#[test]
fn places_are_told_in_a_few_words() {
    let (_office, design, _) = office(&[screen()]);
    let doc = design.now().doc;
    let paths = ["rent0001", "fibre001", "card0001"].map(|id| id.parse::<Path>().unwrap());
    assert_eq!(within(&doc, &[]), "");
    assert_eq!(within(&doc, &paths[..1]), ", in text \"Rent\" (rent0001)");
    assert_eq!(
        within(&doc, &paths),
        ", in text \"Rent\" (rent0001) and 2 more"
    );
    assert_eq!(capital("éclair"), "Éclair");
    assert_eq!(capital(""), "");
}

#[test]
fn a_picture_that_a_layer_got_by_a_text_is_an_svg_there() {
    // Values of a component's properties aren't layers, so shapes can only
    // come there as a picture.
    let (office, design, agent) = {
        let dot = drawn((300, 200), "#0000", &[(150.0, 100.0, 60.0, "#17231F")]);
        crate::testing::workshop(
            &[screen()],
            zoba_image::Shelf::default(),
            &[(zoba_image::Painter::Codex, dot)],
        )
    };
    let mut said = agent.run(
        "const card = insert({type: 'frame', name: 'Tile', component: true, w: 100, h: 100,
             props: {picture: {layer: 'Shot', key: 'fill'}}, children: [
                 {type: 'rect', name: 'Shot', w: 100, h: 60, fill: '#EEE'}]});
         insert({type: 'use', name: 'First', of: card, set: {picture: {drawing: 'a loaf'}}});",
    );
    office.land(&design);
    let doc = design.now().doc;
    let assets: Vec<_> = doc.assets().collect();
    let [svg] = &assets[..] else {
        panic!("{assets:?}")
    };
    assert_eq!((&*svg.mime, svg.id.name()), ("image/svg+xml", "a-loaf"));
    assert!(doc.references().assets.contains(&svg.id));
    said += &agent.told("read", json!({"file": HOME}));
    let line = format!("- The drawing of “a loaf” is there as `{}`", svg.id);
    assert!(said.contains(&line), "{said}");
}

#[test]
fn whoever_wrote_over_a_picture_hears_when_that_cant_be_read() {
    let photo = |color: &str| {
        let photo = zoba_image::Photo {
            title: "Bread",
            size: (3_000, 2_000),
            licence: "CC0",
            file: drawn((300, 200), color, &[]),
        };
        let web = zoba_image::Shelf::default().photos(&[photo]);
        let (office, design, agent) = crate::testing::workshop(&[screen()], web, &[]);
        let said = agent.run(
            "insert('Home', {type: 'frame', name: 'Opening', place: 'free', x: 0, y: 300, w: 300,
                 h: 200, fill: {photo: 'bread'}, children: [
                 {type: 'text', name: 'Words', text: 'Fresh every morning', size: 20, fill: '#FFFFFF'}]})",
        );
        // A stand-in is grey, and that says nothing about the picture, which may
        // have come by the end of the answer.
        let before = said.split("What became of pictures").next().unwrap();
        assert!(!before.contains("a contrast of"), "{said}");
        office.land(&design);
        said + &agent.told("read", json!({"file": HOME}))
    };
    let light = photo("#F4E9D8");
    assert!(
        light.contains("- Hard to read now that it is there: \"Words\" (`"),
        "{light}"
    );
    assert!(light.contains("on #F4E9D8, a contrast of 1."), "{light}");
    let dark = photo("#241A12");
    assert!(dark.contains("The photo for “bread” is `"), "{dark}");
    assert!(!dark.contains("Hard to read"), "{dark}");
}

#[test]
fn what_nobody_wants_isnt_put_in() {
    let (_office, design, _) = office(&[screen()]);
    let wish = wish(&[]);
    let id = wish.stand_in(0, None).id;
    let order = Order {
        design: design.clone(),
        by: zoba_engine::Author::User,
        part_of: None,
        wish,
        stand_ins: vec![(id, None)],
        on: Vec::new(),
        is_loose: false,
    };
    assert!(!is_wanted(&order));
    let made = change(&order, |_| panic!("nobody wants it"));
    assert!(matches!(made, Err(Not::Wanted)));
    assert_eq!(design.now().revision, 0);
}

proptest! {
    #![proptest_config(config(60))]

    /// However large the place is, the drawing is all there, in its middle,
    /// and as large as it can be.
    #[test]
    fn a_drawing_fits_its_place(
        size in (10.0..500.0f64, 10.0..500.0f64),
        dot in (20.0..80.0f32, 20.0..80.0f32),
    ) {
        let file = drawn((200, 120), "#0000", &[(100.0, 60.0, dot.0.min(55.0), "#17231F")]);
        let pixels = Pixels::read(&file).unwrap();
        let care = Care { colors: None, without_ground: true };
        let traced = trace(&pixels, care).trimmed().unwrap();
        #[expect(clippy::cast_precision_loss, reason = "a small picture")]
        let own = (traced.width as f64, traced.height as f64);
        let shapes = Shapes::Traced(traced.into(), own);
        let svg = String::from_utf8(svg(&shapes, Some(size))).unwrap();
        let start = svg.split_once("viewBox=\"").unwrap().1;
        let numbers = start.split_once('"').unwrap().0.split(' ');
        let numbers: Vec<f64> = numbers.map(|own| own.parse().unwrap()).collect();
        let [left, top, wide, high] = numbers[..] else { panic!("{svg}") };
        // The view has the shape of the place, and all of the drawing in it.
        prop_assert!((wide / high - size.0 / size.1).abs() < 1e-6 * (wide / high));
        prop_assert!(left <= 1e-9 && top <= 1e-9);
        prop_assert!((left * 2.0 + wide - own.0).abs() < 1e-6);
        prop_assert!((top * 2.0 + high - own.1).abs() < 1e-6);
        prop_assert!((wide - own.0).abs() < 1e-6 || (high - own.1).abs() < 1e-6);
    }
}
