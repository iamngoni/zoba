//
//  Zoba
//  translate_tests.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for turning GLSL into SkSL.

#![allow(
    clippy::unwrap_used,
    clippy::needless_pass_by_value,
    reason = "tests may be blunt"
)]

use super::*;
use crate::shader::{
    Program, glsl,
    tests::{Near, run},
};

/// What a colour is in a shader whose `main` is this, at the bottom left pixel
/// of a layer of 10 by 10.
fn pixel(source: &str) -> Near {
    Near(run(source).at(0, 9))
}

/// The same for a shader that only sets a colour.
fn color(body: &str) -> Near {
    pixel(&format!("void main() {{ {body} }}"))
}

fn wrong(source: &str) -> String {
    Program::new(source).unwrap_err().to_string()
}

#[test]
fn a_shader_sets_the_colour() {
    assert_eq!(
        color("gl_FragColor = vec4(1., 0., 0., 1.);"),
        [255, 0, 0, 255]
    );
    assert_eq!(
        color("gl_FragData[0] = vec4(0, 1, 0, 1);"),
        [0, 255, 0, 255]
    );
    assert_eq!(color(""), [0, 0, 0, 0]);
    let newer = "#version 300 es\nprecision highp float; in vec2 vUv; out vec4 color;\n\
        void main() { color = vec4(vUv * 20.0, 0.0, 1.0); }";
    assert_eq!(
        pixel(newer),
        [255, 255, 0, 255],
        "the middle of the first pixel is 0.05 along"
    );
}

#[test]
fn pixels_count_from_the_bottom_left() {
    assert_eq!(
        color("gl_FragColor = vec4(gl_FragCoord.xy, gl_FragCoord.z, gl_FragCoord.w);"),
        [128, 128, 0, 255]
    );
}

#[test]
fn a_shader_can_have_variables_of_its_own() {
    let source = "float a; vec2 b = vec2(0.2, 0.4), c; float list[2]; varying vec2 v_uv;\n\
        varying float v_other; bool on; mat2 turn;\n\
        void set(float a) { b.x += a; }\n\
        float get() { return b.x; }\n\
        void main() { set(0.2); a = 1.0; list[1] = 0.6;\n\
          { vec2 b = b * 0.0; a -= b.x; }\n\
          if (!on) gl_FragColor = vec4(get(), b.y, list[1], a); }";
    assert_eq!(pixel(source), [102, 102, 153, 255]);
}

#[test]
fn a_name_inside_hides_the_one_outside() {
    let source = "float x = 1.0;\n\
        float half(float x) { return x * 0.5; }\n\
        void main() { float y = half(x), sample = x; for (int i = 0; i < 2; i++) { float x = 0.0; y += x; }\n\
          float x = 0.2, z = x; gl_FragColor = vec4(y, z, sample, 1.0); }";
    assert_eq!(pixel(source), [128, 51, 255, 255]);
}

#[test]
fn constants_and_structs_stay() {
    let source = "const int COUNT = 3; const float A = 0.1, B = 0.2;\n\
        struct Ray { vec3 from; float far; }; uniform float list[COUNT];\n\
        Ray make(float far) { Ray ray; ray.from = vec3(A); ray.far = far; return ray; }\n\
        Ray last;\n\
        void main() { last = make(B); gl_FragColor = vec4(last.far, last.from.x, float(COUNT) * 0.1, 1.0); }";
    assert_eq!(pixel(source), [51, 26, 77, 255]);
}

#[test]
fn discard_leaves_nothing() {
    assert_eq!(
        color(
            "gl_FragColor = vec4(1.0); if (gl_FragCoord.x < 5.0) discard; else gl_FragColor = vec4(0.5);"
        ),
        [0; 4]
    );
    let deep = |ty: &str| {
        format!("{ty} f() {{ discard; }} void main() {{ gl_FragColor = vec4(1.0); f(); }}")
    };
    for ty in ["float", "vec3", "bool", "int", "void"] {
        assert_eq!(pixel(&deep(ty)), [0; 4], "{ty}");
    }
}

