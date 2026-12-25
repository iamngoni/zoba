//
//  Zoba
//  pdf_tests.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for PDFs. On a Mac they are read back with its own PDF reader.

#![allow(clippy::unwrap_used, reason = "tests may be blunt")]

use serde_json::{Value as Json, json};

use super::*;
use crate::{Stock, testing::stage};

/// A PDF with a page of 100 by 100 for each list of layers.
fn pdf(pages: &[&[Json]]) -> Vec<u8> {
    let pages: Vec<_> = pages.iter().map(|layers| stage(layers)).collect();
    let nodes: Vec<Vec<&Node>> = pages.iter().map(|page| page.iter().collect()).collect();
    let sheets: Vec<_> = nodes
        .iter()
        .map(|nodes| Page {
            nodes,
            area: Rect::new(0.0, 0.0, 100.0, 100.0),
            background: None,
        })
        .collect();
    Artist::new(&Stock::default())
        .pdf("Rent & bills", &sheets, &Look::default())
        .unwrap()
}

fn says(pdf: &[u8], words: &str) -> usize {
    let words = words.as_bytes();
    pdf.windows(words.len())
        .filter(|part| *part == words)
        .count()
}

#[test]
fn words_stay_words() {
    let text = json!({"type": "text", "text": "Rent is due", "size": 14});
    let pdf = pdf(&[&[text]]);
    assert!(pdf.starts_with(b"%PDF-"));
    assert_eq!(says(&pdf, "/Title (Rent & bills)"), 1);
    // Inter changes its weight, which only this kind of font can hold.
    assert!(says(&pdf, "/Subtype /Type3") >= 1, "the font is in it");
    assert!(
        says(&pdf, "/ToUnicode") >= 1,
        "with the letters it stands for"
    );
    assert_eq!(says(&pdf, "/Subtype /Image"), 0);
}

#[test]
fn words_that_lead_somewhere_can_be_clicked() {
    let text = json!({"type": "text", "runs": [
        {"text": "Read "},
        {"text": "the docs", "link": "https://example.com/a b"},
    ], "size": 14});
    let pdf = pdf(&[&[text]]);
    assert_eq!(says(&pdf, "/URI (https://example.com/a%20b)"), 1);
}

#[test]
fn a_page_without_a_size_is_refused() {
    let mut artist = Artist::new(&Stock::default());
    let none = artist.pdf("", &[], &Look::default());
    assert_eq!(none.unwrap_err(), CantExport::Empty);
    let page = Page {
        nodes: &[],
        area: Rect::new(0.0, 0.0, 0.0, 10.0),
        background: None,
    };
    let none = artist.pdf("", &[page], &Look::default());
    assert_eq!(none.unwrap_err(), CantExport::Empty);
}

#[cfg(target_os = "macos")]
mod read_back {
    use std::ffi::c_void;

    use objc2_core_foundation::{CFData, CFRetained};
    use objc2_core_graphics::{
        CGBitmapContextCreate, CGColorSpace, CGContext, CGDataProvider, CGImageAlphaInfo, CGPDFBox,
        CGPDFDocument, CGPDFPage, kCGColorSpaceSRGB,
    };

    use zoba_file::Asset;

    use super::*;
    use crate::testing::{Photo, photo_of, stage_with};

    fn open(pdf: &[u8]) -> CFRetained<CGPDFDocument> {
        let data = CFData::from_bytes(pdf);
        let provider = CGDataProvider::with_cf_data(Some(&data)).unwrap();
        CGPDFDocument::with_provider(Some(&provider)).unwrap()
    }

