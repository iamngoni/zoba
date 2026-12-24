//
//  Zoba
//  parts.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! The components of a design, and of the libraries it uses.

use std::{path::PathBuf, sync::Arc};

use futures::{StreamExt as _, channel::mpsc::unbounded};
use gpui_kit::{
    AnyElement, App, AppContext as _, Context, Entity, EventEmitter, FocusHandle, Focusable,
    InteractiveElement as _, IntoElement, ParentElement as _, Render, RenderImage, Role,
    SharedString, StatefulInteractiveElement as _, Styled as _, Subscription, Window, div, img,
    prelude::FluentBuilder as _, px, uniform_list,
};
use serde_json::json;
use zoba_doc::Document;
use zoba_draw::Look as Drawing;
use zoba_file::{Layer, Path, Ref, absolute};
use zoba_hand::{Act, Ready, name_of};
use zoba_panel::search::Wanted;
use zoba_view::{Behind, Subject, View, Views, Wish};

use super::{Carried, Face, Picked};
use crate::{
    board::Board,
    keys::shown,
    look::{Look, SMALL, paint},
    picture::from_image,
    ui::{
        floats::{Floating, Leave},
        known,
        seek::{Seek, Sought},
    },
};

/// How many are side by side.
const ACROSS: usize = 2;
/// How large the picture of each can be.
const PICTURE: (f32, f32) = (150.0, 92.0);
/// How tall a row is.
const ROW: f32 = 134.0;
/// How many rows are seen at once.
const ROWS: usize = 3;
const SIDE: f32 = 12.0;

/// A component that can be picked.
struct Part {
    name: SharedString,
    /// The library it is from.
    from: Option<SharedString>,
    /// How a layer refers to it.
    of: String,
    path: Path,
    view: Arc<View>,
    folder: Option<PathBuf>,
}

/// What is known of a component once it has been drawn.
struct Seen {
    image: Arc<RenderImage>,
    /// How large that is shown.
    shown: (f32, f32),
    /// How large the component is.
    size: (f64, f64),
}

/// The list of components.
pub struct Parts {
    seek: Entity<Seek>,
    all: Arc<[Part]>,
    pictures: Vec<Option<Seen>>,
    /// Those that suit what somebody looks for.
    found: Vec<usize>,
    _watches: [Subscription; 2],
}

impl EventEmitter<Leave> for Parts {}

impl Floating for Parts {}
impl EventEmitter<Picked> for Parts {}

impl std::fmt::Debug for Parts {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Parts")
            .field("parts", &self.all.len())
            .field("found", &self.found)
            .finish_non_exhaustive()
    }
}

impl Focusable for Parts {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.seek.focus_handle(cx)
    }
}

impl Part {
    fn new(
        doc: &Document,
        layer: &Layer,
        from: Option<&str>,
        view: &Arc<View>,
        folder: Option<PathBuf>,
    ) -> Self {
        // Of a set, a new use shows the first of its variants.
        let shown = doc.shown_by(&Ref::from(layer.id), None);
        let of = match from {
            Some(library) => format!("{library}:{}", layer.id),
            None => layer.id.to_string(),
        };
        Self {
            name: name_of(doc, layer).into(),
            from: from.map(|from| SharedString::from(from.to_owned())),
            of,
            path: shown.map_or(layer.id, |own| own.layer.id).into(),
            view: Arc::clone(view),
            folder,
        }
    }

    /// How large it is. It is laid out for that, if nobody has done so yet.
    fn size(&self) -> (f64, f64) {
        let laid = self.view.holder(&self.path);
        let own = laid.as_ref().and_then(|laid| laid.find(&self.path));
        own.map_or((100.0, 100.0), |own| (own.node.rect.w, own.node.rect.h))
    }

    fn ready(&self, size: (f64, f64)) -> Arc<Ready> {
        let layer = json!({"type": "use", "of": self.of});
        let layer = layer.as_object().cloned().unwrap_or_default();
        Arc::new(Ready::new(&self.name, layer, size))
    }

