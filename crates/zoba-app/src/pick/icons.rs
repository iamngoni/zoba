//
//  Zoba
//  icons.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! All the icons there are.

use std::{rc::Rc, sync::Arc};

use gpui_kit::{
    AnyElement, App, AppContext as _, Context, Entity, EventEmitter, FocusHandle, Focusable,
    InteractiveElement as _, IntoElement, ParentElement as _, Render, Role, SharedString,
    StatefulInteractiveElement as _, Styled as _, Subscription, Window, div,
    prelude::FluentBuilder as _, px, uniform_list,
};
use serde_json::json;
use zoba_draw::{Fonts, IconName, find_icons, icon_font, icon_svg};
use zoba_file::Pack;
use zoba_hand::Ready;

use super::{Carried, Face, Picked};
use crate::{
    assets::{Arrived, path_of},
    look::Look,
    ui::{
        floats::{Floating, Leave},
        icon::icon_at,
        known, press,
        seek::{Seek, Sought},
        tip::tip,
    },
};

/// How many are side by side.
const ACROSS: usize = 8;
/// How large the place of each is.
const CELL: f32 = 38.0;
/// How much of the list is seen.
const TALL: f32 = 322.0;
/// The space around the list.
const SIDE: f32 = 10.0;

/// The collections, and all of them together.
const PACKS: [(&str, Option<Pack>); 5] = [
    ("All", None),
    ("Lucide", Some(Pack::Lucide)),
    ("Phosphor", Some(Pack::Phosphor)),
    ("Feather", Some(Pack::Feather)),
    ("Material", Some(Pack::MaterialRounded)),
];

/// The list of icons.
pub struct Icons {
    seek: Entity<Seek>,
    pack: Option<Pack>,
    found: Rc<[IconName]>,
    fonts: Fonts,
    /// Whether Material's can be drawn. They are in a font, which has to be
    /// fetched the first time.
    has_material: bool,
    _watches: [Subscription; 3],
}

impl EventEmitter<Leave> for Icons {}

impl Floating for Icons {}
impl EventEmitter<Picked> for Icons {}

impl std::fmt::Debug for Icons {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Icons")
            .field("found", &self.found.len())
            .finish_non_exhaustive()
    }
}

impl Focusable for Icons {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.seek.focus_handle(cx)
    }
}

/// An icon as a layer.
fn ready(icon: IconName) -> Arc<Ready> {
    let layer = json!({"type": "icon", "pack": icon.pack.word(), "icon": icon.name});
    let layer = layer.as_object().cloned().unwrap_or_default();
    Arc::new(Ready::new(icon.name, layer, (24.0, 24.0)))
}

impl Icons {
    /// The list, with all of them.
    pub fn new(fonts: Fonts, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let seek = cx.new(|cx| Seek::new("Find an icon", ACROSS, window, cx));
        let watches = [
            cx.subscribe(&seek, |icons, _, sought: &Sought, cx| match sought {
                Sought::Words(_) => icons.look_up(cx),
                Sought::Taken(at) => icons.pick(*at, true, cx),
                Sought::Gone => cx.emit(Leave),
            }),
            cx.observe(&seek, |_, _, cx| cx.notify()),
            cx.observe_global::<Arrived>(|icons, cx| {
                if !icons.has_material {
                    icons.look_up(cx);
                }
            }),
        ];
        let mut own = Self {
            seek,
            pack: None,
            found: Rc::new([]),
            fonts,
            has_material: false,
            _watches: watches,
        };
        own.look_up(cx);
        own
    }

    fn look_up(&mut self, cx: &mut Context<Self>) {
        let words = self.seek.read(cx).words(cx);
        // Asking for one has the font fetched.
        let one = icon_svg(Pack::MaterialRounded, "home", 400.0, &self.fonts);
        self.has_material = one.is_some();
        let mut found = find_icons(&words, self.pack, usize::MAX);
        if !self.has_material {
            found.retain(|icon| icon.pack != Pack::MaterialRounded);
        }
        self.found = found.into();
        let count = self.found.len();
        self.seek.update(cx, |seek, cx| seek.found(count, cx));
        cx.notify();
    }

