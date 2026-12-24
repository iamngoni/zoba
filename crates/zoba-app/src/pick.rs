//
//  Zoba
//  pick.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Where icons and components are picked from, to put them on the page.

mod icons;
mod parts;

use std::sync::Arc;

use gpui_kit::{
    AppContext as _, Context, IntoElement, ParentElement as _, Render, RenderImage, SharedString,
    Styled as _, Window, div, img, px,
};
use zoba_hand::Ready;

pub use self::{icons::Icons, parts::Parts};
use crate::{look::Look, ui::icon::icon_at};

/// Something somebody has picked.
#[derive(Clone, Debug, PartialEq)]
pub struct Picked {
    /// What it is.
    pub ready: Arc<Ready>,
    /// Whether it goes on the page at once. Otherwise the next click on the
    /// page says where.
    pub is_put: bool,
}

/// What something looks like while it is dragged.
#[derive(Clone)]
enum Face {
    /// An icon, by where it is.
    Icon(SharedString),
    /// A picture, and how large it is shown.
    Picture(Arc<RenderImage>, (f32, f32)),
}

/// Something that is dragged from a list to the page.
#[derive(Clone)]
pub struct Carried {
    /// What it is.
    pub ready: Arc<Ready>,
    face: Face,
}

impl std::fmt::Debug for Carried {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("Carried").field(&self.ready.name).finish()
    }
}

/// What is seen under the pointer meanwhile.
struct Ghost(Face);

impl Carried {
    fn ghost(&self, cx: &mut gpui_kit::App) -> gpui_kit::Entity<Ghost> {
        let face = self.face.clone();
        cx.new(|_| Ghost(face))
    }
}

impl Render for Ghost {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = Look::of(cx);
        let own = div().text_color(look.text).opacity(0.85);
        match &self.0 {
            Face::Icon(path) => own.child(icon_at(path.clone(), 24.0)),
            Face::Picture(picture, (w, h)) => {
                own.child(img(Arc::clone(picture)).w(px(*w)).h(px(*h)))
            }
        }
    }
}
