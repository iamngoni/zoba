//
//  Zoba
//  coat_tests.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for shaders and glass on layers.

#![allow(
    clippy::unwrap_used,
    clippy::needless_pass_by_value,
    reason = "tests may be blunt"
)]

use serde_json::{Value as Json, json};
use zoba_file::Asset;

use super::Stir;
use crate::{
    Look,
    testing::{Photo, photo, photo_and_stir, photo_of},
};

/// Paints everything one colour.
const FLAT: &str = "uniform vec3 color; // @color @default #FF0000\n\
    void main() { gl_FragColor = vec4(color, 1.0); }";

/// Swaps red and blue in what the layer has drawn.
const SWAP: &str = "/** @object */ uniform sampler2D object; uniform vec2 u_resolution;\n\
    void main() { gl_FragColor = texture2D(object, gl_FragCoord.xy / u_resolution).bgra; }";

/// Swaps red and blue in what is behind the layer.
const SWAP_BEHIND: &str = "/** @backdrop */ uniform sampler2D view; uniform vec2 u_resolution;\n\
    void main() { gl_FragColor = texture2D(view, gl_FragCoord.xy / u_resolution).bgra; }";

/// Green up to ten units from the edge, and nothing further in.
const EDGE: &str = "/** @sdf */ uniform sampler2D field; uniform vec2 u_resolution;\n\
    void main() {\n\
        float near = step(texture2D(field, gl_FragCoord.xy / u_resolution).r, 10.0);\n\
        gl_FragColor = vec4(0.0, near, 0.0, near);\n\
    }";

fn shader(source: &str) -> Asset {
    Asset::text("a.glsl", "x-shader/x-fragment", source)
}

/// Draws layers made from the ID of a shader.
fn shaded(source: &str, layers: impl Fn(&str) -> Vec<Json>) -> Photo {
    let asset = shader(source);
    let layers = layers(asset.id.as_str());
    photo_of(&[asset], &layers)
}

/// A shader as a fill.
fn fill(asset: &str) -> Json {
    json!({"paint": "shader", "asset": asset})
}

/// A shader as an effect.
fn effect(asset: &str) -> Json {
    json!({"effect": "shader", "asset": asset})
}

fn with(mut layer: Json, key: &str, value: Json) -> Json {
    layer[key] = value;
    layer
}

/// Red on the left half of the page.
fn left() -> Json {
    json!({"type": "rect", "w": 50, "h": 100, "fill": "#FF0000"})
}

#[test]
fn a_shader_fills_the_shape_of_its_layer() {
    let photo = shaded(FLAT, |id| {
        vec![json!({"type": "ellipse", "x": 20, "y": 20, "w": 60, "h": 60, "fill": fill(id)})]
    });
    assert!(photo.is((50, 50), "#FF0000") && photo.is((22, 50), "#FF0000"));
    assert!(photo.is((23, 23), "#FFFFFF"), "outside the circle");
}

#[test]
fn a_shader_can_be_given_values() {
    let photo = shaded(FLAT, |id| {
        let fill = with(fill(id), "inputs", json!({"color": "#0000FF"}));
        vec![json!({"type": "rect", "w": 100, "h": 100, "fill": fill})]
    });
    assert!(photo.is((50, 50), "#0000FF"));
}

#[test]
fn a_shader_counts_from_the_corner_of_its_layer() {
    let source = "uniform vec2 u_resolution;\n\
        void main() { gl_FragColor = vec4(gl_FragCoord.xy / u_resolution, 0.0, 1.0); }";
    let photo = shaded(source, |id| {
        vec![json!({"type": "rect", "x": 40, "y": 40, "w": 50, "h": 50, "fill": fill(id)})]
    });
    // The first number goes right and the second goes up, as in GLSL.
    assert!(photo.is((40, 89), "#030300"), "{:?}", photo.at(40, 89));
    assert!(photo.is((89, 40), "#FCFC00"), "{:?}", photo.at(89, 40));
}

#[test]
fn shaders_go_on_words_icons_and_borders() {
    let photo = shaded(FLAT, |id| {
        vec![
            json!({"type": "text", "text": "\u{2588}\u{2588}", "size": 40, "fill": fill(id)}),
            json!({"type": "icon", "icon": "phosphor:square-fill", "x": 60, "w": 40, "h": 40,
                "fill": fill(id)}),
            json!({"type": "rect", "x": 10, "y": 60, "w": 80, "h": 30,
                "stroke": {"width": 6, "fill": fill(id)}}),
        ]
    });
    assert!(photo.is((20, 20), "#FF0000"), "words");
    assert!(photo.is((80, 20), "#FF0000"), "an icon");
    assert!(photo.is((13, 75), "#FF0000"), "a border");
    assert!(photo.is((50, 75), "#FFFFFF"), "inside the border");
}