    fn picture(&self) -> Option<Seen> {
        let size = self.size();
        let (w, h) = size;
        let (most_w, most_h) = (f64::from(PICTURE.0) - 16.0, f64::from(PICTURE.1) - 16.0);
        let share = (most_w / w.max(1.0)).min(most_h / h.max(1.0)).min(1.0);
        #[expect(clippy::cast_possible_truncation, reason = "it is between 0 and 2")]
        let wish = Wish {
            scale: Some(2.0 * share as f32),
            most: 640,
            behind: Behind::Nothing,
            margin: 0.0,
            with_shadows: true,
        };
        let look = Drawing {
            folder: self.folder.as_deref(),
            ..Drawing::default()
        };
        let subject = Subject::Alone(vec![self.path.clone()]);
        let taken = self.view.picture(&subject, &wish, &look).ok()?;
        #[expect(
            clippy::cast_possible_truncation,
            reason = "it is about the size of a card"
        )]
        let shown = ((taken.area.w * share) as f32, (taken.area.h * share) as f32);
        Some(Seen {
            image: from_image(&taken.image)?,
            shown,
            size,
        })
    }
}

/// All components of a design and its libraries.
fn parts_of(board: &Board) -> Vec<Part> {
    let (doc, view, folder) = (board.doc(), board.hand().view(), board.folder());
    let own = doc.components().into_iter();
    let mut all: Vec<Part> = own
        .map(|layer| Part::new(doc, layer, None, view, folder.clone()))
        .collect();
    for (name, linked) in doc.linked() {
        let view = Views::new(board.desk().studio()).of(linked);
        let library = doc.libraries().iter().find(|own| own.name == *name);
        let file = folder.as_deref().zip(library);
        let file = file.map(|(folder, own)| absolute(folder, &own.file));
        let folder = file.and_then(|file| file.parent().map(PathBuf::from));
        let own = linked.components().into_iter();
        all.extend(own.map(|layer| Part::new(linked, layer, Some(name), &view, folder.clone())));
    }
    all
}

impl Parts {
    /// The list, for a design.
    pub fn new(board: &Entity<Board>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let seek = cx.new(|cx| Seek::new("Find a component", ACROSS, window, cx));
        let watches = [
            cx.subscribe(&seek, |own, _, sought: &Sought, cx| match sought {
                Sought::Words(_) => own.look_up(cx),
                Sought::Taken(at) => own.pick(*at, true, cx),
                Sought::Gone => cx.emit(Leave),
            }),
            cx.observe(&seek, |_, _, cx| cx.notify()),
        ];
        let parts: Arc<[Part]> = parts_of(board.read(cx)).into();
        let mut own = Self {
            seek,
            pictures: parts.iter().map(|_| None).collect(),
            all: Arc::clone(&parts),
            found: Vec::new(),
            _watches: watches,
        };
        own.look_up(cx);
        // They turn up one after the other, and stop when nobody looks any
        // more.
        let (tell, mut told) = unbounded();
        cx.background_spawn(async move {
            for (at, part) in parts.iter().enumerate() {
                if tell.unbounded_send((at, part.picture())).is_err() {
                    return;
                }
            }
        })
        .detach();
        cx.spawn(async move |own, cx| {
            while let Some((at, picture)) = told.next().await {
                let put = own.update(cx, |own: &mut Self, cx| {
                    own.pictures[at] = picture;
                    cx.notify();
                });
                if put.is_err() {
                    return;
                }
            }
        })
        .detach();
        own
    }

    fn look_up(&mut self, cx: &mut Context<Self>) {
        let words = self.seek.read(cx).words(cx);
        let wanted = Wanted::new(&words);
        let fits = |part: &Part| {
            let from = part.from.as_deref().unwrap_or_default();
            wanted.fit(&part.name, from)
        };
        let all = self.all.iter().enumerate();
        let mut found: Vec<_> = all
            .filter_map(|(at, part)| Some((fits(part)?.score, at)))
            .collect();
        if !words.is_empty() {
            found.sort_by_key(|(points, _)| std::cmp::Reverse(*points));
        }
        self.found = found.into_iter().map(|(_, at)| at).collect();
        let count = self.found.len();
        self.seek.update(cx, |seek, cx| seek.found(count, cx));
        cx.notify();
    }

