//
//  Zoba
//  code_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for variables as constants. What they come out as has also been
//! given to the compilers of all three languages.

use serde_json::json;
use zoba_doc::Document;

use super::*;
use crate::testing::themed;

fn brand() -> Document {
    let vars = json!({
        "ink": {"light": "#17231F", "dark": "#E6EDEA", "about": "Words  on\npaper"},
        "accent/soft": {"value": "#3A6FD080"},
        "text": "$ink",
        "space/4": 16.5,
        "font-body": "Lora",
        "default": "It's $5\n\"now\"",
        "light": true,
    });
    themed(&json!({"mode": ["light", "dark"]}), &vars, &[])
}

#[test]
fn dart_needs_only_widgets() {
    let doc = brand();
    assert_eq!(
        dart(&Tokens::new(&doc), "dueo tokens", "Hello."),
        r#"// Hello.

import 'dart:ui' show lerpDouble;

import 'package:flutter/widgets.dart';

@immutable
class DueoTokens {
  const DueoTokens({
    required this.ink,
    required this.accentSoft,
    required this.text,
    required this.space4,
    required this.fontBody,
    required this.defaultText,
    required this.lightFlag,
  });

  /// Words on paper
  final Color ink;

  final Color accentSoft;

  final Color text;

  final double space4;

  final String fontBody;

  final String defaultText;

  final bool lightFlag;

  static const light = DueoTokens(
    ink: Color(0xFF17231F),
    accentSoft: Color(0x803A6FD0),
    text: Color(0xFF17231F),
    space4: 16.5,
    fontBody: 'Lora',
    defaultText: 'It\'s \$5\n"now"',
    lightFlag: true,
  );

  static const dark = DueoTokens(
    ink: Color(0xFFE6EDEA),
    accentSoft: Color(0x803A6FD0),
    text: Color(0xFFE6EDEA),
    space4: 16.5,
    fontBody: 'Lora',
    defaultText: 'It\'s \$5\n"now"',
    lightFlag: true,
  );

  /// Every theme, by what it is called in the design.
  static const themes = <String, DueoTokens>{'light': light, 'dark': dark};

  /// Something between two themes, to change from one to the other.
  static DueoTokens lerp(DueoTokens from, DueoTokens to, double t) {
    return DueoTokens(
      ink: Color.lerp(from.ink, to.ink, t)!,
      accentSoft: Color.lerp(from.accentSoft, to.accentSoft, t)!,
      text: Color.lerp(from.text, to.text, t)!,
      space4: lerpDouble(from.space4, to.space4, t)!,
      fontBody: t < 0.5 ? from.fontBody : to.fontBody,
      defaultText: t < 0.5 ? from.defaultText : to.defaultText,
      lightFlag: t < 0.5 ? from.lightFlag : to.lightFlag,
    );
  }
}
"#
    );
    // Without numbers there is nothing to import for them.
    let doc = themed(&json!({}), &json!({"ink": "#000000"}), &[]);
    let plain = dart(&Tokens::new(&doc), "ink", "Hello.");
    assert!(!plain.contains("lerpDouble"), "{plain}");
    assert!(
        plain.contains("  static const standard = Ink(\n"),
        "{plain}"
    );
}

#[test]
fn swift_has_a_place_in_the_environment() {
    let doc = brand();
    assert_eq!(
        swift(&Tokens::new(&doc), "dueo tokens", "Hello."),
        r#"// Hello.

import SwiftUI

struct DueoTokens: Sendable {
    /// Words on paper
    var ink: Color
    var accentSoft: Color
    var text: Color
    var space4: CGFloat
    var fontBody: String
    var defaultText: String
    var lightFlag: Bool

    static let light = DueoTokens(
        ink: Color(.sRGB, red: 23 / 255, green: 35 / 255, blue: 31 / 255),
        accentSoft: Color(.sRGB, red: 58 / 255, green: 111 / 255, blue: 208 / 255, opacity: 128 / 255),
        text: Color(.sRGB, red: 23 / 255, green: 35 / 255, blue: 31 / 255),
        space4: 16.5,
        fontBody: "Lora",
        defaultText: "It's $5\n\"now\"",
        lightFlag: true
    )

    static let dark = DueoTokens(
        ink: Color(.sRGB, red: 230 / 255, green: 237 / 255, blue: 234 / 255),
        accentSoft: Color(.sRGB, red: 58 / 255, green: 111 / 255, blue: 208 / 255, opacity: 128 / 255),
        text: Color(.sRGB, red: 230 / 255, green: 237 / 255, blue: 234 / 255),
        space4: 16.5,
        fontBody: "Lora",
        defaultText: "It's $5\n\"now\"",
        lightFlag: true
    )
}

extension EnvironmentValues {
    @Entry var dueoTokens: DueoTokens = .light
}
"#
    );
}

#[test]
fn rust_has_a_constant_for_every_theme() {
    let doc = brand();
    assert_eq!(
        rust(&Tokens::new(&doc), "dueo tokens", "Hello."),
        r#"//! Hello.

/// Every variable in one theme. Colours are red, green, blue and how solid
/// they are, a byte each.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DueoTokens {
    /// Words on paper
    pub ink: u32,
    pub accent_soft: u32,
    pub text: u32,
    pub space_4: f32,
    pub font_body: &'static str,
    pub default_text: &'static str,
    pub light_flag: bool,
}

impl DueoTokens {
    /// The theme `light`.
    pub const LIGHT: Self = Self {
        ink: 0x17231FFF,
        accent_soft: 0x3A6FD080,
        text: 0x17231FFF,
        space_4: 16.5,
        font_body: "Lora",
        default_text: "It's $5\n\"now\"",
        light_flag: true,
    };

    /// The theme `dark`.
    pub const DARK: Self = Self {
        ink: 0xE6EDEAFF,
        accent_soft: 0x3A6FD080,
        text: 0xE6EDEAFF,
        space_4: 16.5,
        font_body: "Lora",
        default_text: "It's $5\n\"now\"",
        light_flag: true,
    };
}
"#
    );
}

#[test]
fn themes_are_every_combination_of_the_axes() {
    let axes = json!({"mode": ["light", "dark"], "size": ["cosy", "tight"]});
    let gap = json!({"value": 16, "when": [{"size": "tight", "value": 8}, {"mode": "dark", "size": "tight", "value": 6}]});
    let doc = themed(&axes, &json!({"gap": gap}), &[]);
    let written = rust(&Tokens::new(&doc), "9 tokens", "Hello.");
    let lines: Vec<&str> = written
        .lines()
        .filter(|line| line.contains("const") || line.contains("gap:"))
        .map(str::trim)
        .collect();
    assert_eq!(
        lines,
        [
            "pub gap: f32,",
            "pub const LIGHT_COSY: Self = Self {",
            "gap: 16.0,",
            "pub const LIGHT_TIGHT: Self = Self {",
            "gap: 8.0,",
            "pub const DARK_COSY: Self = Self {",
            "gap: 16.0,",
            "pub const DARK_TIGHT: Self = Self {",
            "gap: 6.0,",
        ]
    );
    assert!(written.contains("pub struct Tokens9Tokens {"), "{written}");
}

#[test]
fn odd_letters_are_written_another_way() {
    assert_eq!(in_quotes("a\u{7}\\b", '"', &[]), r#""a\u{7}\\b""#);
    assert_eq!(in_quotes("$1 'x'", '\'', &['$']), r"'\$1 \'x\''");
}
