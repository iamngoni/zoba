//
//  Zoba
//  commands.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Everything in the menus, the way the palette lists it. It is read from the
//! menus themselves, so that the two always have the same in them.

use gpui_kit::{Action, MenuItem};
use zoba_hand::{Act, Hand, Menu};

use super::{Does, Entry};
use crate::{
    board::Board,
    keys::{self, Do, DoFromMenu, Kind, Take, TakeFromMenu, key_of, shown},
    menus::icon_of,
};

/// What has to be there before something can be done.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Needs {
    Nothing,
    /// A design.
    Design,
    /// Something that is selected.
    Layers,
}

/// What an action does with the hand, when it is one of those.
fn act_of(action: &dyn Action) -> Option<Act> {
    let any = action.as_any();
    let from_menu = any.downcast_ref::<DoFromMenu>().map(|own| own.0);
    from_menu.or_else(|| any.downcast_ref::<Do>().map(|own| own.0))
}

/// The tool it takes, when it is one of those.
fn kind_of(action: &dyn Action) -> Option<Kind> {
    let any = action.as_any();
    let from_menu = any.downcast_ref::<TakeFromMenu>().map(|own| own.0);
    from_menu.or_else(|| any.downcast_ref::<Take>().map(|own| own.0))
}

/// By what an action is remembered.
pub(super) fn name_of(action: &dyn Action) -> String {
    if let Some(act) = act_of(action) {
        return format!("{act:?}");
    }
    if let Some(kind) = kind_of(action) {
        return format!("{kind:?}");
    }
    action.name().trim_start_matches("zoba::").to_owned()
}

/// What isn't about layers: its icon, other words for it, and what it needs.
/// There is nothing to say about what the palette leaves to the Mac.
pub(super) fn about(name: &str) -> Option<(&'static str, &'static str, Needs)> {
    let own = match name {
        "Settings" => (
            "settings",
            "preferences options look dark light agents connect",
            Needs::Nothing,
        ),
        "CheckForUpdates" => (
            "circle-arrow-up",
            "update upgrade newer version new release",
            Needs::Nothing,
        ),
        "WhatsNew" => (
            "sparkles",
            "changelog changes release notes version update",
            Needs::Nothing,
        ),
        "NewDesign" => ("file-plus", "create file document blank", Needs::Nothing),
        "OpenDesign" => ("folder-open", "file design", Needs::Nothing),
        "Import" => ("file-input", "pencil pen.dev convert", Needs::Nothing),
        "ImportPage" => (
            "globe",
            "website site url address html browser convert layers",
            Needs::Nothing,
        ),
        "PlacePicture" => (
            "image-plus",
            "image photo drawing svg insert add",
            Needs::Nothing,
        ),
        "Export" => (
            "download",
            "save as png jpeg svg pdf html css code picture prototype clickable share",
            Needs::Design,
        ),
        "Save" => ("save", "write file", Needs::Design),
        "CopyDesign" => ("copy-plus", "duplicate save as file", Needs::Design),
        "MoveDesign" => ("folder-input", "file name folder", Needs::Design),
        "ShowFile" => ("folder-search", "reveal file folder", Needs::Design),
        "History" => ("clock", "versions changes restore go back", Needs::Design),
        "CloseDesign" => ("x", "tab file", Needs::Design),
        "Undo" => ("undo-2", "take back revert", Needs::Design),
        "Redo" => ("redo-2", "again", Needs::Design),
        "Cut" => ("scissors", "clipboard", Needs::Layers),
        "Copy" => ("copy", "clipboard", Needs::Layers),
        "Paste" => ("clipboard-paste", "insert clipboard", Needs::Design),
        "PasteOver" => ("clipboard-paste", "same place clipboard", Needs::Design),
        "PasteInstead" => ("replace", "swap replace clipboard", Needs::Layers),
        "CopyLook" => ("paintbrush", "style properties format", Needs::Layers),
        "PasteLook" => ("paint-roller", "style properties format", Needs::Layers),
        "CopyPicture" => ("image", "png clipboard image", Needs::Layers),
        "CopyStyles" => (
            "braces",
            "code style sheet properties clipboard",
            Needs::Layers,
        ),
        "CopyDrawing" => ("spline", "code vector clipboard", Needs::Layers),
        "CopyReference" => ("at-sign", "path id prompt mention link", Needs::Layers),
        "Rename" => ("text-cursor-input", "name layer", Needs::Layers),
        "Icons" => (
            "star",
            "symbols lucide phosphor feather material",
            Needs::Design,
        ),
        "Components" | "ComponentsFromMenu" => ("component", "parts library insert", Needs::Design),
        "Variables" => (
            "swatch-book",
            "tokens colours colors themes table",
            Needs::Design,
        ),
        "FindLayer" => ("layers", "search", Needs::Design),
        "Play" => (
            "play",
            "present presentation prototype preview slides slideshow full screen",
            Needs::Design,
        ),
        "Panels" => ("panel-left", "sidebar full screen canvas", Needs::Design),
        "Home" => (
            "house",
            "start screen recent designs files agents",
            Needs::Design,
        ),
        "NextTab" => ("arrow-right", "tab file", Needs::Design),
        "PreviousTab" => ("arrow-left", "tab file previous", Needs::Design),
        _ => return None,
    };
    Some(own)
}

/// Something in a menu, or `None` when the palette doesn't have it.
fn entry(title: &str, action: Box<dyn Action>, hand: Option<&Hand>) -> Option<Entry> {
    let plain = |title: &str, words: &str, icon, key: Option<String>, can, action| Entry {
        // What asks for more has dots in a menu.
        title: title.trim_end_matches('…').to_owned().into(),
        words: words.to_owned().into(),
        icon,
        is_reuse: false,
        note: "".into(),
        key,
        can,
        is_for_layers: false,
        does: Does::Act(action),
    };
    if let Some(act) = act_of(&*action) {
        let title = hand.map_or(act.title(), |hand| hand.title(act));
        let key = act.keys().first().map(|key| shown(key));
        let can = hand.is_some_and(|hand| hand.can(act));
        let own = plain(title, act.words(), icon_of(act), key, can, action);
        return Some(Entry {
            is_for_layers: !matches!(act.menu(), Menu::Select | Menu::View),
            ..own
        });
    }
    if let Some(kind) = kind_of(&*action) {
        let key = kind.key().map(shown);
        let can = hand.is_some();
        return Some(plain(title, "tool draw", kind.icon(), key, can, action));
    }
    let (icon, words, needs) = about(&name_of(&*action))?;
    let can = match needs {
        Needs::Nothing => true,
        Needs::Design => hand.is_some(),
        Needs::Layers => hand.is_some_and(|hand| !hand.picked().is_empty()),
    };
    let key = key_of(&*action);
    Some(Entry {
        is_for_layers: needs == Needs::Layers,
        ..plain(title, words, icon, key, can, action)
    })
}

/// All of it, in the order of the menus.
pub(super) fn all(board: Option<&Board>) -> Vec<Entry> {
    let hand = board.map(Board::hand);
    let items = keys::menus().into_iter().flat_map(|bar| bar.items);
    let entries = items.filter_map(|item| match item {
        MenuItem::Action { name, action, .. } => entry(&name, action, hand),
        _ => None,
    });
    entries.collect()
}
