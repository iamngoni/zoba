//
//  Zoba
//  swatch_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use serde_json::json;

use crate::{look::Wanted, shots::Shot, testing::rect};

#[test]
fn every_kind_of_paint_has_a_square() {
    let mut shot = Shot::new(Wanted::Light, (1280.0, 900.0));
    let mut own = rect("one00000", 0.0, 0.0, 50.0, 50.0);
    let stops = json!([["#FF0000", 0], ["#0000FF", 1]]);
    own["fill"] = json!([
        "#2F9E80",
        "#2F9E8040",
        {"paint": "linear", "from": [0, 0], "to": [1, 0], "stops": stops},
        {"paint": "mesh", "columns": 2, "rows": 2,
            "colors": ["#FF0000", "#00FF00", "#0000FF", "#FFFF00"]},
    ]);
    shot.open("home.zob", &[own]);
    shot.pick(&["one00000"]);
    let image = shot.take("swatches");
    let color = |shot: &mut Shot, id: &'static str, part: f32| {
        let own = shot.place(id);
        let x = (f32::from(own.left()) + f32::from(own.size.width) * part) * 2.0;
        let y = f32::from(own.center().y) * 2.0;
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "it is in the picture"
        )]
        let [r, g, b, _] = image.get_pixel(x as u32, y as u32).0;
        [r, g, b]
    };
    assert_eq!(color(&mut shot, "fill.0/paint", 0.5), [0x2F, 0x9E, 0x80]);
    // What can be seen through is paler.
    assert_ne!(color(&mut shot, "fill.1/paint", 0.5), [0x2F, 0x9E, 0x80]);
    let [left, right] = [0.2, 0.8].map(|at| color(&mut shot, "fill.2/paint", at));
    assert!(
        left[0] > right[0] && left[2] < right[2],
        "{left:?} {right:?}"
    );
    let [left, right] = [0.2, 0.8].map(|at| color(&mut shot, "fill.3/paint", at));
    assert_ne!(left, right);
}
