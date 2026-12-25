//
//  Zoba
//  mac.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What is beside the tabs on a Mac. A Mac has its own
//! buttons there, and its menus at the top of the screen.

use gpui_kit::{
    AnyElement, App, Entity, IntoElement as _, ParentElement as _, Styled as _, Window, div,
};

use crate::ui::floats::Floats;

/// What comes before the first tab.
pub(super) const fn before(_: &Entity<Floats>, _: &App) -> Option<AnyElement> {
    None
}

/// What comes after the last one: a sign at the end, if there is one.
pub(super) fn after(sign: Option<AnyElement>, _: &Window, _: &App) -> Option<AnyElement> {
    let own = |sign| div().flex().flex_1().justify_end().child(sign);
    sign.map(|sign| own(sign).into_any_element())
}
