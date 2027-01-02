//
//  Zoba
//  ui.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! The small things the window is made of.

pub mod ask;
pub mod face;
pub mod floats;
pub mod follow;
pub mod icon;
pub mod press;
pub mod seek;
pub mod split;
pub mod swatch;
pub mod tip;
pub mod typist;

use std::{cell::Cell, rc::Rc};

use gpui_kit::{
    Bounds, Div, ElementId, InteractiveElement as _, ParentElement as _, Pixels, Point, Stateful,
    Styled as _, Window,
    base::{ObservedElement, TestSupportExt as _},
    canvas,
    component::window_paddings,
    div, point,
};

pub use self::icon::icon;

/// Lets the keys work that mean something of their own in fields.
pub fn init(cx: &mut gpui_kit::App) {
    typist::init(cx);
    seek::init(cx);
    crate::thread::init(cx);
    crate::history::init(cx);
    crate::exporter::init(cx);
    crate::canvas::player::init(cx);
    crate::importer::init(cx);
}

/// Something with a name, by which tests find it.
pub type Known = ObservedElement<Stateful<Div>>;

/// An element with a name.
pub fn known(id: impl Into<ElementId>) -> Known {
    div().id(id).test_support()
}

/// Where something is in the window, once it has been drawn.
#[derive(Clone, Debug, Default)]
pub struct Spot(Rc<Cell<Bounds<Pixels>>>);

impl Spot {
    /// Where it is.
    #[must_use]
    pub fn bounds(&self) -> Bounds<Pixels> {
        self.0.get()
    }

    /// Goes into what it is about, which has to be `relative`.
    #[must_use]
    pub fn mark(&self) -> impl gpui_kit::IntoElement + use<> {
        let own = self.0.clone();
        canvas(move |bounds, _, _| own.set(bounds), |_, (), _, _| {})
            .absolute()
            .inset_0()
    }
}

/// Where Zoba is in its window. On Linux a window has its own shadow around that,
/// and everywhere else there is nothing.
#[must_use]
pub fn frame(window: &Window) -> Bounds<Pixels> {
    let around = window_paddings(window);
    let whole = Bounds::new(Point::default(), window.viewport_size());
    Bounds::from_corners(
        whole.origin + point(around.left, around.top),
        whole.bottom_right() - point(around.right, around.bottom),
    )
}

/// A thin line across.
pub fn rule(cx: &gpui_kit::App) -> Div {
    let look = crate::look::Look::of(cx);
    div().h(gpui_kit::px(1.0)).flex_none().bg(look.line)
}

/// Takes the room that is left.
#[must_use]
pub fn rest() -> Div {
    div().flex_1().children(None::<Div>)
}