#[test]
fn a_shader_can_read_the_fills_under_it() {
    let photo = shaded(SWAP, |id| {
        vec![json!({"type": "rect", "x": 10, "y": 10, "w": 80, "h": 80,
            "fill": ["linear-gradient(90deg, #FF0000 50%, #00FF00 50%)", fill(id)]})]
    });
    assert!(photo.is((30, 50), "#0000FF"), "red became blue");
    assert!(photo.is((70, 50), "#00FF00"), "green stays green");
    assert!(photo.is((5, 5), "#FFFFFF"));
}

#[test]
fn a_shader_can_read_what_is_behind_its_layer() {
    let behind = |layer: Json| {
        shaded(SWAP_BEHIND, |id| {
            vec![left(), with(layer.clone(), "fill", fill(id))]
        })
    };
    let round = behind(json!({"type": "ellipse", "x": 10, "y": 10, "w": 80, "h": 80}));
    assert!(round.is((30, 50), "#0000FF"), "{:?}", round.at(30, 50));
    assert!(round.is((70, 50), "#FFFFFF"));
    assert!(round.is((12, 12), "#FF0000"), "outside the circle");
    let words = json!({"type": "text", "text": "\u{2588}\u{2588}", "size": 40});
    assert!(behind(words).is((20, 20), "#0000FF"), "seen through words");
    let icon = json!({"type": "icon", "icon": "phosphor:square-fill", "w": 40, "h": 40});
    assert!(behind(icon).is((20, 20), "#0000FF"), "seen through an icon");
}

#[test]
fn a_shader_knows_how_far_the_edge_is() {
    let photo = shaded(EDGE, |id| {
        vec![
            json!({"type": "rect", "x": 10, "y": 10, "w": 80, "h": 80, "radius": 20,
            "fill": ["#FF0000", fill(id)]}),
        ]
    });
    assert!(photo.is((15, 50), "#00FF00") && photo.is((50, 85), "#00FF00"));
    assert!(photo.is((25, 50), "#FF0000") && photo.is((50, 50), "#FF0000"));
}

#[test]
fn a_shader_can_read_a_picture() {
    let svg = "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 2 2'>\
        <path fill='#00f' d='M0 0h2v1H0z'/><path fill='#0f0' d='M0 1h2v1H0z'/></svg>";
    let picture = Asset::text("halves.svg", "image/svg+xml", svg);
    let source = shader(
        "uniform sampler2D picture; uniform vec2 u_resolution;\n\
         void main() { gl_FragColor = texture2D(picture, gl_FragCoord.xy / u_resolution); }",
    );
    let given = |picture: &str| {
        let fill = with(
            fill(source.id.as_str()),
            "inputs",
            json!({"picture": picture}),
        );
        json!({"type": "rect", "w": 100, "h": 100, "fill": fill})
    };
    let layers = [given(picture.id.as_str())];
    let photo = photo_of(&[source.clone(), picture.clone()], &layers);
    assert!(photo.is((50, 10), "#0000FF"), "the picture is upright");
    assert!(photo.is((50, 90), "#00FF00"));
    // Without a picture there is nothing to read.
    let photo = photo_of(std::slice::from_ref(&source), &[given("none")]);
    assert!(photo.is((50, 10), "#FFFFFF"));
}

#[test]
fn a_shader_can_be_faded_and_mixed() {
    let faded = |key: &str, value: Json| {
        shaded(FLAT, |id| {
            let fill = with(fill(id), key, value.clone());
            vec![json!({"type": "rect", "w": 100, "h": 100, "fill": ["#00FF00", fill]})]
        })
    };
    assert!(faded("opacity", json!(0.5)).is((50, 50), "#807F00"));
    assert!(faded("opacity", json!(0)).is((50, 50), "#00FF00"));
    assert!(faded("blend", json!("screen")).is((50, 50), "#FFFF00"));
    let layer = shaded(FLAT, |id| {
        vec![
            json!({"type": "rect", "w": 100, "h": 100, "fill": fill(id), "opacity": 0.5,
            "blend": "multiply"}),
        ]
    });
    assert!(layer.is((50, 50), "#FF8080"), "{:?}", layer.at(50, 50));
}

