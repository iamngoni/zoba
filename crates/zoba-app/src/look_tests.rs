//
//  Zoba
//  look_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use gpui_kit::{Rgba, TestAppContext, component::ActiveTheme as _};

use super::*;

/// A colour of the window, for measuring.
fn solid(color: Hsla) -> Color {
    let Rgba { r, g, b, .. } = color.into();
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "from 0 to 255"
    )]
    let [r, g, b] = [r, g, b].map(|part| (part * 255.0).round() as u8);
    Color::rgb(r, g, b)
}

#[test]
fn every_word_can_be_read_on_what_is_behind_it() {
    for look in [Look::light(), Look::dark()] {
        for (word, behind) in [
            (look.text, look.panel),
            (look.text, look.chrome),
            (look.text, look.raise),
            (look.text, look.over),
            (look.text, look.row),
            (look.text, look.near_row),
            (look.mute, look.panel),
            (look.mute, look.chrome),
            (look.mute, look.raise),
            (look.mute, look.row),
            (look.faint, look.panel),
            (look.faint, look.raise),
            (look.on_pick, look.pick),
            (look.reuse, look.panel),
            (look.reuse, look.raise),
            (look.reuse, look.row),
            (look.bad, look.panel),
            (look.warn, look.panel),
        ] {
            let contrast = solid(word).contrast(solid(behind));
            assert!(
                contrast >= 4.0,
                "{:?} on {:?} is {contrast:.2} (dark: {})",
                solid(word),
                solid(behind),
                look.is_dark
            );
        }
        for behind in [look.panel, look.raise] {
            let contrast = solid(look.link).contrast(solid(behind));
            assert!(contrast >= 4.5, "{contrast:.2} (dark: {})", look.is_dark);
        }
        let title = look.inks().title.contrast(look.canvas);
        assert!(title >= 4.0, "titles on the canvas: {title:.2}");
    }
}

#[test]
fn a_window_is_as_dark_as_somebody_wants() {
    use WindowAppearance::{Dark, Light};
    assert!(Wanted::System.is_dark(Dark) && !Wanted::System.is_dark(Light));
    assert!(Wanted::Dark.is_dark(Light) && !Wanted::Light.is_dark(Dark));
    for wanted in Wanted::ALL {
        let word = serde_json::to_value(wanted).unwrap();
        assert_eq!(serde_json::from_value::<Wanted>(word).unwrap(), wanted);
        assert!(!wanted.title().is_empty());
    }
    assert!(serde_json::from_str::<Wanted>("\"pink\"").is_err());
}

#[gpui_kit::test]
fn what_the_kit_draws_has_the_same_colours(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        assert_eq!(*Look::of(cx), Look::light());
        for (wanted, look) in [
            (Wanted::Dark, Look::dark()),
            (Wanted::Light, Look::light()),
            (Wanted::Light, Look::light()),
        ] {
            wear(wanted, WindowAppearance::Light, cx);
            assert_eq!(*Look::of(cx), look);
            assert_eq!(cx.theme().is_dark(), look.is_dark);
            assert_eq!(cx.theme().background, look.panel);
            assert_eq!(cx.theme().popover_foreground, look.text);
        }
    });
}

#[test]
fn a_colour_of_a_design_is_the_same_in_the_window() {
    let color = Color::rgb(0x1E, 0x4B, 0x3C);
    assert_eq!(solid(paint(color)), color);
    let clear: Rgba = paint(color.with_alpha(51)).into();
    assert!((clear.a - 0.2).abs() < 0.001);
}
