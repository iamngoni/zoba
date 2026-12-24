//
//  Zoba
//  sampler_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for colours from the screen.

use super::*;

#[test]
fn colours_come_in_the_space_of_designs() {
    let own = NSColor::colorWithSRGBRed_green_blue_alpha(47.0 / 255.0, 158.0 / 255.0, 0.5, 1.0);
    assert_eq!(color_of(&own), Some(Color::rgb(47, 158, 128)));
    // The same red, on a screen that can show stronger ones.
    let wide = NSColor::colorWithDisplayP3Red_green_blue_alpha(0.9175, 0.2003, 0.1386, 1.0);
    let own = color_of(&wide).unwrap();
    assert!(own.r > 250 && own.g < 8 && own.b < 8, "{own}");
}