#[test]
fn a_shader_that_does_not_work_shows_as_missing() {
    let photo = shaded("void main() { gl_FragColor = nonsense; }", |id| {
        vec![
            json!({"type": "rect", "w": 100, "h": 50, "fill": fill(id)}),
            json!({"type": "rect", "y": 50, "w": 100, "h": 50, "fill": "#0000FF",
                "effects": [effect(id)]}),
        ]
    });
    assert!(photo.across(20).len() > 4, "a checkerboard");
    assert!(photo.is((50, 75), "#0000FF"), "the layer is left as it is");
}

#[test]
fn a_shader_can_change_a_finished_layer() {
    let photo = shaded(SWAP, |id| {
        vec![
            json!({"type": "frame", "x": 10, "y": 10, "w": 80, "h": 80, "fill": "#FF0000",
            "effects": [effect(id)],
            "children": [{"type": "rect", "x": 20, "y": 20, "w": 20, "h": 20, "fill": "#0000FF"}]}),
        ]
    });
    assert!(photo.is((20, 20), "#0000FF"), "{:?}", photo.at(20, 20));
    assert!(photo.is((40, 40), "#FF0000"), "what is in it too");
    assert!(photo.is((5, 5), "#FFFFFF"));
    // Twice is the same as never.
    let photo = shaded(SWAP, |id| {
        vec![
            json!({"type": "rect", "w": 100, "h": 100, "fill": "#FF0000",
            "effects": [effect(id), effect(id)]}),
        ]
    });
    assert!(photo.is((50, 50), "#FF0000"));
}

#[test]
fn a_shader_over_a_layer_can_see_what_is_behind_it() {
    let source = "/** @object */ uniform sampler2D object; /** @backdrop */ uniform sampler2D view;\n\
        uniform vec2 u_resolution;\n\
        void main() {\n\
            vec2 at = gl_FragCoord.xy / u_resolution;\n\
            vec4 own = texture2D(object, at);\n\
            gl_FragColor = vec4(own.r, texture2D(view, at).g, own.b, 1.0);\n\
        }";
    let photo = shaded(source, |id| {
        vec![
            json!({"type": "rect", "w": 50, "h": 100, "fill": "#00FF00"}),
            json!({"type": "rect", "y": 20, "w": 100, "h": 60, "fill": "#0000FF",
                "effects": [effect(id)]}),
            json!({"type": "rect", "y": 90, "w": 100, "h": 10, "fill": "#000000"}),
        ]
    });
    assert!(photo.is((25, 50), "#00FFFF"), "{:?}", photo.at(25, 50));
    assert!(
        photo.is((75, 50), "#00FFFF"),
        "white has green in it as well"
    );
    assert!(photo.is((25, 10), "#00FF00"));
    assert!(photo.is((25, 95), "#000000"), "what comes later isn't seen");
}

#[test]
fn a_shader_over_a_layer_knows_its_edge() {
    let layer = |more: Json| {
        shaded(EDGE, |id| {
            let mut layer = json!({"type": "rect", "x": 10, "y": 10, "w": 80, "h": 80,
                "fill": "#FF0000", "effects": [effect(id)]});
            for (key, value) in more.as_object().unwrap() {
                layer[key] = value.clone();
            }
            vec![layer]
        })
    };
    // It never reads the layer, so only what it draws is left.
    let plain = layer(json!({}));
    assert!(plain.is((15, 50), "#00FF00") && plain.is((50, 50), "#FFFFFF"));
    let turned = layer(json!({"rotate": 45, "x": 25, "y": 25, "w": 50, "h": 50}));
    assert!(turned.is((50, 20), "#00FF00"), "{:?}", turned.at(50, 20));
    assert!(turned.is((50, 50), "#FFFFFF"));
}

#[test]
fn blur_comes_before_shaders_and_shadows_are_part_of_the_layer() {
    let photo = shaded(SWAP, |id| {
        vec![
            json!({"type": "rect", "x": 20, "y": 20, "w": 40, "h": 40, "fill": "#FFFFFF",
            "effects": [
                {"effect": "shadow", "x": 20, "y": 20, "blur": 0, "color": "#FF0000"},
                effect(id),
            ]}),
        ]
    });
    assert!(
        photo.is((70, 70), "#0000FF"),
        "the shadow, {:?}",
        photo.at(70, 70)
    );
    let photo = shaded(SWAP, |id| {
        vec![json!({"type": "rect", "w": 50, "h": 100, "fill": "#FF0000",
            "effects": [{"effect": "blur", "radius": 10}, effect(id)]})]
    });
    let [r, _, b, _] = photo.at(50, 50);
    assert!(b > 250 && r.abs_diff(128) < 12, "half blue: {r} {b}");
}

