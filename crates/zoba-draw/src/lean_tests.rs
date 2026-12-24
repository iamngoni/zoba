//
//  Zoba
//  lean_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use proptest::{prelude::*, test_runner::RngSeed};
use serde_json::{Value as Json, json};
use skia_safe::Image;
use zoba_doc::Rect;
use zoba_file::Color;

use crate::{Artist, Lean, Look, Shot, Stock, testing::stage};

fn lean(layer: Json) -> Lean {
    let nodes = stage(&[layer]);
    Artist::new(&Stock::default()).leans(&nodes[0])
}

fn leans(layer: Json) -> bool {
    lean(layer) == Lean::Yes
}

fn screen(fill: &str, clip: bool, child: Json) -> Json {
    json!({"type": "frame", "w": 80, "h": 80, "fill": fill, "clip": clip, "children": [child]})
}

fn pane(extra: Json) -> Json {
    let mut pane = json!({"type": "rect", "x": 10, "y": 10, "w": 40, "h": 40, "fill": "#0F8F5F"});
    let extra = extra.as_object().unwrap().clone();
    pane.as_object_mut().unwrap().extend(extra);
    pane
}

#[test]
fn ordinary_layers_stand_by_themselves() {
    assert!(!leans(pane(json!({}))));
    assert!(!leans(pane(json!({"opacity": 0.4, "effects": [
        {"effect": "shadow", "x": 0, "y": 4, "blur": 8, "color": "#00000044"},
        {"effect": "blur", "radius": 3},
    ]}))));
    assert!(!leans(json!({"type": "text", "text": "Bills"})));
    assert_eq!(lean(pane(json!({}))), Lean::No);
    // What can't be seen needs nothing.
    assert!(!leans(pane(json!({"opacity": 0, "blend": "multiply"}))));
}

#[test]
fn layers_that_change_what_is_behind_them_lean() {
    let glass = json!([{"effect": "glass", "refraction": 20, "depth": 8, "blur": 2,
        "tint": "#FFFFFF22"}]);
    for extra in [
        json!({"blend": "multiply"}),
        json!({"effects": [{"effect": "backdrop-blur", "radius": 6}]}),
        json!({"effects": glass}),
        json!({"fill": [{"paint": "solid", "color": "#0F8F5F", "blend": "screen"}]}),
        json!({"stroke": {"paint": {"paint": "solid", "color": "#0F8F5F", "blend": "screen"},
            "width": 2}}),
        json!({"effects": [{"effect": "shadow", "x": 0, "y": 4, "blur": 8, "color": "#000000",
            "blend": "multiply"}]}),
    ] {
        assert!(leans(pane(extra.clone())), "{extra}");
    }
    let mixed = json!({"type": "text", "text": "Bills",
        "fill": [{"paint": "solid", "color": "#0F8F5F", "blend": "screen"}]});
    assert!(leans(mixed));
}

#[test]
fn a_solid_screen_is_ground_enough_for_what_is_on_it() {
    let glassy = || pane(json!({"effects": [{"effect": "backdrop-blur", "radius": 6}]}));
    // It still looks around itself, as far as its blur reaches.
    assert_eq!(lean(screen("#FFFFFF", true, glassy())), Lean::Within(18.0));
    assert_eq!(lean(screen("#FFFFFF", false, glassy())), Lean::Within(18.0));
    assert!(leans(screen("#FFFFFF80", true, glassy())));
    // Half of it hangs over the edge.
    let mut over = glassy();
    over["x"] = json!(60);
    assert!(leans(screen("#FFFFFF", false, over.clone())));
    assert!(!leans(screen("#FFFFFF", true, over)));
    // A fill over a solid one mixes with that one only.
    let mut mixed = screen("#FFFFFF", true, glassy());
    mixed["fill"] = json!(["#FFFFFF", {"paint": "solid", "color": "#0F8F5F", "blend": "multiply"}]);
    assert!(!leans(mixed.clone()));
    mixed["fill"].as_array_mut().unwrap().reverse();
    assert!(leans(mixed));
}

fn any_layer() -> impl Strategy<Value = Json> {
    let color = prop::sample::select(vec!["#E4572E", "#17BEBBAA", "#FFC914", "#2E282A66"]);
    let blend = prop::sample::select(vec!["normal", "normal", "normal", "multiply", "screen"]);
    let effect = prop::sample::select(vec![
        json!([]),
        json!([]),
        json!([{"effect": "shadow", "x": 2, "y": 3, "blur": 6, "color": "#00000088"}]),
        json!([{"effect": "blur", "radius": 2}]),
        json!([{"effect": "backdrop-blur", "radius": 4}]),
    ]);
    let place = (0..60_i32, 0..60_i32, 10..60_i32, 10..60_i32);
    let look = (
        color,
        blend,
        effect,
        prop::sample::select(vec![1.0, 1.0, 0.5]),
    );
    let leaf =
        (place, look.clone()).prop_map(|((x, y, w, h), (color, blend, effects, opacity))| {
            json!({"type": "rect", "x": x, "y": y, "w": w, "h": h, "fill": color, "blend": blend,
            "effects": effects, "opacity": opacity})
        });
    leaf.prop_recursive(3, 8, 3, move |inner| {
        let frame = ((0..40_i32, 0..40_i32, 20..80_i32, 20..80_i32), look.clone());
        (frame, any::<bool>(), prop::collection::vec(inner, 1..3)).prop_map(
            |(((x, y, w, h), (color, blend, effects, opacity)), clip, children)| {
                json!({"type": "frame", "x": x, "y": y, "w": w, "h": h, "fill": color,
                    "blend": blend, "effects": effects, "opacity": opacity, "clip": clip,
                    "children": children})
            },
        )
    })
}

fn pixels(image: &Image) -> Vec<u8> {
    let info = image.image_info().with_dimensions(image.dimensions());
    let row = info.min_row_bytes();
    let mut pixels = vec![0; info.compute_byte_size(row)];
    let hint = skia_safe::image::CachingHint::Disallow;
    assert!(image.read_pixels(&info, &mut pixels, row, (0, 0), hint));
    pixels
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 300,
        rng_seed: RngSeed::Fixed(24),
        ..ProptestConfig::default()
    })]

    /// What doesn't lean looks the same whether it is drawn over the rest or
    /// drawn by itself and laid over the rest.
    #[test]
    fn what_stands_by_itself_can_be_laid_over_the_rest(layer in any_layer()) {
        let behind = json!({"type": "ellipse", "x": 5, "y": 5, "w": 70, "h": 80, "fill": "#7A5CFF"});
        let nodes = stage(&[behind, layer]);
        let mut artist = Artist::new(&Stock::default());
        if artist.leans(&nodes[1]) == Lean::Yes {
            return Ok(());
        }
        let look = Look::default();
        let area = Rect::new(-20.0, -20.0, 160.0, 160.0);
        let shot = Shot { area, scale: 1.0, background: Some(Color::rgb(240, 240, 240)) };
        let direct = artist.picture(&[&nodes[0], &nodes[1]], &shot, &look).unwrap();
        let alone = Shot { background: None, ..shot };
        let alone = artist.picture(&[&nodes[1]], &alone, &look).unwrap();
        let laid = artist.image(&shot, &mut |artist, canvas| {
            artist.draw(canvas, &nodes[0], &look);
            canvas.draw_image(&alone, (-20.0, -20.0), None);
        }).unwrap();
        let off = pixels(&direct).into_iter().zip(pixels(&laid)).map(|(a, b)| a.abs_diff(b));
        prop_assert!(off.max().unwrap() <= 4);
    }
}
