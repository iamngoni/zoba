//
//  Zoba
//  vector_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use std::{borrow::Cow, io::Write as _};

use flate2::{Compression, write::GzEncoder};
use resvg::usvg::{Node, Paint};

use super::{has_font, plain_colors, read_svg};

#[test]
fn it_reads_what_a_page_reads() {
    let page = "<svg width=\"8\" height=\"4\"><rect id=\"box\" width=\"8\" height=\"4\"/></svg>";
    let mut packed = GzEncoder::new(Vec::new(), Compression::fast());
    let whole = page.replace("<svg", "<svg xmlns=\"http://www.w3.org/2000/svg\"");
    packed.write_all(whole.as_bytes()).unwrap();
    for bytes in [page.as_bytes(), &packed.finish().unwrap()] {
        let tree = read_svg(bytes).unwrap();
        assert_eq!((tree.size().width(), tree.size().height()), (8.0, 4.0));
        assert!(matches!(tree.root().children(), [Node::Path(path)] if path.id() == "box"));
    }
}

#[test]
fn it_says_what_is_wrong() {
    let why = |text: &str| read_svg(text.as_bytes()).unwrap_err();
    assert!(why("<svg><g></svg>").contains("expected 'g' tag, not 'svg'"));
    assert!(why("<svg width=\"0\"/>").contains("size"));
    assert!(read_svg(&[0x1F, 0x8B, 0xFF]).is_err());
}

/// How wide some words are in a font.
fn width(style: &str) -> f32 {
    let text = format!("<svg width='90' height='20'><text y='16' {style}>Rig 5");
    let tree = read_svg(format!("{text}</text></svg>").as_bytes()).unwrap();
    tree.root().abs_bounding_box().width()
}

#[test]
fn it_knows_zobas_own_letters() {
    // Inter is wider than what comes instead of an unknown font.
    let (inter, none) = (width("font-family='Inter'"), width("font-family='No such'"));
    assert!(inter > none + 0.5);
}

#[test]
fn it_writes_in_the_fonts_a_design_would() {
    let same = |a: &str, b: &str| {
        let more = "font-weight='600' font-style='italic' font-stretch='condensed'";
        for more in ["", more] {
            let of = |font: &str| width(&format!("font-family=\"{font}\" {more}"));
            assert!((of(a) - of(b)).abs() < 0.001, "{a} and {b}");
        }
    };
    same("monospace", "Menlo");
    let system = if cfg!(target_os = "macos") {
        ("System Font", "'.SF NS Mono'")
    } else {
        ("Inter", "Menlo")
    };
    same("sans-serif", "Helvetica");
    same("serif", "Times");
    same("No such font", "Times");
    same("-apple-system, Georgia", system.0);
    same("ui-monospace", system.1);
    let of = |font: &str| width(&format!("font-family='{font}'"));
    assert!((of("system-ui") - of("Helvetica")).abs() > 0.1);
}

#[test]
fn it_knows_which_fonts_are_there() {
    let there = [
        "Inter",
        "helvetica",
        "-apple-system",
        "SF Pro",
        "ui-rounded",
        "New York",
    ];
    assert!(there.into_iter().all(has_font));
    assert!(!has_font("No such font"));
}

#[test]
fn colours_may_be_written_in_new_ways() {
    let same = |new: &str, old: &str| assert_eq!(plain_colors(new), old);
    same("<a fill='oklch(1 0 0)'/>", "<a fill='#FFFFFF'/>");
    same("fill:color(srgb 1 0 0 / 0.5);x", "fill:#FF000080;x");
    same("rgb(255 0 0 / 50%) rgb(1, 2, 3)", "#FF000080 rgb(1, 2, 3)");
    // Variables of a page that isn't there.
    same("var(--fill-0, white)", "white");
    same("var(--a, var(--b, lab(0% 0 0)))z", "#000000z");
    same("light-dark(#123, rgb(1, 2, 3))", "#123");
    // What it doesn't know stays.
    let others = [
        "url(#a) matrix(1 0 0 1 2 3)",
        "var(--a)",
        "oklch(a b c)",
        "oklch(1 0 0",
        "xoklch(1 0 0)",
        "\u{e9}(\u{e9})",
    ];
    for own in others {
        assert!(matches!(plain_colors(own), Cow::Borrowed(_)), "{own}");
    }
}

#[test]
fn new_colours_are_seen_in_a_drawing() {
    let color = |fill: &str| {
        let own = format!("<svg width='4' height='4'><path d='M0 0h4v4z' fill='{fill}'/></svg>");
        let tree = read_svg(own.as_bytes()).unwrap();
        match tree.root().children() {
            [Node::Path(path)] => match path.fill().unwrap().paint() {
                Paint::Color(own) => (own.red, own.green, own.blue),
                _ => panic!("no colour"),
            },
            _ => panic!("no path"),
        }
    };
    assert_eq!(color("oklch(62.8% 0.2577 29.23)"), (255, 0, 0));
    assert_eq!(color("var(--ink, #0F0)"), (0, 255, 0));
}
