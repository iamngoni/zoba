//
//  Zoba
//  svg_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use std::borrow::Cow;

use super::whole_svg;
use crate::{Asset, AssetData};

#[test]
fn an_svg_from_a_web_page_gets_its_names() {
    const SVG: &str = "xmlns=\"http://www.w3.org/2000/svg\"";
    const LINK: &str = "xmlns:xlink=\"http://www.w3.org/1999/xlink\"";
    let page = "<svg viewBox=\"0 0 24 24\"><path d=\"M4 4h16\"/></svg>";
    assert_eq!(
        whole_svg(page),
        format!("<svg {SVG} viewBox=\"0 0 24 24\"><path d=\"M4 4h16\"/></svg>")
    );
    let link = "<!-- <svg> --><svg width='2'><use xlink:href='#a'/></svg>";
    assert_eq!(
        whole_svg(link),
        format!("<!-- <svg> --><svg {SVG} {LINK} width='2'><use xlink:href='#a'/></svg>")
    );
    let half = format!("<svg\n{SVG}><use xlink:href='#a'/></svg>");
    assert_eq!(
        whole_svg(&half),
        format!("<svg {LINK}\n{SVG}><use xlink:href='#a'/></svg>")
    );
    // Whole ones, and what isn't one, stay as they are.
    for text in [
        format!("<svg width=\"2\" {SVG}><g/></svg>"),
        format!("<svg {LINK} {SVG}><use xlink:href='#a'/></svg>"),
        "<svg:svg xmlns:svg=\"http://www.w3.org/2000/svg\"/>".to_owned(),
        "no picture".to_owned(),
        "<svg".to_owned(),
    ] {
        assert!(matches!(whole_svg(&text), Cow::Borrowed(_)), "{text}");
    }
}

#[test]
fn an_svg_is_kept_whole() {
    let asset = Asset::from_picture("a.svg", b"<svg width='3' height='2'/>".to_vec()).unwrap();
    assert_eq!(asset.size, Some((3, 2)));
    let AssetData::Text(text) = asset.data else {
        panic!("an SVG is text");
    };
    assert_eq!(
        &*text,
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width='3' height='2'/>"
    );
}