    fn pick(&self, at: usize, is_put: bool, cx: &mut Context<Self>) {
        let Some(at) = self.found.get(at).copied() else {
            return;
        };
        let (part, seen) = (self.all.get(at), self.pictures.get(at));
        if let Some(part) = part {
            let seen = seen.and_then(Option::as_ref);
            let size = seen.map_or_else(|| part.size(), |own| own.size);
            let ready = part.ready(size);
            cx.emit(Picked { ready, is_put });
            cx.emit(Leave);
        }
    }

    fn draw_row(&self, row: usize, look: &'static Look, cx: &mut Context<Self>) -> AnyElement {
        let first = row * ACROSS;
        let own = (first..self.found.len()).take(ACROSS);
        let cards: Vec<_> = own.map(|ix| self.draw_card(ix, look, cx)).collect();
        div()
            .flex()
            .gap(px(8.0))
            .px(px(SIDE))
            .h(px(ROW))
            .children(cards)
            .into_any_element()
    }

    fn draw_card(&self, ix: usize, look: &'static Look, cx: &mut Context<Self>) -> AnyElement {
        let is_at = self.seek.read(cx).at() == ix;
        let at = self.found[ix];
        let (part, seen) = (&self.all[at], self.pictures[at].as_ref());
        let paper = div()
            .flex()
            .items_center()
            .justify_center()
            .w(px(PICTURE.0))
            .h(px(PICTURE.1))
            .rounded(px(8.0))
            .overflow_hidden()
            .bg(paint(look.canvas))
            .border_1()
            .border_color(if is_at { look.reuse } else { look.line })
            .children(seen.map(|own| {
                img(Arc::clone(&own.image))
                    .w(px(own.shown.0))
                    .h(px(own.shown.1))
            }));
        let from = part.from.clone().map(|from| {
            div()
                .flex_none()
                .text_size(px(SMALL))
                .text_color(look.faint)
                .child(from)
        });
        let name = part.name.clone();
        let carried = seen.map(|own| Carried {
            ready: part.ready(own.size),
            face: Face::Picture(Arc::clone(&own.image), own.shown),
        });
        known(("part", ix))
            .role(Role::GridCell)
            .aria_label(name.clone())
            .aria_selected(is_at)
            .flex()
            .flex_col()
            .gap(px(5.0))
            .hover(|own| own.opacity(0.9))
            .child(paper)
            .child(
                div()
                    .flex()
                    .gap(px(6.0))
                    .w(px(PICTURE.0))
                    .px(px(2.0))
                    .child(div().flex_1().min_w_0().truncate().child(name))
                    .children(from),
            )
            .on_click(cx.listener(move |own, _, _, cx| own.pick(ix, false, cx)))
            .when_some(carried, |own, carried| {
                own.on_drag(carried, |own, _, _, cx| own.ghost(cx))
            })
            .into_any_element()
    }

    /// What there is to say when nothing can be shown.
    fn nothing(&self) -> String {
        if !self.all.is_empty() {
            return "No component is called that.".to_owned();
        }
        let key = Act::MakeComponent.keys().first().map(|key| shown(key));
        let key = key.map_or_default(|key| format!(" and press {key}"));
        format!("There are no components yet. To make one, select a layer{key}.")
    }
}

impl Render for Parts {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = Look::of(cx);
        let rows = self.found.len().div_ceil(ACROSS);
        #[expect(clippy::cast_precision_loss, reason = "there are a few of them")]
        let high = rows.min(ROWS) as f32 * ROW;
        let list = uniform_list(
            "parts",
            rows,
            cx.processor(move |own, range: std::ops::Range<usize>, _, cx| {
                range.map(|row| own.draw_row(row, look, cx)).collect()
            }),
        )
        .track_scroll(self.seek.read(cx).scroll())
        .h(px(high));
        div()
            .flex()
            .flex_col()
            .w(px(PICTURE.0 * 2.0 + 8.0 + SIDE * 2.0 + 2.0))
            .child(self.seek.clone())
            .child(crate::ui::rule(cx))
            .child(div().h(px(SIDE)).flex_none())
            .map(|own| {
                if rows == 0 {
                    let words = SharedString::from(self.nothing());
                    own.child(
                        div()
                            .px(px(SIDE))
                            .pb(px(SIDE + 4.0))
                            .text_color(look.mute)
                            .child(words),
                    )
                } else {
                    own.child(list)
                }
            })
    }
}
