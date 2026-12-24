//
//  Zoba
//  exporter_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for the box under "Export".

use serde_json::json;

use crate::{
    look::Wanted,
    shots::{Shot, dueo},
};

fn vars(shot: &mut Shot) {
    shot.hand(|hand| {
        hand.edit("Made variables", |draft| {
            draft.set_axes(json!({"mode": ["light", "dark"]}).as_object().unwrap())?;
            draft.set_vars(
                json!({
                    "ink": {"light": "#17231F", "dark": "#F3F8F5", "about": "Text"},
                    "paper": {"light": "#FFFFFF", "dark": "#17231F"},
                    "mint": "#2F9E80",
                    "gap/card": 12,
                    "radius/card": 18,
                    "body": "Inter",
                })
                .as_object()
                .unwrap(),
            )
        })
    });
}

#[test]
fn it_looks_the_way_it_should() {
    for (wanted, name) in [(Wanted::Dark, "dark"), (Wanted::Light, "light")] {
        let mut shot = Shot::new(wanted, (1440.0, 900.0));
        shot.open("dueo.zob", &dueo());
        vars(&mut shot);
        shot.hand(|hand| {
            let page = hand.page();
            let paper = json!({"background": "#E9DFC9"});
            hand.edit("Coloured the page", |draft| {
                draft.update_page(page, paper.as_object().unwrap())
            })
        });
        shot.pick(&["home1234"]);
        shot.click("export");
        shot.take(&format!("export-png-{name}"));
        shot.click("export/Pictures/SVG");
        shot.click("export/Page behind it");
        shot.click("export/Shadows");
        shot.take(&format!("export-svg-{name}"));
        shot.click("export/Code/HTML");
        shot.take(&format!("export-html-{name}"));
        shot.click("export/Variables/Dart");
        shot.take(&format!("export-dart-{name}"));
    }
}
