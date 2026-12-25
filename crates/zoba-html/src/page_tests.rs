//
//  Zoba
//  page_tests.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for turning whole pages, and parts of them, into layers.

use crate::testing::gallery;

/// Checks that pages look as they did once they are layers, with the most of
/// each that may be clearly different. That is the edges of letters, which
/// everybody draws a little differently, and nothing else.
macro_rules! gallery {
    ($($name:ident: $most:literal;)*) => {
        mod looks {
            $(
                #[test]
                fn $name() {
                    let name = stringify!($name);
                    super::gallery(name, |own| own.is_like(name, $most));
                }
            )*
        }
    };
}

gallery! {
    added: 0.007;
    back: 0.021;
    back2: 0.012;
    below: 0.004;
    beside: 0.055;
    borders: 0.004;
    breaks: 0.026;
    broken: 0.047;
    bullets: 0.035;
    canvas: 0.002;
    column: 0.002;
    custom: 0.004;
    cuts: 0.002;
    dress: 0.013;
    edges: 0.006;
    fields: 0.008;
    filters: 0.009;
    flow: 0.018;
    folds: 0.016;
    free: 0.004;
    gradients: 0.002;
    grid: 0.012;
    hero: 0.025;
    hidden: 0.004;
    icons: 0.001;
    inline: 0.016;
    layouts: 0.013;
    letters: 0.035;
    masks: 0.004;
    moving: 0.155;
    nested: 0.021;
    over: 0.004;
    pictures: 0.004;
    row: 0.002;
    scaled: 0.004;
    setting: 0.044;
    shadows: 0.002;
    shifted: 0.022;
    sides: 0.044;
    signs: 0.002;
    slots: 0.007;
    small: 0.027;
    standin: 0.028;
    table: 0.012;
    tiles: 0.003;
    tricks: 0.003;
    turned: 0.012;
    words: 0.034;
    wrap: 0.012;
}
