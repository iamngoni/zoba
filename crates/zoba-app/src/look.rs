//
//  Zoba
//  look.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What the window looks like: its colours, light and dark.
//!
//! The greys have next to no hue, so that they don't change how the colours of
//! a design look.

use std::sync::LazyLock;

use gpui_kit::{
    App, Global, Hsla, SharedString, WindowAppearance,
    component::{Theme, ThemeMode},
    px, rgba,
};
use serde::{Deserialize, Serialize};
use zoba_file::Color;
use zoba_hand::Inks;

/// How large words are, in points.
pub const SIZE: f32 = 12.5;
/// How large small words are.
pub const SMALL: f32 = 11.5;
/// How tall what one types in or presses is.
pub const FIELD: f32 = 28.0;
/// How tall a row of a list is.
pub const ROW: f32 = 27.0;
/// How far the content of a panel is from its sides.
pub const SIDE: f32 = 14.0;

/// The colours of the window.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    /// Whether it is dark.
    pub is_dark: bool,
    /// Behind the tabs.
    pub chrome: Hsla,
    /// Behind panels.
    pub panel: Hsla,
    /// Behind what one can type in or press.
    pub raise: Hsla,
    /// The same with the pointer over it.
    pub over: Hsla,
    /// Lines between parts.
    pub line: Hsla,
    /// Words.
    pub text: Hsla,
    /// Words that matter less.
    pub mute: Hsla,
    /// Labels and hints.
    pub faint: Hsla,
    /// Behind a page that has no colour of its own.
    pub canvas: Color,
    /// What is selected, and what one is most likely to press.
    pub pick: Hsla,
    /// Words on that.
    pub on_pick: Hsla,
    /// Words that lead somewhere.
    pub link: Hsla,
    /// Behind a selected row.
    pub row: Hsla,
    /// Behind a row that belongs to what is selected.
    pub near_row: Hsla,
    /// Components and uses of them.
    pub reuse: Hsla,
    /// What went wrong, and what can't be taken back.
    pub bad: Hsla,
    /// What needs a look.
    pub warn: Hsla,
    /// The shade under what floats.
    pub shade: Hsla,
}

static LIGHT: LazyLock<Look> = LazyLock::new(Look::light);
static DARK: LazyLock<Look> = LazyLock::new(Look::dark);

/// The look that every window has now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wearing(&'static Look);

impl Global for Wearing {}

impl Look {
    /// A light window.
    #[must_use]
    pub fn light() -> Self {
        Self {
            is_dark: false,
            chrome: ink(0xEB, 0xEC, 0xEF),
            panel: ink(0xFA, 0xFA, 0xFB),
            raise: ink(0xEC, 0xED, 0xF0),
            over: ink(0xE2, 0xE4, 0xE8),
            line: ink(0xDC, 0xDE, 0xE3),
            text: ink(0x1B, 0x1D, 0x21),
            mute: ink(0x53, 0x58, 0x62),
            faint: ink(0x6E, 0x74, 0x80),
            canvas: Color::rgb(0xE6, 0xE8, 0xEB),
            pick: ink(0x2D, 0x6B, 0xFF),
            on_pick: ink(0xFF, 0xFF, 0xFF),
            link: ink(0x1F, 0x5B, 0xE8),
            row: ink(0xD5, 0xE2, 0xFF),
            near_row: ink(0xEC, 0xF2, 0xFF),
            reuse: ink(0x73, 0x40, 0xD9),
            bad: ink(0xC9, 0x2A, 0x2A),
            warn: ink(0x9A, 0x5B, 0x00),
            shade: ink(0x14, 0x18, 0x20).opacity(0.18),
        }
    }

    /// A dark one.
    #[must_use]
    pub fn dark() -> Self {
        Self {
            is_dark: true,
            chrome: ink(0x1B, 0x1C, 0x1F),
            panel: ink(0x20, 0x22, 0x26),
            raise: ink(0x2A, 0x2D, 0x32),
            over: ink(0x34, 0x38, 0x3F),
            line: ink(0x31, 0x34, 0x3A),
            text: ink(0xE6, 0xE7, 0xEA),
            mute: ink(0xA8, 0xAC, 0xB5),
            faint: ink(0x88, 0x8D, 0x98),
            canvas: Color::rgb(0x13, 0x14, 0x17),
            pick: ink(0x5B, 0x9B, 0xFF),
            on_pick: ink(0x0C, 0x14, 0x20),
            link: ink(0x5B, 0x9B, 0xFF),
            row: ink(0x28, 0x40, 0x6A),
            near_row: ink(0x24, 0x2C, 0x3C),
            reuse: ink(0xB5, 0x9B, 0xFF),
            bad: ink(0xFF, 0x7B, 0x72),
            warn: ink(0xE3, 0xB3, 0x41),
            shade: ink(0x00, 0x00, 0x00).opacity(0.45),
        }
    }

