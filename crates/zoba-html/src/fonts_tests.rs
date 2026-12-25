//
//  Zoba
//  fonts_tests.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for finding a page's fonts.

use serde_json::json;

use super::*;

#[test]
fn the_browser_tells_which_font_it_used() {
    let own = Face::of(&json!([
        {"familyName": "Apple Color Emoji", "postScriptName": "AppleColorEmoji", "isCustomFont": false, "glyphCount": 1},
        {"familyName": "Inter", "postScriptName": "Inter-Regular_opsz100000_wght2BC0000", "isCustomFont": true, "glyphCount": 6},
    ]));
    let own = own.unwrap();
    assert_eq!(own.family, "Inter");
    assert!(own.is_own);
    assert_eq!(
        own.axes,
        [("opsz".to_owned(), 16.0), ("wght".to_owned(), 700.0)]
    );
    assert_eq!(own.optical_size(), Some(16.0));
    assert_eq!(Face::of(&json!([])), None);
    // `slnt` is below zero for letters that lean to the right.
    assert_eq!(
        axes("Own_slntFFF60000_XX_wght"),
        [("slnt".to_owned(), -10.0)]
    );
}

#[test]
fn builds_and_tools_change_the_names_of_fonts() {
    for (name, wanted) in [
        ("__Inter_Tight_d65c78", "Inter Tight"),
        ("__Inter_Fallback_d65c78", "Inter"),
        ("Inter Variable", "Inter"),
        ("InterVariable", "Inter"),
        ("\"Geist VF\"", "Geist"),
        ("Roboto Flex", "Roboto Flex"),
    ] {
        assert_eq!(plain(name), wanted);
    }
}

#[test]
fn every_text_gets_the_family_it_has_on_the_page() {
    let face = |family: &str, is_own| Face {
        family: family.to_owned(),
        is_own,
        ..Face::default()
    };
    let name = |face: Option<Face>, list| {
        let own = family(face.as_ref(), list);
        (own.name, own.missing.is_none())
    };
    let there = |name: &str| (name.to_owned(), true);
    let list = "\"__Inter_ab12cd\", sans-serif";
    assert_eq!(name(Some(face("Inter", true)), list), there("Inter"));
    assert_eq!(name(None, list), there("Inter"), "from the list alone");
    assert_eq!(
        name(Some(face("GeistMono", true)), "mono"),
        there("Geist Mono")
    );
    assert_eq!(
        name(Some(face(".SF NS", false)), "system-ui"),
        there("system-ui")
    );
    assert_eq!(
        name(Some(face(".SF NS Mono", false)), "ui-monospace"),
        there("ui-monospace")
    );
    assert_eq!(
        name(Some(face("Helvetica", false)), "Nothing, Helvetica"),
        there("Helvetica"),
        "what isn't there has no say"
    );
    // Files often have another name than styles, which may be the right one.
    let odd = Some(face("Fontfile Bold 2", true));
    assert_eq!(name(odd, "Lora, serif"), there("Lora"));
    // Without it the next one of the list stands in, or one of its kind.
    for (list, wanted) in [
        ("Nobodys, 'No such', Arial, sans-serif", "Arial"),
        ("Nobodys, __Nobodys_Fallback_12ab, Menlo", "Menlo"),
        ("Nobodys, monospace", "monospace"),
        ("Nobodys", "system-ui"),
    ] {
        let own = family(Some(&face("Nobodys Corporate Sans", true)), list);
        assert_eq!(own.name, wanted);
        assert_eq!(own.missing.as_deref(), Some("Nobodys"), "as styles say it");
    }
    let own = family(Some(&face("Nobodys Corporate Sans", true)), "");
    assert_eq!(own.missing.as_deref(), Some("Nobodys Corporate Sans"));
    let kind = |own: &str| family(Some(&face(own, true)), "").name;
    assert_eq!(kind("Nobodys Mono"), "ui-monospace");
    assert_eq!(kind("Nobodys Serif"), "ui-serif");
    assert_eq!(kind("Nobodys Sans Serif"), "system-ui");
    assert_eq!(kind(".SF NS Rounded"), "ui-rounded");
    assert_eq!(kind(".New York"), "ui-serif");
    assert_eq!(family(None, "").name, "system-ui");
}

#[test]
fn a_file_for_each_weight_says_which_it_is() {
    let own = |own: &str, script: &str| {
        let face = Face::of(&json!([
            {"familyName": own, "postScriptName": script, "isCustomFont": true, "glyphCount": 3}
        ]));
        let own = family(face.as_ref(), "plex");
        (own.name, own.weight)
    };
    let is = |name: &str, weight| (name.to_owned(), weight);
    let plex = own("IBM Plex Mono Medm", "IBMPlexMono-Medm");
    assert_eq!(plex, is("IBM Plex Mono", Some(500.0)));
    assert_eq!(own("Inter ExtraBold", "x1"), is("Inter", Some(800.0)));
    let leans = own("Inter ExtraBold", "Inter-ExtraBoldItalic");
    assert_eq!(leans, is("Inter", Some(800.0)));
    assert_eq!(
        own("Archivo Black", "Archivo-Black"),
        is("Archivo Black", None),
        "a family of its own"
    );
    // One that varies is called after its lightest letters, and is as heavy as
    // styles want it to be.
    for script in [
        "SNPro-Medium",
        "SNPro-Regular",
        "SNPro-ExtraLight_wght2760000",
    ] {
        assert_eq!(
            own("SN Pro ExtraLight", script),
            is("SN Pro", None),
            "{script}"
        );
    }
}
