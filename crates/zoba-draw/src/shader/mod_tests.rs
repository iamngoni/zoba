//
//  Zoba
//  mod_tests.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for running shaders.

#![allow(
    clippy::unwrap_used,
    clippy::needless_pass_by_value,
    reason = "tests may be blunt"
)]

use serde_json::{Value as Json, json};
use skia_safe::{Color as Ink, Matrix, Paint, images, surfaces};

use super::*;
use crate::testing::{Photo, develop};

fn inputs(json: &Json) -> Inputs {
    let map = json.as_object().unwrap();
    map.iter()
        .map(|(name, value)| {
            let input = match value {
                Json::Number(one) => Input::Number(Real::new(one.as_f64().unwrap()).unwrap()),
                Json::Bool(on) => Input::Toggle(*on),
                Json::String(text) => Input::Text(text.as_str().into()),
                Json::Array(all) => Input::Numbers(
                    all.iter()
                        .map(|one| Real::new(one.as_f64().unwrap()).unwrap())
                        .collect(),
                ),
                _ => panic!("{value}"),
            };
            (name.as_str().into(), input)
        })
        .collect()
}

/// A colour that is the same as another when it is off by one, which is how
/// far rounding takes it.
#[derive(Debug)]
pub(in crate::shader) struct Near(pub [u8; 4]);

impl PartialEq<[u8; 4]> for Near {
    fn eq(&self, other: &[u8; 4]) -> bool {
        self.0.iter().zip(other).all(|(a, b)| a.abs_diff(*b) <= 1)
    }
}

/// A picture of a shader on a layer of 10 by 10.
pub(in crate::shader) fn run(source: &str) -> Photo {
    run_with(source, &json!({}), None)
}

fn run_with(source: &str, given: &Json, picture: Option<Sheet>) -> Photo {
    let program = Program::new(source).unwrap_or_else(|error| panic!("{error}"));
    let moment = Moment {
        inputs: &inputs(given),
        size: (10.0, 10.0),
        pixel: 1.0,
        time: 0.0,
        pointer: Some((2.0, 3.0)),
    };
    let builder = program.ready(&moment, |_| picture.clone());
    let mut paint = Paint::default();
    paint.set_shader(builder.make_shader(&Matrix::default()).expect("a shader"));
    let mut surface = surfaces::raster_n32_premul((10, 10)).unwrap();
    surface.canvas().draw_paint(&paint);
    develop(&surface.image_snapshot())
}

/// A picture with a red top half and a blue bottom half, 4 by 4.
fn halves() -> Sheet {
    let mut surface = surfaces::raster_n32_premul((4, 4)).unwrap();
    surface.canvas().clear(Ink::RED);
    let mut paint = Paint::default();
    paint.set_color(Ink::BLUE);
    surface
        .canvas()
        .draw_rect(skia_safe::Rect::from_xywh(0.0, 2.0, 4.0, 2.0), &paint);
    let image = images::raster_from_data(
        surface.image_snapshot().image_info(),
        skia_safe::Data::new_copy(surface.peek_pixels().unwrap().bytes().unwrap()),
        16,
    );
    Sheet {
        shader: image
            .unwrap()
            .to_shader(None, skia_safe::SamplingOptions::default(), None)
            .unwrap(),
        size: (4.0, 4.0),
    }
}

#[test]
fn inputs_reach_the_shader() {
    let source = "uniform float a; uniform vec3 b; uniform bool c; uniform int d; uniform vec2 e;\n\
        void main() { gl_FragColor = vec4(a, b.y, c ? e.y : 0.0, float(d)); }";
    let all = json!({"a": 0.2, "b": "#00FF00", "c": true, "d": 1, "e": [0.1, 0.4]});
    assert_eq!(run_with(source, &all, None).at(5, 5), [51, 255, 102, 255]);
    let few = json!({"b": 0.6, "d": "1", "e": "nonsense"});
    assert_eq!(run_with(source, &few, None).at(5, 5), [0, 153, 0, 255]);
}

#[test]
fn defaults_count_when_nothing_is_given() {
    let source = "/** @default 0.4 */ uniform float a; /** @color @default #FF0000 */ uniform vec4 b;\n\
        /** @default true */ uniform bool c;\n\
        void main() { gl_FragColor = c ? vec4(b.r, a, b.b, b.a) : vec4(0.0); }";
    assert_eq!(run(source).at(5, 5), [255, 102, 0, 255]);
}

#[test]
fn a_number_with_three_digits_is_no_colour() {
    let source = "uniform float a; // @default 200\nuniform vec3 b; // @color @default 200\n\
        void main() { gl_FragColor = vec4(a / 400.0, b.r, 0.0, 1.0); }";
    assert_eq!(run(source).at(5, 5), [128, 34, 0, 255]);
    let given = json!({"a": "300", "b": "0F0"});
    assert_eq!(run_with(source, &given, None).at(5, 5), [191, 0, 0, 255]);
}

#[test]
fn a_shader_knows_its_size_the_time_and_the_pointer() {
    let source = "uniform vec2 u_resolution; uniform vec2 u_mouse; uniform float u_time;\n\
        void main() { gl_FragColor = vec4(u_mouse / u_resolution, u_time, 1.0); }";
    assert_eq!(
        Near(run(source).at(5, 5)),
        [51, 179, 0, 255],
        "up is up in GLSL"
    );
    let program = Program::new(source).unwrap();
    assert!(program.moves() && program.follows());
    let still = Program::new("void main() {}").unwrap();
    assert!(!still.moves() && !still.follows());
}

