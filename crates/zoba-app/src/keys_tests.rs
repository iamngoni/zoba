//
//  Zoba
//  keys_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use std::collections::BTreeMap;

use gpui_kit::{KeyBindingContextPredicate, Keystroke, OperatingSystem, TestAppContext};

use super::*;

const HERE: OperatingSystem = if cfg!(target_os = "macos") {
    OperatingSystem::Mac
} else if cfg!(windows) {
    OperatingSystem::Windows
} else {
    OperatingSystem::Linux
};

#[test]
fn every_shortcut_can_be_read() {
    let all = shortcuts();
    for own in &all {
        let read = Keystroke::parse_with_os(&own.key, HERE);
        assert!(read.is_ok(), "{}", own.key);
        if let Some(place) = own.place {
            assert!(KeyBindingContextPredicate::parse(place).is_ok(), "{place}");
        }
    }
}

#[test]
fn no_shortcut_does_two_things() {
    let mut taken: BTreeMap<String, Box<dyn Action>> = BTreeMap::new();
    for Shortcut { key, action, .. } in shortcuts() {
        let other = taken.insert(key.clone(), action);
        let other = other.map(|other| other.name());
        assert_eq!(other, None, "{key} does that as well");
    }
}

#[test]
fn every_tool_is_found_by_what_it_is() {
    for kind in Kind::ALL {
        assert_eq!(Kind::of(&kind.tool()), Some(kind));
        assert!(!kind.title().is_empty() && !kind.icon().is_empty());
    }
}

/// The name and action of everything in a menu.
fn all_items(menu: &Bar) -> Vec<(String, Box<dyn Action>)> {
    let own = menu.items.iter().filter_map(|item| match item {
        MenuItem::Action { name, action, .. } => Some((name.to_string(), action.boxed_clone())),
        _ => None,
    });
    own.collect()
}

#[gpui_kit::test]
fn a_menu_tells_no_shortcut_that_is_a_letter(cx: &mut TestAppContext) {
    cx.update(|cx| {
        let bindings = bindings(cx);
        assert_eq!(bindings.len(), shortcuts().len());
        for menu in menus() {
            for (name, action) in all_items(&menu) {
                let own = bindings
                    .iter()
                    .find(|own| own.action().partial_eq(action.as_ref()));
                let Some(own) = own else { continue };
                let held = *own.keystrokes()[0].modifiers();
                assert!(
                    held.platform || held.control,
                    "“{name}” would take a letter away from texts"
                );
            }
        }
    });
}

#[test]
fn everything_the_hand_can_do_is_in_a_menu_once() {
    let menus = menus();
    let mut found: BTreeMap<String, usize> = BTreeMap::new();
    for menu in &menus {
        for (name, action) in all_items(menu) {
            let own = action.as_any();
            let act = own.downcast_ref::<Do>().map(|own| own.0);
            let act = act.or_else(|| own.downcast_ref::<DoFromMenu>().map(|own| own.0));
            if act.is_some() {
                *found.entry(name).or_default() += 1;
            }
        }
    }
    for act in Act::ALL {
        assert_eq!(found.get(act.title()), Some(&1), "{}", act.title());
    }
}
