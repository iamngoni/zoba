//
//  Zoba
//  menus.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What a click with the right button offers.

use gpui_kit::component::menu::PopupMenu;
use zoba_hand::{Act, Hand};

use crate::keys::{
    Copy, CopyLook, CopyPicture, CopyReference, Cut, Do, Export, Paste, PasteInstead, PasteLook,
    Rename,
};

/// Something in a menu, or a line between two parts of it.
enum Item {
    Act(Act),
    Line,
}

use Item::{Act as Own, Line};

/// What concerns layers, in the order one looks for it. Only what is possible
/// is there.
const LAYERS: &[Item] = &[
    Own(Act::Duplicate),
    Own(Act::Remove),
    Line,
    Own(Act::Group),
    Own(Act::Ungroup),
    Own(Act::Frame),
    Own(Act::LayOut),
    Own(Act::LayFree),
    Line,
    Own(Act::Front),
    Own(Act::Forward),
    Own(Act::Backward),
    Own(Act::Back),
    Line,
    Own(Act::MakeComponent),
    Own(Act::MakeVariants),
    Own(Act::AddVariant),
    Own(Act::GoToComponent),
    Own(Act::Reset),
    Own(Act::Detach),
    Line,
    Own(Act::Union),
    Own(Act::Subtract),
    Own(Act::Intersect),
    Own(Act::Exclude),
    Own(Act::Flatten),
    Own(Act::OutlineBorder),
    Own(Act::Mask),
    Own(Act::Crop),
    Line,
    Own(Act::FlipAcross),
    Own(Act::FlipDown),
    Own(Act::Hide),
    Own(Act::Lock),
];

/// What concerns the page, when nothing is selected.
const PAGE: &[Item] = &[
    Own(Act::SelectAll),
    Line,
    Own(Act::ShowAll),
    Own(Act::Rulers),
    Own(Act::Guides),
    Own(Act::UnitLines),
    Own(Act::Comments),
    Own(Act::NoGuides),
];

/// What can be done with what a hand has selected.
#[must_use]
pub fn layers(menu: PopupMenu, hand: &Hand) -> PopupMenu {
    let has_any = !hand.picked().is_empty();
    let mut menu = menu.max_h(gpui_kit::px(720.0));
    if has_any {
        menu = menu
            .menu("Cut", Box::new(Cut))
            .menu("Copy", Box::new(Copy))
            .menu("Paste", Box::new(Paste))
            .menu("Paste in its place", Box::new(PasteInstead))
            .menu("Copy look", Box::new(CopyLook))
            .menu("Paste look", Box::new(PasteLook))
            .menu("Copy as a picture", Box::new(CopyPicture))
            .menu("Copy a reference for an agent", Box::new(CopyReference))
            .separator();
    } else {
        menu = menu.menu("Paste", Box::new(Paste)).separator();
    }
    let mut is_after_line = true;
    for item in if has_any { LAYERS } else { PAGE } {
        match item {
            Line if !is_after_line => {
                menu = menu.separator();
                is_after_line = true;
            }
            Own(act) if hand.can(*act) => {
                menu = menu.menu(hand.title(*act), Box::new(Do(*act)));
                is_after_line = false;
            }
            Line | Own(_) => {}
        }
    }
    if has_any {
        if !is_after_line {
            menu = menu.separator();
        }
        menu = menu
            .menu("Rename", Box::new(Rename))
            .menu("Export…", Box::new(Export));
    }
    menu
}
