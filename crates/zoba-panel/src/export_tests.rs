//
//  Zoba
//  export_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for what somebody exports.

use proptest::prelude::*;
use serde_json::json;
use zoba_file::testing::config;

use super::*;
use crate::testing::Table;

fn table() -> Table {
    let mut table = Table::new(&[
        json!({"id": "home0001", "type": "frame", "name": "Home", "layout": "column", "w": 90,
        "children": [
            {"id": "title001", "type": "text", "text": "Rent"},
            {"id": "line0001", "type": "rect", "w": 40, "h": 1},
        ]}),
        json!({"id": "bills001", "type": "frame", "name": "Bills", "layout": "free", "x": 200, "w": 90, "h": 90}),
    ]);
    table.edit(|draft| draft.set_vars(json!({"ink": "#111111"}).as_object().unwrap()));
    table
}

#[test]
fn what_is_selected_is_exported_or_else_every_screen() {
    let mut table = table();
    let all = Things::of(&table.hand);
    assert_eq!((all.layers.len(), &*all.title), (2, "All 2 screens"));
    assert_eq!(all.said(Of::Variables), "One variable");
    table.pick(&["title001"]);
    let one = Things::of(&table.hand);
    assert_eq!((one.layers.len(), &*one.title), (1, "Rent"));
    assert_eq!(one.said(Of::Layers), "Rent");
    table.pick(&["line0001", "bills001"]);
    assert_eq!(Things::of(&table.hand).title, "2 layers");
    table.edit(|draft| {
        draft.set_vars(json!({"paper": "#FFFFFF"}).as_object().unwrap())?;
        let own = json!({"type": "rect", "w": 5, "h": 5});
        draft.insert_json(
            &zoba_doc::testing::path(zoba_doc::testing::PAGE),
            zoba_doc::At::End,
            &own,
        )?;
        Ok(())
    });
    table.pick(&[]);
    let mixed = Things::of(&table.hand);
    assert_eq!(mixed.title, "All 3 layers");
    assert_eq!(mixed.said(Of::Variables), "2 variables");
    assert!(mixed.has(Of::Layers) && mixed.has(Of::Variables));
    let nothing = Things::of(&Table::new(&[]).hand);
    assert_eq!(nothing.title, "Nothing is on this page");
    assert!(!nothing.has(Of::Layers) && !nothing.has(Of::Variables));
}

#[test]
fn a_part_of_a_component_goes_by_its_own_name() {
    let mut table = Table::new(&[
        json!({"id": "chip0001", "type": "frame", "component": true, "name": "Chip", "layout": "row",
            "children": [{"id": "label001", "type": "text", "name": "Label", "text": "New"}]}),
        json!({"id": "first001", "type": "use", "of": "chip0001"}),
    ]);
    table.pick(&["first001/label001"]);
    assert_eq!(Things::of(&table.hand).title, "Label");
    table.pick(&["first001"]);
    assert_eq!(Things::of(&table.hand).title, "Chip");
}

#[test]
fn the_kinds_are_on_lines() {
    let all = LINES
        .iter()
        .flat_map(|line| line.kinds.iter().map(|kind| (line.of, *kind)));
    for (of, kind) in all.clone() {
        match of {
            Of::Layers => assert!(kind.is_for_layers()),
            Of::Variables => assert!(kind.is_for_variables()),
        }
    }
    // None is forgotten.
    let count = |of: Of| all.clone().filter(|(own, _)| *own == of).count();
    let there = |is_it: fn(Kind) -> bool| Kind::ALL.into_iter().filter(|kind| is_it(*kind)).count();
    assert_eq!(count(Of::Layers), there(Kind::is_for_layers));
    assert_eq!(count(Of::Variables), there(Kind::is_for_variables));
}

