//
//  Zoba
//  face.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! People and agents, as the first letter of their name in their colour.

use gpui_kit::{Div, FontWeight, ParentElement as _, SharedString, Styled as _, div, px};
use zoba_file::Color;
use zoba_hand::Busy;

use crate::look::paint;

/// Somebody, this many points wide.
#[must_use]
pub fn face(name: &str, size: f32) -> Div {
    let letter = name.chars().next().unwrap_or('?');
    face_of(letter, Busy::color_of(name), size)
}

/// The same for a letter and a colour.
#[must_use]
pub fn face_of(letter: char, color: Color, size: f32) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(size))
        .rounded_full()
        .bg(paint(color))
        .text_color(paint(Busy::ink_on(color, Color::WHITE)))
        .text_size(px((size * 0.6).round()))
        .font_weight(FontWeight::BOLD)
        .child(SharedString::from(letter.to_uppercase().to_string()))
}