    /// What a page looks like, and its size.
    pub fn page(pdf: &[u8], number: usize) -> (Photo, (f64, f64)) {
        let document = open(pdf);
        let page = CGPDFDocument::page(Some(&document), number).unwrap();
        let size = CGPDFPage::box_rect(Some(&page), CGPDFBox::MediaBox).size;
        let (w, h) = (100, 100);
        let mut pixels = vec![255_u8; w * h * 4];
        // SAFETY: It is the name of a colour space, which never changes.
        let space = CGColorSpace::with_name(Some(unsafe { kCGColorSpaceSRGB })).unwrap();
        // SAFETY: There is room for that many pixels, and they outlive it.
        let context = unsafe {
            CGBitmapContextCreate(
                pixels.as_mut_ptr().cast::<c_void>(),
                w,
                h,
                8,
                w * 4,
                Some(&space),
                CGImageAlphaInfo::PremultipliedLast.0,
            )
        }
        .unwrap();
        CGContext::draw_pdf_page(Some(&context), Some(&page));
        drop(context);
        (Photo::new(pixels, w), (size.width, size.height))
    }

    #[test]
    fn every_page_shows_its_own_layers() {
        let square = |x: i32, fill: &str| json!({"type": "rect", "x": x, "y": 10, "w": 30, "h": 30, "fill": fill});
        let pdf = pdf(&[&[square(10, "#FF0000")], &[square(60, "#0000FF")]]);
        let (first, size) = page(&pdf, 1);
        assert_eq!(size, (100.0, 100.0));
        assert!(first.is((20, 20), "#FF0000"), "{:?}", first.at(20, 20));
        assert!(first.is((70, 20), "#FFFFFF") && first.is((20, 60), "#FFFFFF"));
        let (second, _) = page(&pdf, 2);
        assert!(second.is((70, 20), "#0000FF") && second.is((20, 20), "#FFFFFF"));
    }

    /// Draws a page both ways and compares them where it is told to.
    fn compare(assets: &[Asset], layers: &[Json], places: &[(usize, usize)]) {
        let nodes = stage_with(assets, layers);
        let nodes: Vec<_> = nodes.iter().collect();
        let sheet = Page {
            nodes: &nodes,
            area: Rect::new(0.0, 0.0, 100.0, 100.0),
            background: None,
        };
        let pdf = Artist::new(&Stock::default())
            .pdf("", &[sheet], &Look::default())
            .unwrap();
        let (paper, _) = page(&pdf, 1);
        let screen = photo_of(assets, layers);
        for (x, y) in places {
            let (one, other) = (paper.at(*x, *y), screen.at(*x, *y));
            let is_near = one.iter().zip(other).all(|(a, b)| a.abs_diff(b) <= 12);
            assert!(is_near, "at {x}, {y}: {one:?} instead of {other:?}");
        }
    }

    #[test]
    fn fades_masks_and_blurs_look_like_the_design() {
        let fade = "linear-gradient(90deg, #FF0000, #FF000000)";
        let layers = [
            json!({"type": "rect", "w": 100, "h": 30, "fill": ["#FFDD00", fade]}),
            json!({"type": "frame", "y": 35, "w": 100, "h": 30, "children": [
                {"type": "ellipse", "mask": true, "w": 100, "h": 30, "fill": fade},
                {"type": "rect", "w": 100, "h": 30, "fill": "#0000FF"},
            ]}),
            json!({"type": "rect", "y": 72, "x": 10, "w": 20, "h": 20, "fill": "#00FF00",
                "effects": [{"effect": "blur", "radius": 4}]}),
            json!({"type": "rect", "y": 72, "x": 60, "w": 30, "h": 20, "fill": "#FFFFFF", "effects": [
                {"effect": "shadow", "y": 2, "blur": 6, "color": "#000000", "inner": true},
            ]}),
        ];
        let places = [
            (10, 15),
            (50, 15),
            (90, 15),
            (2, 37),
            (20, 50),
            (50, 50),
            (80, 50),
            (98, 63),
            (20, 82),
            (10, 82),
            (65, 74),
            (75, 85),
        ];
        compare(&[], &layers, &places);
    }