#[test]
fn keys_go_from_kind_to_kind() {
    let things = Things::of(&table().hand);
    let mut own = Choice::default();
    let mut go = |across: isize, down: isize| {
        own.step(across, down, &things);
        (own.of, own.kind())
    };
    assert_eq!(go(-1, 0), (Of::Layers, Kind::Png));
    assert_eq!(go(4, 0), (Of::Layers, Kind::Pdf));
    assert_eq!(go(1, 0), (Of::Layers, Kind::Pdf));
    // The line below is shorter.
    assert_eq!(go(0, 1), (Of::Layers, Kind::Prototype));
    assert_eq!(go(-1, 0), (Of::Layers, Kind::Css));
    assert_eq!(go(0, 1), (Of::Variables, Kind::Dart));
    assert_eq!(go(0, 1), (Of::Variables, Kind::Dart));
    assert_eq!(go(0, -9), (Of::Layers, Kind::Webp));
    // Without variables, there is nothing to go to there.
    let bare = Things {
        variables: 0,
        ..things.clone()
    };
    own.step(0, 9, &bare);
    assert_eq!((own.of, own.kind()), (Of::Layers, Kind::Css));
    own.take(Of::Variables, Kind::Rust);
    own.step(1, 0, &bare);
    assert_eq!((own.of, own.kind()), (Of::Layers, Kind::Png));
    let before = own.clone();
    own.step(1, 0, &Things::default());
    assert_eq!(own, Choice { ..before });
}

#[test]
fn there_is_always_a_size() {
    let mut own = Choice::default();
    assert_eq!(own.of_layers(), "PNG, 2x");
    own.take_scale(3, true);
    own.take_scale(1, true);
    assert_eq!(own.of_layers(), "PNG, 1x 2x 3x");
    own.take_scale(2, true);
    assert_eq!(own.of_layers(), "PNG, 1x 3x");
    own.take_scale(4, false);
    assert_eq!(own.of_layers(), "PNG, 4x");
    own.take_scale(4, true);
    assert!(own.has_scale(4) && !own.has_scale(1));
    own.take(Of::Variables, Kind::Dart);
    // The kind for layers is remembered beside it.
    assert_eq!((own.kind(), &*own.of_layers()), (Kind::Dart, "PNG, 4x"));
    own.take(Of::Layers, Kind::Svg);
    assert_eq!(own.of_layers(), "SVG");
}

#[test]
fn an_order_has_what_was_chosen_and_what_the_kind_can_have() {
    let page = Some(Color::WHITE);
    let to = || To::Folder("out".into());
    let mut own = Choice::default();
    assert_eq!(own.order(to(), page), Order::new(Kind::Png, to()));
    for extra in [Extra::Words, Extra::Shadows, Extra::Page] {
        own.turn(extra);
        assert!(!extra.title().is_empty() && !extra.about().is_empty());
    }
    own.take_scale(3, true);
    let png = own.order(to(), page);
    assert_eq!(png.scales, [2.0, 3.0]);
    assert_eq!((png.background, png.with_shadows), (page, true));
    // Pixels have no words in them.
    assert_eq!(png.letters, Letters::Outlines);
    own.take(Of::Layers, Kind::Svg);
    assert_eq!(own.order(to(), page).letters, Letters::Words);
    own.take(Of::Layers, Kind::Html);
    let html = own.order(to(), page);
    assert_eq!((html.background, html.with_shadows), (None, false));
    own.take(Of::Layers, Kind::Pdf);
    assert_eq!(own.order(to(), None).background, None);
    own.turn(Extra::Page);
    assert!(!own.has(Extra::Page));
    own.take(Of::Variables, Kind::Swift);
    assert!(own.extras().is_empty() && own.order(to(), page).kind == Kind::Swift);
}

#[test]
fn what_was_chosen_is_kept() {
    let mut own = Choice::default();
    own.take(Of::Variables, Kind::Dart);
    own.take_scale(3, true);
    own.turn(Extra::Shadows);
    let kept = serde_json::to_value(&own).unwrap();
    assert_eq!(
        kept,
        json!({"of": "variables", "layers": "png", "variables": "dart", "scales": [2, 3], "extras": ["shadows"]})
    );
    assert_eq!(serde_json::from_value::<Choice>(kept).unwrap(), own);
    let bare: Choice = serde_json::from_value(json!({"layers": "svg"})).unwrap();
    assert_eq!((bare.of_layers(), bare.of), ("SVG".to_owned(), Of::Layers));
    // What makes no sense is as if it weren't there.
    let odd = json!({"layers": "dart", "variables": "png", "scales": [0, 200]});
    let odd: Choice = serde_json::from_value(odd).unwrap();
    assert_eq!(odd, Choice::default());
}