    /// The look that is used now.
    #[must_use]
    pub fn of(cx: &App) -> &'static Self {
        cx.try_global::<Wearing>().map_or(&*LIGHT, |worn| worn.0)
    }

    /// The colours of what the hand shows over a design.
    #[must_use]
    pub fn inks(&self) -> Inks {
        if !self.is_dark {
            return Inks::default();
        }
        Inks {
            pick: Color::rgb(0x4B, 0x8D, 0xFF),
            reuse: Color::rgb(0xA8, 0x82, 0xFF),
            near: Color::rgb(0xFF, 0x4D, 0x6D),
            title: Color::rgb(0xA1, 0xA5, 0xAE),
            paper: Color::WHITE,
            behind: self.canvas,
            ruler: Color::rgb(0x20, 0x22, 0x26),
            scale: Color::rgb(0x88, 0x8D, 0x98),
        }
    }
}

/// How somebody wants the window to look.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Wanted {
    /// As the Mac does.
    #[default]
    System,
    /// Always light.
    Light,
    /// Always dark.
    Dark,
}

impl Wanted {
    /// All of them.
    pub const ALL: [Self; 3] = [Self::System, Self::Light, Self::Dark];

    /// What it is called.
    #[must_use]
    pub const fn title(self) -> &'static str {
        match self {
            Self::System if cfg!(target_os = "macos") => "As the Mac",
            Self::System => "As the system",
            Self::Light => "Light",
            Self::Dark => "Dark",
        }
    }

    /// Whether that is dark now.
    #[must_use]
    pub const fn is_dark(self, mac: WindowAppearance) -> bool {
        match self {
            Self::Light => false,
            Self::Dark => true,
            Self::System => matches!(mac, WindowAppearance::Dark | WindowAppearance::VibrantDark),
        }
    }
}

/// Gives every window its colours.
pub fn wear(wanted: Wanted, mac: WindowAppearance, cx: &mut App) {
    let look: &'static Look = if wanted.is_dark(mac) { &DARK } else { &LIGHT };
    let worn = Wearing(look);
    if cx.try_global::<Wearing>() == Some(&worn) {
        return;
    }
    cx.set_global(worn);
    // The kit's menus, fields and tips look the same as everything else.
    Theme::update(cx, |theme| {
        theme.mode = if look.is_dark {
            ThemeMode::Dark
        } else {
            ThemeMode::Light
        };
    });
    Theme::update(cx, |theme| {
        let colors = &mut theme.colors;
        colors.background = look.panel;
        colors.foreground = look.text;
        colors.border = look.line;
        colors.input = look.line;
        colors.popover = look.panel;
        colors.popover_foreground = look.text;
        colors.accent = look.raise;
        colors.accent_foreground = look.text;
        colors.muted = look.raise;
        colors.muted_foreground = look.faint;
        colors.primary = look.pick;
        colors.primary_hover = look.pick;
        colors.primary_active = look.pick;
        colors.primary_foreground = look.on_pick;
        colors.button_primary = look.pick;
        colors.button_primary_hover = look.pick;
        colors.button_primary_active = look.pick;
        colors.button_primary_foreground = look.on_pick;
        colors.secondary = look.raise;
        colors.secondary_hover = look.over;
        colors.secondary_active = look.over;
        colors.secondary_foreground = look.text;
        colors.danger = look.bad;
        colors.ring = look.pick;
        colors.caret = look.text;
        colors.selection = look.row;
        colors.list = look.panel;
        colors.list_hover = look.raise;
        colors.list_active = look.row;
        colors.list_active_border = look.pick;
        colors.switch = look.over;
        colors.slider_bar = look.pick;
        colors.link = look.pick;
        theme.font_size = px(SIZE);
        theme.font_family = SharedString::from(".SystemUIFont");
        theme.radius = px(6.0);
        theme.radius_lg = px(10.0);
        theme.focus_ring = false;
    });
}

fn ink(r: u8, g: u8, b: u8) -> Hsla {
    paint(Color::rgb(r, g, b))
}

/// A colour of the window, for a design.
#[must_use]
pub fn unpaint(ink: Hsla) -> Color {
    let ink = gpui_kit::Rgba::from(ink);
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "it is from 0 to 255"
    )]
    let byte = |own: f32| (own.clamp(0.0, 1.0) * 255.0).round() as u8;
    Color::rgb(byte(ink.r), byte(ink.g), byte(ink.b)).with_alpha(byte(ink.a))
}

/// A colour of a design, for the window.
#[must_use]
pub fn paint(color: Color) -> Hsla {
    let [r, g, b, a] = [color.r, color.g, color.b, color.a].map(u32::from);
    rgba(r << 24 | g << 16 | b << 8 | a).into()
}

#[cfg(test)]
#[path = "look_tests.rs"]
mod tests;