    fn pick(&self, at: usize, is_put: bool, cx: &mut Context<Self>) {
        if let Some(icon) = self.found.get(at) {
            let ready = ready(*icon);
            cx.emit(Picked { ready, is_put });
            cx.emit(Leave);
        }
    }

    /// What there is to say when nothing can be shown.
    fn nothing(&self) -> &'static str {
        if self.pack != Some(Pack::MaterialRounded) || self.has_material {
            "No icon is called that. Try what it stands for."
        } else if self.fonts.is_coming(icon_font(Pack::MaterialRounded)) {
            "Material's icons are on their way. They are fetched the first time."
        } else if cfg!(target_os = "macos") {
            "Material's icons have to be fetched the first time, and that didn't work. Is this \
             Mac online?"
        } else {
            "Material's icons have to be fetched the first time, and that didn't work. Is this \
             computer online?"
        }
    }

    fn draw_row(&self, row: usize, look: &'static Look, cx: &mut Context<Self>) -> AnyElement {
        let at = self.seek.read(cx).at();
        let first = row * ACROSS;
        let own = self.found.iter().enumerate().skip(first).take(ACROSS);
        let cells: Vec<_> = own
            .map(|(ix, icon)| Self::draw_icon(ix, *icon, ix == at, look, cx))
            .collect();
        div().flex().px(px(SIDE)).children(cells).into_any_element()
    }

    fn draw_icon(
        ix: usize,
        icon: IconName,
        is_at: bool,
        look: &'static Look,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let path = path_of(icon.pack, icon.name);
        let carried = Carried {
            ready: ready(icon),
            face: Face::Icon(path.clone()),
        };
        known(("icon", ix))
            .role(Role::GridCell)
            .aria_label(icon.name)
            .aria_selected(is_at)
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(px(CELL))
            .rounded(px(8.0))
            .text_color(look.text)
            .when(is_at, |own| own.bg(look.row))
            .hover(move |own| own.bg(look.raise))
            .tooltip(tip(icon.name, None))
            .child(icon_at(path, 20.0))
            .on_click(cx.listener(move |icons, _, _, cx| icons.pick(ix, false, cx)))
            .on_drag(carried, |own, _, _, cx| own.ghost(cx))
            .into_any_element()
    }
}

impl Render for Icons {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = Look::of(cx);
        let packs = PACKS.map(|(title, pack)| {
            let id = SharedString::from(format!("pack/{title}"));
            press::choice(id, title, self.pack == pack, look).on_click(cx.listener(
                move |icons, _, _, cx| {
                    icons.pack = pack;
                    icons.look_up(cx);
                },
            ))
        });
        let rows = self.found.len().div_ceil(ACROSS);
        let list = uniform_list(
            "icons",
            rows,
            cx.processor(move |icons, range: std::ops::Range<usize>, _, cx| {
                range.map(|row| icons.draw_row(row, look, cx)).collect()
            }),
        )
        .track_scroll(self.seek.read(cx).scroll())
        .h(px(TALL));
        #[expect(clippy::cast_precision_loss, reason = "there are eight")]
        let wide = ACROSS as f32 * CELL + SIDE * 2.0;
        div()
            .flex()
            .flex_col()
            .w(px(wide + 2.0))
            .child(self.seek.clone())
            .child(crate::ui::rule(cx))
            .child(
                div()
                    .flex()
                    .gap(px(2.0))
                    .px(px(SIDE))
                    .py(px(8.0))
                    .children(packs),
            )
            .map(|own| {
                if rows == 0 {
                    own.child(
                        div()
                            .h(px(TALL))
                            .px(px(SIDE + 8.0))
                            .text_color(look.mute)
                            .child(self.nothing()),
                    )
                } else {
                    own.child(list).child(div().h(px(8.0)))
                }
            })
    }
}