#[test]
fn one_file_can_be_copied() {
    let one = Things {
        layers: vec![zoba_doc::testing::path("home0001")],
        ..Things::default()
    };
    let two = Things {
        layers: vec![one.layers[0].clone(); 2],
        variables: 3,
        ..Things::default()
    };
    let mut own = Choice::default();
    assert!(own.can_be_copied(&one) && !own.can_be_copied(&two));
    own.take(Of::Layers, Kind::Pdf);
    assert!(!own.can_be_copied(&one));
    own.take(Of::Variables, Kind::Dart);
    assert!(own.can_be_copied(&two) && !own.can_be_copied(&one));
}

#[test]
fn code_has_tones() {
    let seen = |line: &str, kind: Kind| -> Vec<(String, Tone)> {
        let all = tones(line, kind).into_iter();
        all.map(|(own, tone)| (line[own].to_owned(), tone))
            .collect()
    };
    let own = |words: &str, tone: Tone| (words.to_owned(), tone);
    assert_eq!(
        seen("  color: #F5F5F7; /* ink, \"dark\" */ x", Kind::Css),
        [
            own("#F5F5F7", Tone::Color),
            own("/* ink, \"dark\" */", Tone::Remark)
        ]
    );
    assert_eq!(
        seen("  final Color ink = Color(0xFF112233); // é", Kind::Dart),
        [own("0xFF112233", Tone::Color), own("// é", Tone::Remark)]
    );
    assert_eq!(
        seen(
            "<a href=\"https://zoba.app/#top\">#add</a><!-- on",
            Kind::Html
        ),
        [
            own("\"https://zoba.app/#top\"", Tone::Quote),
            own("#add", Tone::Color),
            own("<!-- on", Tone::Remark)
        ]
    );
    assert_eq!(
        seen("import 'dart:ui'; // a's", Kind::Dart),
        [own("'dart:ui'", Tone::Quote), own("// a's", Tone::Remark)]
    );
    // An address isn't a remark, and a name isn't a colour.
    assert_eq!(
        seen("url(//a.b) #header .é \"open", Kind::Css),
        [own("\"open", Tone::Quote)]
    );
}

proptest! {
    #![proptest_config(config(256))]

    /// They follow each other, and are all of whole letters.
    #[test]
    fn tones_never_overlap(line in "[ -~éß→]{0,60}", at in 0..Kind::ALL.len()) {
        let mut before = 0;
        for (own, _) in tones(&line, Kind::ALL[at]) {
            prop_assert!(own.start >= before && own.end > own.start);
            prop_assert!(line.get(own.clone()).is_some());
            before = own.end;
        }
        prop_assert!(before <= line.len());
    }

    /// Whatever one presses, something can be made of it.
    #[test]
    fn a_choice_is_always_whole(presses in proptest::collection::vec((0..4u8, -2..3isize, -2..3isize), 0..20)) {
        let things = Things { layers: vec![zoba_doc::testing::path("home0001")], title: String::new(), variables: 1 };
        let mut own = Choice::default();
        for (what, across, down) in presses {
            match what {
                0 => own.step(across, down, &things),
                1 => own.take_scale(SCALES[across.unsigned_abs()], down > 0),
                2 => own.turn([Extra::Words, Extra::Shadows, Extra::Page][across.unsigned_abs()]),
                _ => own.take_scale(SCALES[down.unsigned_abs()], true),
            }
            let order = own.order(To::Folder("a".into()), None);
            prop_assert!(!order.scales.is_empty());
            let fits = match own.of { Of::Layers => own.kind().is_for_layers(), Of::Variables => own.kind().is_for_variables() };
            prop_assert!(fits);
        }
    }
}
