//
//  Zoba
//  assets_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use super::*;
use crate::keys::Kind;

fn load(path: &str) -> Option<String> {
    let shelf = Shelf::new(Fonts::default());
    let bytes = shelf.load(path).unwrap()?;
    Some(String::from_utf8(bytes.into_owned()).unwrap())
}

#[test]
fn every_tool_has_its_icon() {
    for kind in Kind::ALL {
        let path = format!("icons/{}.svg", kind.icon());
        assert!(
            load(&path).is_some_and(|svg| svg.starts_with("<svg")),
            "{path}"
        );
    }
}

#[test]
fn every_kind_of_layer_has_its_icon() {
    use zoba_file::Combine;
    use zoba_panel::rows::Mark;
    let joined = Combine::ALL.iter().map(|own| Mark::Joined(*own));
    let marks = [
        Mark::Frame,
        Mark::Row,
        Mark::Column,
        Mark::Grid,
        Mark::Group,
        Mark::Rect,
        Mark::Picture,
        Mark::Ellipse,
        Mark::Polygon,
        Mark::Path,
        Mark::Text,
        Mark::Icon,
        Mark::Component,
        Mark::Variants,
        Mark::Use,
        Mark::Script,
        Mark::Web,
        Mark::Note,
        Mark::Other,
    ];
    for mark in marks.into_iter().chain(joined) {
        let path = format!("icons/{}.svg", mark.icon());
        assert!(load(&path).is_some(), "{path}");
    }
}

#[test]
fn icons_of_other_collections_have_their_own_place() {
    let path = path_of(Pack::Phosphor, "house");
    assert_eq!(path, "icons/phosphor/house.svg");
    let other = load(&path).unwrap();
    assert_ne!(Some(other), load("icons/house.svg"));
    assert_eq!(load("icons/nowhere/house.svg"), None);
    assert_eq!(load("icons/no-such-icon.svg"), None);
}
