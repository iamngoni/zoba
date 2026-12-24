//
//  Zoba
//  palette.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Colours that go with other colours, and can be read on them.

use csscolorparser::Color as Precise;
use zoba_file::Color;

/// How light, how strong and which hue, the way eyes see them.
fn seen(color: Color) -> [f32; 3] {
    let [light, strong, hue, _] = Precise::from_rgba8(color.r, color.g, color.b, 255).to_oklcha();
    [light, strong, hue]
}

/// What no screen can show gets paler, and keeps its hue.
fn made([light, strong, hue]: [f32; 3]) -> Color {
    let at = |strong: f32| Precise::from_oklcha(light, strong, hue, 1.0);
    let can_be_shown = |strong: f32| {
        let color = at(strong);
        let parts = [color.r, color.g, color.b];
        parts.iter().all(|part| (-0.001..=1.001).contains(part))
    };
    let mut most = strong;
    if !can_be_shown(strong) {
        let mut least = 0.0;
        for _ in 0..12 {
            let middle = f32::midpoint(least, most);
            if can_be_shown(middle) {
                least = middle;
            } else {
                most = middle;
            }
        }
        most = least;
    }
    let [r, g, b, _] = at(most).clamp().to_rgba8();
    Color::rgb(r, g, b)
}

/// So much of `color` in `ground`.
pub(crate) fn tinted(ground: Color, color: Color, part: f32) -> Color {
    let [from, to] = [ground, color]
        .map(|color| Precise::from_rgba8(color.r, color.g, color.b, 255).to_oklaba());
    let at = |place: usize| from[place] + (to[place] - from[place]) * part;
    let [r, g, b, _] = Precise::from_oklaba(at(0), at(1), at(2), 1.0)
        .clamp()
        .to_rgba8();
    Color::rgb(r, g, b)
}

/// The least contrast a colour has with any of these.
pub(crate) fn contrast(color: Color, on: &[Color]) -> f64 {
    let all = on.iter().map(|ground| ground.contrast(color));
    all.fold(f64::INFINITY, f64::min)
}

/// The colour closest to this one that has at least so much contrast with all
/// of these. It keeps its hue and only gets darker or lighter.
pub(crate) fn readable(color: Color, on: &[Color], least: f64) -> Color {
    if contrast(color, on) >= least {
        return color;
    }
    // Black has more contrast with this than white, and the other way round.
    let is_light = contrast(Color::BLACK, on) >= contrast(Color::WHITE, on);
    let (step, end) = if is_light {
        (-0.005, Color::BLACK)
    } else {
        (0.005, Color::WHITE)
    };
    let [mut light, strong, hue] = seen(color);
    while (0.0..=1.0).contains(&light) {
        light += step;
        let new = made([light, strong, hue]);
        if contrast(new, on) >= least {
            return new;
        }
    }
    end
}

/// Which of two inks reads better on a ground, and black or white when
/// neither does well.
pub(crate) fn ink_on(ground: Color, inks: [Color; 2]) -> Color {
    let best = |inks: [Color; 2]| {
        let [one, other] = inks;
        if ground.contrast(one) >= ground.contrast(other) {
            one
        } else {
            other
        }
    };
    let own = best(inks);
    if ground.contrast(own) >= 4.5 {
        own
    } else {
        best([Color::BLACK, Color::WHITE])
    }
}

#[cfg(test)]
#[path = "palette_tests.rs"]
mod tests;
