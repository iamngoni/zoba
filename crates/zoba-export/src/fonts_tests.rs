//
//  Zoba
//  fonts_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for font families as web pages know them.

use super::*;

#[test]
fn fonts_have_something_to_fall_back_on() {
    for (list, written) in [
        ("Inter", "\"Inter\", sans-serif"),
        ("Lora", "\"Lora\", serif"),
        ("JetBrains Mono", "\"JetBrains Mono\", monospace"),
        ("Caveat", "\"Caveat\", cursive"),
        ("Bebas Neue", "\"Bebas Neue\", sans-serif"),
        (
            "Geist , 'SF Pro', system-ui",
            "\"Geist\", \"SF Pro\", system-ui",
        ),
        // Fonts Google doesn't have.
        ("Menlo", "\"Menlo\", monospace"),
        ("Georgia", "\"Georgia\", serif"),
        (
            "Microsoft Sans Serif",
            "\"Microsoft Sans Serif\", sans-serif",
        ),
        ("Avenir", "\"Avenir\", sans-serif"),
        ("", "sans-serif"),
    ] {
        assert_eq!(font_family(list), written);
    }
}