#[test]
fn how_fast_something_changes_is_worked_out() {
    let source = "vec2 p() { return gl_FragCoord.xy * 0.1; }\n\
        void main() { gl_FragColor = vec4(dFdx(p().x), dFdy(p().y), fwidth(p().x + p().y), 1.0); }";
    assert_eq!(pixel(source), [26, 26, 51, 255]);
    let many = "void main() { vec3 slope = fwidth(vec3(gl_FragCoord.xy, 0.0) * 0.1);\n\
        float a = max(fwidth(gl_FragCoord.x), 0.0), b = 0.4; gl_FragColor = vec4(slope.xy, b, a); }";
    assert_eq!(pixel(many), [26, 26, 102, 255]);
}

#[test]
fn newer_functions_work() {
    let source =
        "void main() { gl_FragColor = vec4(tanh(0.5), round(0.6), trunc(1.9) - 0.5, cosh(0.0)); }";
    assert_eq!(pixel(source), [118, 255, 128, 255]);
    let own = "float round(float x) { return 0.2; } float saturate(float x) { return 0.4; }\n\
        void main() { gl_FragColor = vec4(round(0.9), saturate(9.0), sinh(vec2(0.0)).x, 1.0); }";
    assert_eq!(pixel(own), [51, 102, 0, 255]);
}

#[test]
fn a_value_can_have_the_name_of_a_function() {
    let known = SHARED.iter().chain(&BROUGHT).chain(&TAKEN);
    let known = known.chain(LATER.iter().map(|(name, _)| name));
    for name in known.filter(|name| !["in", "out", "main"].contains(name)) {
        let outside = format!(
            "uniform float {name}; // @default 0.2\n\
             void main() {{ gl_FragColor = vec4({name}, 0.0, 0.0, 1.0); }}"
        );
        assert_eq!(pixel(&outside), [51, 0, 0, 255], "{name}");
        let fixed = format!(
            "const float {name} = 0.4;\n\
             void main() {{ gl_FragColor = vec4({name}, 0.0, 0.0, 1.0); }}"
        );
        assert_eq!(pixel(&fixed), [102, 0, 0, 255], "{name}");
        let inside = format!(
            "float {name}; float get(float {name}) {{ return {name} * 0.5; }}\n\
             void main() {{ {name} = 0.8; float a = get({name}); {{ float {name} = a; a = {name}; }}\n\
             gl_FragColor = vec4(a, 0.0, 0.0, 1.0); }}"
        );
        assert_eq!(pixel(&inside), [102, 0, 0, 255], "{name}");
    }
    let both =
        "void main() { float mix = mix(0.0, 1.0, 0.2); gl_FragColor = vec4(vec3(mix), 1.0); }";
    assert_eq!(pixel(both), [51, 51, 51, 255]);
}

#[test]
fn functions_can_be_announced_and_share_names() {
    let source = "float f(float x); float f(vec2 x);\n\
        void main() { gl_FragColor = vec4(f(0.2), f(vec2(0.2)), 0.0, 1.0); }\n\
        float f(float x) { return x; } float f(vec2 x) { return x.x + x.y; }";
    assert_eq!(pixel(source), [51, 102, 0, 255]);
}

#[test]
fn a_shadertoy_works() {
    let source = "void mainImage(out vec4 fragColor, in vec2 fragCoord) {\n\
        vec2 uv = fragCoord / iResolution.xy; fragColor = vec4(uv.x * 10.0, iTime, 0.2, 0.0); }";
    assert_eq!(pixel(source), [128, 0, 51, 255], "it is never see-through");
}

#[test]
fn a_picture_can_be_handed_from_function_to_function() {
    let source = "uniform sampler2D u_a; uniform sampler2D u_b;\n\
        vec4 deep(sampler2D from, float x) { return texture2D(from, vec2(x)); }\n\
        vec4 mid(float x, sampler2D one, sampler2D two) { return deep(one, x) + deep(two, x); }\n\
        void main() { gl_FragColor = mid(0.5, u_a, u_b) + deep(u_a, 0.1); }";
    let code = translate(glsl::read(source).unwrap()).unwrap().code;
    assert!(code.contains("deep_of_u_a") && code.contains("deep_of_u_b"));
    assert!(code.contains("mid_of_u_a_of_u_b"));
    assert!(Program::new(source).is_ok(), "{code}");
}