#[test]
fn a_picture_is_the_right_way_up() {
    let source = "uniform sampler2D a; uniform vec2 u_resolution;\n\
        void main() { gl_FragColor = texture2D(a, gl_FragCoord.xy / u_resolution); }";
    let photo = run_with(source, &json!({}), Some(halves()));
    assert_eq!(photo.at(5, 1), [255, 0, 0, 255]);
    assert_eq!(photo.at(5, 8), [0, 0, 255, 255]);
    assert_eq!(
        run_with(source, &json!({}), None).at(5, 5),
        [0; 4],
        "no picture is nothing"
    );
}

#[test]
fn skias_own_language_works() {
    let source = "uniform float2 u_resolution; uniform half3 u_color; // @default #00FF00\n\
        uniform float list[2]; uniform shader u_picture;\n\
        half4 main(float2 at) { return at.y < 5.0 ? half4(u_color, 1.0) : u_picture.eval(at * 0.4); }";
    let photo = run_with(source, &json!({}), Some(halves()));
    assert_eq!(photo.at(5, 1), [0, 255, 0, 255]);
    assert_eq!(photo.at(5, 8), [0, 0, 255, 255]);
    let inputs = shader_inputs(source).unwrap();
    let kinds: Vec<_> = inputs
        .iter()
        .map(|input| (&*input.name, input.kind))
        .collect();
    let wanted = [
        ("u_color", InputKind::Numbers(3)),
        ("list", InputKind::Numbers(2)),
        ("u_picture", InputKind::Picture),
    ];
    assert_eq!(kinds, wanted);
    let error = shader_inputs("half4 main(float2 at) {\n return nope; }").unwrap_err();
    assert_eq!(
        (error.line, error.to_string().contains("nope")),
        (Some(2), true)
    );
}

#[test]
fn inputs_are_described_for_people() {
    let source = "uniform vec2 u_resolution;\n\
        /** @label Dots @default 3 @range 1, 9 */ uniform int u_count;\n\
        /** @color @default #FF000080 */ uniform vec4 u_dotColor;\n\
        /** @color @default 0, 1, 0 */ uniform vec3 u_other;\n\
        /** @default true */ uniform bool u_on;\n\
        /** @default 1, 2 */ uniform vec2 u_at; uniform float u_plain;\n\
        /** @default object */ uniform sampler2D u_image;\n\
        void main() {}";
    let inputs = shader_inputs(source).unwrap();
    let all: Vec<_> = inputs
        .iter()
        .map(|input| (input.label.as_str(), input.kind, input.default.clone()))
        .collect();
    let number = |one: f64| Real::new(one).unwrap();
    let wanted = [
        (
            "Dots @default 3 @range 1, 9",
            InputKind::Number {
                min: Some(1.0),
                max: Some(9.0),
                whole: true,
            },
            Some(Input::Number(number(3.0))),
        ),
        (
            "Dot color",
            InputKind::Color { alpha: true },
            Some(Input::Text("#FF000080".into())),
        ),
        (
            "Other",
            InputKind::Color { alpha: false },
            Some(Input::Text("#00FF00".into())),
        ),
        ("On", InputKind::Toggle, Some(Input::Toggle(true))),
        (
            "At",
            InputKind::Numbers(2),
            Some(Input::Numbers(vec![number(1.0), number(2.0)])),
        ),
        (
            "Plain",
            InputKind::Number {
                min: None,
                max: None,
                whole: false,
            },
            None,
        ),
        (
            "Image",
            InputKind::Picture,
            Some(Input::Text("object".into())),
        ),
    ];
    assert_eq!(all[1..], wanted[1..]);
    assert_eq!(all[0].1, wanted[0].1);
}

#[test]
fn a_shader_says_which_pictures_it_wants() {
    let source = "/** @content */ uniform sampler2D a; /** @backdrop */ uniform sampler2D b;\n\
        /** @sdf */ uniform sampler2D c; uniform sampler2D d; uniform sampler2D sample;\n\
        void main() { gl_FragColor = texture2D(a, vec2(0)) + texture2D(b, vec2(0))\n\
          + texture2D(c, vec2(0)) + texture2D(d, vec2(0)) + texture2D(sample, vec2(0)); }";
    let program = Program::new(source).unwrap();
    let given = inputs(&json!({"d": "photo-1a2b3c", "sample": "pencil:object"}));
    let mut wanted = Vec::new();
    let moment = Moment {
        inputs: &given,
        size: (1.0, 1.0),
        pixel: 1.0,
        time: 0.0,
        pointer: None,
    };
    program.ready(&moment, |want| {
        wanted.push(format!("{want:?}"));
        None
    });
    assert_eq!(
        wanted,
        [
            "Object",
            "Backdrop",
            "Field",
            "Asset(\"photo-1a2b3c\")",
            "Object"
        ]
    );
    assert_eq!(program.backdrop(&given), Some("b"));
    assert_eq!(program.object(&given), Some("a"));
    let none = Program::new("uniform sampler2D a; void main() {}").unwrap();
    assert_eq!((none.backdrop(&given), none.object(&given)), (None, None));
    let toy = "void mainImage(out vec4 c, in vec2 p) { c = texture(iChannel0, p); }";
    assert_eq!(Program::new(toy).unwrap().object(&given), Some("iChannel0"));
}

#[test]
fn an_error_without_a_line_is_only_words() {
    let error = explained("something odd");
    assert_eq!(
        (error.line, error.to_string().as_str()),
        (None, "something odd")
    );
}
