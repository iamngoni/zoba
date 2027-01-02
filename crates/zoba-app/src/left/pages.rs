//
//  Zoba
//  pages.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! The pages of a design.

use gpui_kit::{
    AnyElement, AppContext as _, Context, Entity, EventEmitter, FontWeight,
    InteractiveElement as _, IntoElement, MouseButton, MouseDownEvent, ParentElement as _, Render,
    Role, SharedString, StatefulInteractiveElement as _, Styled as _, Subscription, Window,
    component::menu::PopupMenuItem, div, prelude::FluentBuilder as _, px,
};
use zoba_doc::EditError;
use zoba_file::{Id, JsonMap};

use crate::{
    board::Board,
    look::{Look, ROW, SIDE},
    ui::{
        floats::{Floats, Place, open_menu},
        known, press,
        typist::{self, Start, Typed, Typist},
    },
};

/// The keyboard should go back to the canvas.
pub struct Leave;

/// The pages of a design.
pub struct Pages {
    board: Option<Entity<Board>>,
    watch: Option<Subscription>,
    typist: Entity<Typist>,
    floats: Entity<Floats>,
    /// Whether somebody dragged the divider below the list to a chosen height.
    is_sized: bool,
    _heard: Subscription,
}

impl EventEmitter<Leave> for Pages {}

impl std::fmt::Debug for Pages {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Pages")
    }
}

impl Pages {
    /// Without a design yet.
    pub fn new(floats: Entity<Floats>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let typist = cx.new(|cx| Typist::new(window, cx));
        cx.observe(&typist, |_, _, cx| cx.notify()).detach();
        let heard = cx.subscribe_in(&typist, window, |pages, _, event, _, cx| match event {
            Typed::Done { id, words } => pages.name(id, words, cx),
            Typed::Over { .. } => cx.emit(Leave),
            Typed::Step { .. } | Typed::Next { .. } => {}
        });
        Self {
            board: None,
            watch: None,
            typist,
            floats,
            is_sized: false,
            _heard: heard,
        }
    }

    /// Whether the list fills a height that somebody dragged it to, or grows
    /// with its pages.
    pub fn set_sized(&mut self, is_sized: bool, cx: &mut Context<Self>) {
        if self.is_sized != is_sized {
            self.is_sized = is_sized;
            cx.notify();
        }
    }

    /// Shows the pages of another design, or none.
    pub fn show(&mut self, board: Option<Entity<Board>>, cx: &mut Context<Self>) {
        self.watch = board
            .as_ref()
            .map(|board| cx.observe(board, |_, _, cx| cx.notify()));
        self.board = board;
        cx.notify();
    }

    fn edit(
        &self,
        what: &str,
        cx: &mut Context<Self>,
        edit: impl FnOnce(&mut zoba_doc::Draft) -> Result<(), EditError>,
    ) {
        if let Some(board) = &self.board {
            board.update(cx, |board, cx| {
                board.with(cx, |hand| {
                    hand.edit(what, edit);
                });
            });
        }
    }

    fn name(&self, id: &str, name: &str, cx: &mut Context<Self>) {
        let (Ok(id), name) = (id.parse::<Id>(), name.trim().to_owned()) else {
            return;
        };
        if !name.is_empty() {
            self.edit("Renamed a page", cx, |draft| {
                let keys = JsonMap::from_iter([("name".to_owned(), name.into())]);
                draft.update_page(id, &keys)
            });
        }
    }

    fn begin(&self, id: Id, name: &str, window: &mut Window, cx: &mut Context<Self>) {
        let start = Start {
            id: id.as_str().to_owned().into(),
            words: name.to_owned().into(),
            ..Start::default()
        };
        self.typist
            .update(cx, |typist, cx| typist.begin(start, window, cx));
    }

    /// Adds an empty page and goes there.
    pub fn add(&self, cx: &mut Context<Self>) {
        let mut made = None;
        self.edit("Added a page", cx, |draft| {
            let count = draft.doc().pages().len();
            made = Some(draft.add_page(&format!("Page {}", count + 1), None));
            Ok(())
        });
        self.go(made, cx);
    }

    fn go(&self, to: Option<Id>, cx: &mut Context<Self>) {
        if let (Some(board), Some(page)) = (&self.board, to) {
            board.update(cx, |board, cx| board.turn_to(page, cx));
        }
    }

    fn copy(&self, id: Id, cx: &mut Context<Self>) {
        let mut made = None;
        self.edit("Copied a page", cx, |draft| {
            made = Some(draft.copy_page(id, None)?);
            Ok(())
        });
        self.go(made, cx);
    }

