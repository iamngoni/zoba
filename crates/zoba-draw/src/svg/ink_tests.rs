//
//  Zoba
//  ink_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for fills in an SVG.

#![allow(clippy::unwrap_used, reason = "tests may be blunt")]

use proptest::prelude::*;
use serde_json::{Value as Json, json};
use skia_safe::{Color as SkColor, EncodedImageFormat, surfaces};
use zoba_file::Asset;

use super::*;
use crate::svg::{
    Letters,
    tests::{apart, drawn, looks_right, read, written},
};

fn stop(color: &str, at: f32) -> GradientStop {
    GradientStop {
        color: color.parse().unwrap(),
        at,
    }
}

fn said(stops: &[GradientStop]) -> Vec<String> {
    let all = shades(stops).into_iter().map(|tag| {
        let said = |name| tag.get(name).unwrap_or("1").to_owned();
        format!(
            "{} {} {}",
            said("offset"),
            said("stop-color"),
            said("stop-opacity")
        )
    });
    all.collect()
}

#[test]
fn colours_are_short() {
    for (color, name) in [
        ("#FF0000", "#F00"),
        ("#112233", "#123"),
        ("#FF0001", "#FF0001"),
    ] {
        assert_eq!(hex(color.parse().unwrap()), name);
    }
}

#[test]
fn a_colour_that_fades_keeps_its_colour() {
    // The usual ones need no more than they have.
    let plain = [stop("#F00", 0.0), stop("#00F", 1.0)];
    assert_eq!(said(&plain), ["0 #F00 1", "1 #00F 1"]);
    // In black that can't be seen, red would go dark on the way.
    let fading = [stop("#F00", 0.0), stop("#0000", 0.5), stop("#00F", 1.0)];
    assert_eq!(
        said(&fading),
        ["0 #F00 1", "0.5 #F00 0", "0.5 #00F 0", "1 #00F 1"]
    );
    let nothing = [stop("#0000", 0.0), stop("#F000", 1.0)];
    assert_eq!(said(&nothing).len(), 2);
    // Half as solid is a third of the light half way.
    let half = said(&[stop("#F00", 0.0), stop("#0000FF80", 1.0)]);
    assert_eq!(half.len(), usize::from(STEPS) + 1);
    assert_eq!(half[3], "0.5 #A05 0.753");
    // Out of order, and only one.
    assert_eq!(
        said(&[stop("#F00", 0.9), stop("#00F", 0.1)])[0],
        "0.1 #00F 1"
    );
    assert_eq!(said(&[stop("#F00", 0.9)]), ["0.9 #F00 1"]);
}

fn fill(fill: Json) -> Json {
    json!({"type": "rect", "x": 10, "y": 20, "w": 80, "h": 50, "radius": 10, "fill": fill})
}

#[test]
fn gradients_stay_gradients() {
    for (paint, element) in [
        (
            json!("linear-gradient(90deg, #F00, #00F)"),
            "linearGradient",
        ),
        (
            json!({"paint": "linear", "from": [0, 0], "to": [1, 1], "stretch": true, "stops": [["#F00", 0.2], ["#0F0", 0.8]]}),
            "linearGradient",
        ),
        (
            json!("radial-gradient(circle, #F00, #FF08, #0000)"),
            "radialGradient",
        ),
        (
            json!({"paint": "radial", "at": [0.3, 0.4], "size": [1, 0.5], "angle": 30, "stops": [["#F00", 0], ["#00F", 1]]}),
            "radialGradient",
        ),
        (
            json!({"paint": "radial", "at": [0.5, 0.5], "size": [1, 1], "stretch": true, "stops": [["#F00", 0], ["#00F", 1]]}),
            "radialGradient",
        ),
    ] {
        let svg = looks_right(&[], &[fill(paint.clone())]);
        assert_eq!(
            svg.matches(&format!("<{element} ")).count(),
            1,
            "{paint}: {svg}"
        );
        assert!(!svg.contains("<image"), "{svg}");
    }
}