#[test]
fn an_artist_knows_what_moves() {
    let stir = |source: &str, as_fill: bool| {
        let asset = shader(source);
        let id = asset.id.as_str();
        let layer = json!({"type": "rect", "w": 100, "h": 100, "fill": "#FF0000"});
        let layer = if as_fill {
            with(layer, "fill", fill(id))
        } else {
            with(layer, "effects", json!([effect(id)]))
        };
        photo_and_stir(&[asset], &[layer], &Look::default()).1
    };
    let time = "uniform float u_time; void main() { gl_FragColor = vec4(u_time); }";
    let mouse = "uniform vec2 u_mouse; void main() { gl_FragColor = vec4(u_mouse, 0.0, 1.0); }";
    for as_fill in [true, false] {
        assert_eq!(stir(FLAT, as_fill), Stir::default());
        let (moves, follows) = (stir(time, as_fill), stir(mouse, as_fill));
        assert!(moves.time && !moves.pointer);
        assert!(follows.pointer && !follows.time);
    }
}

#[test]
fn a_shader_is_told_the_time_and_where_the_pointer_is() {
    let source = "uniform float u_time; uniform vec2 u_mouse; uniform vec2 u_resolution;\n\
        void main() { gl_FragColor = vec4(u_mouse / u_resolution, u_time, 1.0); }";
    let asset = shader(source);
    let look = Look {
        time: 0.4,
        pointer: Some((60.0, 30.0)),
        ..Look::default()
    };
    let layer = json!({"type": "rect", "x": 20, "y": 20, "w": 50, "h": 50,
        "fill": fill(asset.id.as_str())});
    let (photo, _) = photo_and_stir(&[asset], &[layer], &look);
    // 40 of 50 to the right, and 10 of 50 down, which is 40 of 50 up.
    assert!(photo.is((40, 40), "#CCCC66"), "{:?}", photo.at(40, 40));
}

/// Black and white stripes, 10 wide, with glass over the middle.
fn glazed(glass: Json) -> Photo {
    let mut layers: Vec<_> = (0..5)
        .map(|n| json!({"type": "rect", "x": n * 20, "w": 10, "h": 100, "fill": "#000000"}))
        .collect();
    let mut effect = json!({"effect": "glass"});
    for (key, value) in glass.as_object().unwrap() {
        effect[key] = value.clone();
    }
    layers.push(
        json!({"type": "rect", "x": 10, "y": 10, "w": 80, "h": 80, "radius": 20,
        "effects": [effect]}),
    );
    photo(&layers)
}

#[test]
fn glass_bends_what_is_behind_its_rim() {
    let bare = photo(&[json!({"type": "rect", "w": 10, "h": 10, "fill": "#000000"})]);
    assert!(bare.is((5, 5), "#000000") && bare.is((15, 5), "#FFFFFF"));
    let glass = glazed(json!({"refraction": 30, "depth": 20}));
    assert!(
        glass.is((45, 50), "#000000") && glass.is((55, 50), "#FFFFFF"),
        "the middle"
    );
    assert!(
        glass.is((5, 50), "#000000") && glass.is((15, 5), "#FFFFFF"),
        "outside"
    );
    let rim = |photo: &Photo| (12..28).map(|x| photo.at(x, 50)).collect::<Vec<_>>();
    let plain = glazed(json!({"refraction": 0, "depth": 0}));
    assert_ne!(rim(&glass), rim(&plain));
    assert!(plain.is((15, 50), "#FFFFFF") && plain.is((25, 50), "#000000"));
}

#[test]
fn glass_can_be_frosted_and_tinted() {
    let frosted = glazed(json!({"blur": 20}));
    assert!(
        (100..160).contains(&frosted.dark(50, 50)),
        "{}",
        frosted.dark(50, 50)
    );
    let tinted = glazed(json!({"tint": "#FF000080"}));
    assert!(tinted.is((45, 50), "#800000"), "{:?}", tinted.at(45, 50));
    assert!(tinted.is((55, 50), "#FF7F7F"), "{:?}", tinted.at(55, 50));
    assert!(tinted.is((5, 50), "#000000"));
}
