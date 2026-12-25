//
//  Zoba
//  svg_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use std::borrow::Cow;

use super::*;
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

const VIEW: &str =
    r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 40 20"><path d="M0 0h9"/></svg>"#;

#[test]
fn an_svg_keeps_its_shape_as_it_says() {
    let middle = |covers| Aspect::Kept {
        covers,
        x: 0.5,
        y: 0.5,
    };
    assert_eq!(Aspect::of(VIEW), middle(false));
    assert_eq!(
        Aspect::of(r#"<svg width="40" height="20"/>"#),
        Aspect::Pulled,
        "nothing tells which part of it is to be kept"
    );
    let told = |words: &str| {
        Aspect::of(&VIEW.replace("viewBox", &format!("preserveAspectRatio='{words}' viewBox")))
    };
    assert_eq!(told("none"), Aspect::Pulled);
    assert_eq!(told("xMidYMid slice"), middle(true));
    assert_eq!(told("something"), middle(false), "as if it said nothing");
    let corner = Aspect::Kept {
        covers: false,
        x: 0.0,
        y: 1.0,
    };
    assert_eq!(told("xMinYMax meet"), corner);
    for own in [Aspect::Pulled, middle(true), corner] {
        assert_eq!(told(&own.to_string()), own, "{own}");
    }
    // Twice as wide as high, in a box that is as wide as high.
    let place = |own: Aspect| own.place((40.0, 20.0), (60.0, 60.0));
    assert_eq!(place(Aspect::Pulled), [0.0, 0.0, 60.0, 60.0]);
    assert_eq!(place(middle(false)), [0.0, 15.0, 60.0, 30.0]);
    assert_eq!(place(middle(true)), [-30.0, 0.0, 120.0, 60.0]);
    assert_eq!(place(corner), [0.0, 30.0, 60.0, 30.0]);
}

#[test]
fn an_svg_gets_another_size() {
    assert!(!has_size(VIEW) && has_size(r#"<svg width="4cm" height="20"/>"#));
    assert!(!has_size(
        r#"<svg width="100%" height='100%' viewBox="0 0 1 1"/>"#
    ));
    let sized = |svg: &str| sized_svg(svg, (40.0, 20.0), (60.0, 24.5)).unwrap();
    assert_eq!(
        sized(VIEW),
        r#"<svg width="60" height="24.5" xmlns="http://www.w3.org/2000/svg" viewBox="0 0 40 20"><path d="M0 0h9"/></svg>"#
    );
    // One that says how large it is, says it now, and is pulled into shape.
    assert_eq!(
        sized("<!-- <svg> --><svg x='4' width='40' fill='none' height=\"20\" ><g/></svg>"),
        "<svg width=\"60\" height=\"24.5\" fill='none' viewBox=\"0 0 40 20\" \
         preserveAspectRatio=\"none\" ><g/></svg>"
    );
    assert_eq!(
        sized("<svg><g/></svg>"),
        "<svg width=\"60\" height=\"24.5\" viewBox=\"0 0 40 20\" preserveAspectRatio=\"none\"><g/></svg>"
    );
    assert_eq!(sized_svg("a picture", (1.0, 1.0), (2.0, 2.0)), None);
}