#[test]
fn a_gradient_without_room_is_its_last_colour() {
    let svg = looks_right(
        &[],
        &[fill(
            json!({"paint": "linear", "from": [0.5, 0.5], "to": [0.5, 0.5], "stops": [["#F00", 0], ["#00F", 1]]}),
        )],
    );
    assert!(svg.contains(r##"fill="#00F""##), "{svg}");
    let one = json!({"paint": "radial", "at": [0.5, 0.5], "size": [1, 1], "stops": [["#0A0", 0]]});
    let svg = looks_right(&[], &[fill(one)]);
    assert!(svg.contains(r##"fill="#0A0""##), "{svg}");
}

#[test]
fn what_an_svg_has_no_name_for_is_a_picture() {
    let shader = Asset::text(
        "glow",
        "x-shader/x-fragment",
        "half4 main(float2 at) { return half4(at.x / 80.0, at.y / 50.0, 0.5, 1.0); }",
    );
    for paint in [
        json!({"paint": "angular", "at": [0.5, 0.5], "stops": [["#F00", 0], ["#00F", 1]]}),
        json!({"paint": "mesh", "columns": 2, "rows": 2, "colors": ["#F00", "#0F0", "#00F", "#FF0"]}),
        json!({"paint": "shader", "asset": shader.id.as_str()}),
        json!({"paint": "image", "asset": "gone-000000"}),
        json!([{"paint": "solid", "color": "#EEE"}, {"paint": "angular", "opacity": 0.5, "blend": "multiply",
            "at": [0.5, 0.5], "stops": [["#F00", 0], ["#00F", 1]]}]),
    ] {
        let svg = looks_right(std::slice::from_ref(&shader), &[fill(paint)]);
        assert_eq!(svg.matches("<image ").count(), 1);
        assert_eq!(svg.matches("<pattern ").count(), 1);
    }
}

/// A picture with red, green, blue and yellow quarters.
fn quarters(format: EncodedImageFormat) -> Vec<u8> {
    let mut surface = surfaces::raster_n32_premul((40, 20)).unwrap();
    let colors = [SkColor::RED, SkColor::GREEN, SkColor::BLUE, SkColor::YELLOW];
    for (at, color) in (0_u8..).zip(colors) {
        let (x, y) = (f32::from(at % 2) * 20.0, f32::from(at / 2) * 10.0);
        let mut paint = skia_safe::Paint::default();
        paint.set_color(color);
        surface
            .canvas()
            .draw_rect(SkRect::from_xywh(x, y, 20.0, 10.0), &paint);
    }
    let image = surface.image_snapshot();
    let data = image.encode(None, format, Some(100)).unwrap();
    data.as_bytes().to_vec()
}

#[test]
fn pictures_are_in_it_once_and_placed_the_same() {
    let photo = Asset::from_picture("photo", quarters(EncodedImageFormat::PNG)).unwrap();
    let image = |fit: &str, crop: Json| json!({"paint": "image", "asset": photo.id.as_str(), "fit": fit, "crop": crop});
    let whole = json!([0, 0, 1, 1]);
    let part = json!([0.25, 0.5, 1, 1]);
    for fit in ["cover", "contain", "stretch", "tile"] {
        for crop in [&whole, &part] {
            let svg = written(
                std::slice::from_ref(&photo),
                &[fill(image(fit, crop.clone()))],
                Letters::Outlines,
            );
            let apart = apart(
                &read(&svg),
                &drawn(
                    std::slice::from_ref(&photo),
                    &[fill(image(fit, crop.clone()))],
                ),
            );
            // The two programs make pictures bigger in their own ways, which
            // shows where the colours meet.
            assert!(apart <= 60, "{fit} {crop}: {apart} of 1000\n{svg}");
        }
    }
    let twice = written(
        std::slice::from_ref(&photo),
        &[
            json!({"type": "rect", "w": 40, "h": 20, "fill": image("cover", whole.clone())}),
            json!({"type": "rect", "y": 50, "w": 30, "h": 20, "fill": image("cover", whole)}),
        ],
        Letters::Outlines,
    );
    assert_eq!(twice.matches("data:image/png;base64,").count(), 1);
    assert_eq!(twice.matches("<use ").count(), 2);
}

#[test]
fn pictures_keep_their_kind_when_everybody_can_read_it() {
    let of = |name: &str, bytes: Vec<u8>| {
        let asset = Asset::from_picture(name, bytes).unwrap();
        let fill = json!({"paint": "image", "asset": asset.id.as_str()});
        let layers = [json!({"type": "rect", "w": 40, "h": 20, "fill": fill})];
        written(&[asset], &layers, Letters::Outlines)
    };
    let jpeg = of("photo", quarters(EncodedImageFormat::JPEG));
    assert!(jpeg.contains("data:image/jpeg;base64,/9j/"), "{jpeg}");
    let own = crate::webp::opened(&quarters(EncodedImageFormat::PNG)).unwrap();
    let webp = of("photo", crate::webp::write(&own, 100).unwrap());
    assert!(webp.contains("data:image/png;base64,iVBOR"), "{webp}");
    let drawing = "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"40\" height=\"20\"><path d=\"M0 0H9V9Z\"/></svg>";
    let svg = of("mark", drawing.as_bytes().to_vec());
    assert!(svg.contains("data:image/svg+xml;base64,"), "{svg}");
}

proptest! {
    #![proptest_config(zoba_file::testing::config(64))]

    /// Colours between two that fade are those a browser shows between them.
    #[test]
    fn faded_colours_are_right_all_the_way(
        colors in proptest::collection::vec((any::<u32>(), 0_u8..=100), 2..5),
        across in 0.0_f32..100.0,
    ) {
        let stops: Vec<Json> = colors
            .iter()
            .map(|(color, at)| json!([format!("#{color:08X}"), f64::from(*at) / 100.0]))
            .collect();
        let layers = [json!({"type": "rect", "w": 100, "h": 100, "fill":
            {"paint": "linear", "from": [0, 0.5], "to": [1, 0.5], "stops": stops}})];
        let svg = written(&[], &layers, Letters::Outlines);
        let (a, b) = (read(&svg), drawn(&[], &layers));
        #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "from 0 to 199")]
        let x = (across * 2.0) as usize;
        let (a, b) = (a.at(x, 100), b.at(x, 100));
        // Where two colours are at the same place, either may win the pixel.
        let is_edge = colors.iter().any(|(_, at)| (f32::from(*at) - across).abs() < 1.5);
        for (a, b) in a.into_iter().zip(b) {
            prop_assert!(is_edge || a.abs_diff(b) <= 6, "{a:?} and {b:?} at {across}:\n{svg}");
        }
    }
}