    fn open_menu(
        &self,
        (id, name): (Id, SharedString),
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(board) = &self.board else { return };
        let ids: Vec<Id> = board
            .read(cx)
            .doc()
            .pages()
            .iter()
            .map(|own| own.id)
            .collect();
        let at = ids.iter().position(|own| *own == id).unwrap_or_default();
        let count = ids.len();
        let pages = cx.entity();
        let place = Place::At(event.position);
        open_menu(
            &self.floats,
            "page",
            place,
            window,
            cx,
            move |menu, _, _| {
                let with = |work: fn(&Self, Id, usize, &mut Context<Self>)| {
                    let pages = pages.clone();
                    move |_: &gpui_kit::ClickEvent, _: &mut Window, cx: &mut gpui_kit::App| {
                        pages.update(cx, |pages, cx| work(pages, id, at, cx));
                    }
                };
                let own = pages.clone();
                menu.item(PopupMenuItem::new("Rename").on_click(move |_, window, cx| {
                    let (own, name) = (own.clone(), name.clone());
                    // The menu has to go first.
                    window.defer(cx, move |window, cx| {
                        own.update(cx, |pages, cx| pages.begin(id, &name, window, cx));
                    });
                }))
                .item(
                    PopupMenuItem::new("Duplicate")
                        .on_click(with(|own, id, _, cx| own.copy(id, cx))),
                )
                .separator()
                .item(
                    PopupMenuItem::new("Move up")
                        .disabled(at == 0)
                        .on_click(with(|own, id, at, cx| {
                            own.edit("Moved a page", cx, |draft| {
                                draft.move_page(id, at.saturating_sub(1))
                            });
                        })),
                )
                .item(
                    PopupMenuItem::new("Move down")
                        .disabled(at + 1 == count)
                        .on_click(with(|own, id, at, cx| {
                            own.edit("Moved a page", cx, |draft| draft.move_page(id, at + 1));
                        })),
                )
                .separator()
                .item(
                    PopupMenuItem::new("Delete")
                        .danger()
                        .disabled(count == 1)
                        .on_click(with(|own, id, _, cx| {
                            own.edit("Deleted a page", cx, |draft| {
                                draft.remove_page(id, zoba_doc::Users::Detach)
                            });
                        })),
                )
            },
        );
    }

    fn draw_page(
        &self,
        (id, name): (Id, SharedString),
        is_now: bool,
        look: &'static Look,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let label = SharedString::from("The page's name");
        let typed = typist::editor(&self.typist, id.as_str(), &label, cx);
        let (own, second) = ((id, name.clone()), name.clone());
        known(SharedString::from(format!("page/{id}")))
            .role(Role::ListBoxOption)
            .aria_label(name.clone())
            .aria_selected(is_now)
            .flex()
            .flex_none()
            .items_center()
            .h(px(ROW))
            .pl(px(SIDE))
            .pr(px(12.0))
            .text_color(if is_now { look.text } else { look.mute })
            .when(!is_now, |own| own.hover(move |own| own.bg(look.raise)))
            .child(match typed {
                Some(typed) => typed,
                None => div().truncate().child(name).into_any_element(),
            })
            .on_click(
                cx.listener(move |pages, event: &gpui_kit::ClickEvent, window, cx| {
                    if event.click_count() > 1 {
                        pages.begin(id, &second, window, cx);
                    } else if !pages.typist.read(cx).is_in(id.as_str()) {
                        pages.go(Some(id), cx);
                    }
                }),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |pages, event, window, cx| {
                    pages.open_menu(own.clone(), event, window, cx);
                }),
            )
            .into_any_element()
    }
}

impl Render for Pages {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = Look::of(cx);
        let (all, now) = self.board.as_ref().map_or_default(|board| {
            let board = board.read(cx);
            let pages = board.doc().pages().iter();
            let all: Vec<_> = pages
                .map(|page| (page.id, SharedString::from(page.name.to_string())))
                .collect();
            (all, Some(board.hand().page()))
        });
        let rows: Vec<_> = all
            .into_iter()
            .map(|page| {
                let is_now = now == Some(page.0);
                self.draw_page(page, is_now, look, cx)
            })
            .collect();
        let is_sized = self.is_sized;
        div()
            .flex()
            .flex_col()
            .map(|own| {
                if is_sized {
                    own.flex_1().min_h_0()
                } else {
                    own.flex_none()
                }
            })
            .pb(px(10.0))
            .child(
                div()
                    .flex()
                    .flex_none()
                    .justify_between()
                    .px(px(SIDE))
                    .pt(px(SIDE))
                    .pb(px(8.0))
                    .child(div().font_weight(FontWeight::SEMIBOLD).child("Pages"))
                    .child(
                        press::word("add/page", "Add", cx)
                            .aria_label("Add a page")
                            .on_click(cx.listener(|pages, _, _, cx| pages.add(cx))),
                    ),
            )
            .child(
                div()
                    .id("pages")
                    .role(Role::ListBox)
                    .flex()
                    .flex_col()
                    .map(|own| {
                        if is_sized {
                            own.flex_1().min_h_0()
                        } else {
                            own.max_h(px(ROW * 7.5))
                        }
                    })
                    .overflow_y_scroll()
                    .children(rows),
            )
    }
}

#[cfg(test)]
#[path = "pages_tests.rs"]
mod tests;