#[test]
fn pictures_are_read_in_every_way() {
    let source = "uniform sampler2D u_a; void main() { vec2 uv = vec2(0.5);\n\
        gl_FragColor = texture2D(u_a, uv, 2.0) + texture(u_a, uv) + textureLod(u_a, uv, 0.0)\n\
          + texelFetch(u_a, ivec2(1, 2), 0) + vec4(vec2(textureSize(u_a, 0)), 0.0, 1.0); }";
    assert!(Program::new(source).is_ok(), "{:?}", Program::new(source));
}

#[test]
fn mistakes_point_at_their_line() {
    for (source, message) in [
        ("float a;", "there is no `void main()`"),
        (
            "void main() {\n\n  float a = nope;\n}",
            "line 3: unknown identifier `nope`",
        ),
        ("void main() {\n  gl_FragColor = 1.0;\n}", "line 2: "),
        (
            "int i;\nvoid main() { while (i < 3) { i++; } }",
            "line 2: loops have to count",
        ),
        (
            "uniform sampler2D a;\nvoid main() { gl_FragColor = vec4(a); }",
            "line 2: a picture such as `a`",
        ),
        (
            "void main() {\n gl_FragColor = texture2D(b, vec2(0)); }",
            "line 2: `b` isn't a `uniform sampler2D`",
        ),
        (
            "uniform sampler2D a;\nvoid main() { texture2D(a); }",
            "line 2: where to look",
        ),
        (
            "uniform samplerCube a;\nvoid main() {}",
            "line 1: a uniform can't be a `samplerCube`",
        ),
        (
            "uniform float a[N];\nvoid main() {}",
            "line 1: the length of a list",
        ),
        (
            "void main() { textureCube(a, b); }",
            "line 1: `textureCube` can't be used here",
        ),
        ("void main()\n", "line 1: a function's `{` is missing"),
        ("void main() {", "line 1: this bracket is never closed"),
        ("void f(", "line 1: this bracket is never closed"),
        ("float a", "line 1: a `;` is missing"),
        ("a = 1;", "line 1: `a` can't be here"),
    ] {
        let said = wrong(source);
        assert!(said.starts_with(message), "{source:?}: {said}");
    }
}

#[test]
fn messages_speak_the_shaders_own_words() {
    let said = wrong("float half;\nvoid main() { half = vec2(1.0); }");
    assert!(!said.contains("zg") && !said.contains("_z"), "{said}");
}

#[test]
fn a_long_shader_from_the_web_works() {
    let source = "
#ifdef GL_ES
precision mediump float;
#endif
#define TAU 6.28318530718
#define rot(a) mat2(cos(a), -sin(a), sin(a), cos(a))
uniform vec2 u_resolution;
uniform float u_time;
uniform bool u_dark; // @default true
float map(vec3 p) {
    p.xz *= rot(u_time);
    return length(p) - 1.0;
}
vec3 normal(vec3 p) {
    vec2 e = vec2(1e-3, 0.0);
    return normalize(vec3(map(p + e.xyy) - map(p - e.xyy),
                          map(p + e.yxy) - map(p - e.yxy),
                          map(p + e.yyx) - map(p - e.yyx)));
}
void main() {
    vec2 uv = (gl_FragCoord.xy * 2.0 - u_resolution) / u_resolution.y;
    vec3 from = vec3(0.0, 0.0, -3.0), to = normalize(vec3(uv, 1.6));
    float far = 0.0;
    for (int i = 0; i < 64; i++) {
        float step = map(from + to * far);
        if (step < 0.001 || far > 10.0) break;
        far += step;
    }
    vec3 color = vec3(u_dark ? 0.0 : 1.0);
    if (far < 10.0) {
        vec3 n = normal(from + to * far);
        color = 0.5 + 0.5 * n;
    }
    gl_FragColor = vec4(color, 1.0);
}";
    let photo = run(source);
    assert_eq!(photo.at(0, 0), [0, 0, 0, 255], "the corner is empty");
    let [_, _, blue, _] = photo.at(5, 5);
    assert!(blue < 20, "the ball faces us");
}