    #[test]
    fn a_fade_in_something_that_is_see_through_or_masked_looks_like_the_design() {
        let fade = "linear-gradient(90deg, #FF0000, #FF000000)";
        let row = |y: i32| json!({"type": "rect", "y": y, "w": 100, "h": 20, "fill": fade});
        let layers = [
            json!({"type": "frame", "w": 100, "h": 20, "opacity": 0.5, "children": [row(0)]}),
            json!({"type": "frame", "y": 25, "w": 100, "h": 20, "blend": "multiply",
                "children": [row(0)]}),
            json!({"type": "frame", "y": 50, "w": 100, "h": 20, "children": [
                {"type": "rect", "mask": true, "w": 100, "h": 20, "fill": "#00000080"}, row(0),
            ]}),
            json!({"type": "frame", "y": 75, "w": 100, "h": 20, "opacity": 0.5, "children": [
                {"type": "rect", "mask": true, "w": 100, "h": 20, "fill": fade}, row(0),
            ]}),
        ];
        let rows = [10, 35, 60, 85];
        let places: Vec<_> = rows
            .iter()
            .flat_map(|y| [10, 40, 70].map(|x| (x, *y)))
            .collect();
        compare(&[], &layers, &places);
    }

    #[test]
    fn shaders_and_shadows_of_letters_look_like_the_design() {
        let source = "uniform vec2 u_resolution; void main() {\n\
            gl_FragColor = vec4(gl_FragCoord.xy / u_resolution, 0.5, 1.0); }";
        let swap = "/** @object */ uniform sampler2D own; uniform vec2 u_resolution;\n\
            void main() { gl_FragColor = texture2D(own, gl_FragCoord.xy / u_resolution).bgra; }";
        let assets = [source, swap].map(|source| Asset::text("a", "x-shader/x-fragment", source));
        let fill = json!({"paint": "shader", "asset": assets[0].id.as_str()});
        let block =
            |x: i32| json!({"type": "text", "x": x, "y": 5, "text": "\u{2588}", "size": 30});
        let mut words = block(5);
        words["fill"] = fill.clone();
        let mut cast = block(60);
        cast["effects"] = json!([{"effect": "shadow", "x": 15, "blur": 0, "color": "#0000FF"}]);
        let layers = [
            words,
            cast,
            json!({"type": "ellipse", "x": 5, "y": 50, "w": 40, "h": 40, "fill": fill,
                "stroke": {"width": 6, "fill": fill}, "blend": "multiply"}),
            json!({"type": "rect", "x": 55, "y": 50, "w": 40, "h": 40, "fill": "#FF0000",
                "effects": [{"effect": "shader", "asset": assets[1].id.as_str()}]}),
        ];
        let places = [
            (12, 20),
            (20, 30),
            (65, 20),
            (82, 20),
            (25, 70),
            (8, 70),
            (75, 70),
            (50, 50),
        ];
        compare(&assets, &layers, &places);
    }

    #[test]
    fn shapes_look_like_the_design() {
        let layers = [
            json!({"type": "rect", "w": 50, "h": 50, "fill": "linear-gradient(90deg, #FF0000, #0000FF)"}),
            json!({"type": "ellipse", "x": 50, "w": 50, "h": 50, "fill": "#00FF00", "opacity": 0.5}),
            json!({"type": "rect", "x": 10, "y": 60, "w": 30, "h": 30, "fill": "#FFFFFF",
                "effects": [{"effect": "shadow", "y": 4, "blur": 8, "color": "#000000"}]}),
            json!({"type": "rect", "x": 60, "y": 60, "w": 30, "h": 30,
                "stroke": {"width": 4, "fill": "#FF00FF"}}),
        ];
        let places = [
            (5, 25),
            (45, 25),
            (75, 25),
            (52, 2),
            (25, 75),
            (25, 94),
            (62, 75),
            (75, 75),
        ];
        compare(&[], &layers, &places);
    }

    #[test]
    fn a_very_long_page_is_made_to_fit() {
        let nodes = stage(&[json!({"type": "rect", "w": 100, "h": 28_800, "fill": "#FF0000"})]);
        let page_of = Page {
            nodes: &[&nodes[0]],
            area: nodes[0].bounds(),
            background: Some("#0000FF".parse().unwrap()),
        };
        let pdf = Artist::new(&Stock::default())
            .pdf("", &[page_of], &Look::default())
            .unwrap();
        let (photo, size) = page(&pdf, 1);
        assert_eq!(size, (50.0, 14_400.0));
        assert!(photo.is((49, 50), "#FF0000"));
    }
}
