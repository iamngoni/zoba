//
//  Zoba
//  shelf.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! The pictures and shaders that a layer can be painted with: those the design
//! has, and any file.

use std::{fs, path::Path, sync::Arc};

use futures::{StreamExt as _, channel::mpsc::unbounded};
use gpui_kit::{
    AnyElement, AppContext as _, Context, InteractiveElement as _, IntoElement, ObjectFit,
    ParentElement as _, PathPromptOptions, Role, SharedString, StatefulInteractiveElement as _,
    Styled as _, StyledImage as _, Window, div, img, prelude::FluentBuilder as _, px,
};
use zoba_draw::shader_inputs;
use zoba_file::Asset;
use zoba_panel::inspect::{Pot, Sort, sample};

use super::{Paintbox, Wrong};
use crate::{
    look::{Look, SIDE, SMALL},
    picture,
    ui::{icon, known, swatch::drawn, tip::tip},
};

/// How large the picture of each is.
const FACE: f32 = 54.0;
/// How much of them is seen at once.
const TALL: f32 = 178.0;
/// What the file of a shader is in a design.
const SHADER: &str = "x-shader/x-fragment";

/// Reads a file that somebody chose.
fn read(sort: Sort, path: &Path) -> Result<Asset, String> {
    let wrong = |name: &str, error: &dyn std::fmt::Display| format!("{name}: {error}");
    if sort == Sort::Image {
        let (name, bytes) = picture::read(path)?;
        return Asset::from_picture(&name, bytes).map_err(|error| wrong(&name, &error));
    }
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let source = fs::read_to_string(path).map_err(|error| wrong(&name, &error))?;
    shader_inputs(&source).map_err(|error| wrong(&name, &error))?;
    let name = path.file_stem().unwrap_or_default().to_string_lossy();
    Ok(Asset::text(&name, SHADER, &source))
}

/// The name of an asset without what keeps it apart from others.
fn title_of(asset: &Asset) -> SharedString {
    let own = asset.id.as_str();
    let own = own.rsplit_once('-').map_or(own, |(name, _)| name);
    own.to_owned().into()
}

impl Paintbox {
    /// Has those drawn that nobody has seen yet, beside the window. They turn
    /// up one after the other.
    pub(super) fn draw_faces(&mut self, sort: Sort, cx: &mut Context<Self>) {
        let Some(pot) = self.pot() else { return };
        let mut new = pot.shelf(sort);
        new.retain(|asset| !self.faces.contains_key(&asset.id));
        if new.is_empty() {
            return;
        }
        for asset in &new {
            self.faces.insert(asset.id.clone(), None);
        }
        let studio = self.board.read(cx).desk().studio().clone();
        let (tell, mut told) = unbounded();
        cx.background_spawn(async move {
            for asset in new {
                let fill = sample(&asset);
                let face = studio.draw(|artist| drawn(artist, &[fill?], (FACE, FACE), true).0);
                if tell.unbounded_send((asset.id.clone(), face)).is_err() {
                    return;
                }
            }
        })
        .detach();
        cx.spawn(async move |own, cx| {
            while let Some((id, face)) = told.next().await {
                let put = own.update(cx, |own: &mut Self, cx| {
                    own.faces.insert(id, face);
                    cx.notify();
                });
                if put.is_err() {
                    return;
                }
            }
        })
        .detach();
    }

    /// Lets somebody choose a file, and paints with it.
    fn choose(sort: Sort, window: &mut Window, cx: &mut Context<Self>) {
        let chosen = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Choose".into()),
        });
        cx.spawn_in(window, async move |own, cx| {
            // Nothing is chosen when somebody changes their mind.
            let Ok(Ok(Some(paths))) = chosen.await else {
                return;
            };
            let Some(path) = paths.into_iter().next() else {
                return;
            };
            let read = cx.background_spawn(async move { read(sort, &path) });
            let read = read.await;
            let done = own.update(cx, |own, cx| match read {
                Ok(asset) => {
                    let change = own.pot().and_then(|pot| pot.bring(asset));
                    own.poured(change, cx);
                }
                Err(words) => cx.emit(Wrong(words)),
            });
            done.ok();
        })
        .detach();
    }

    fn pour(&mut self, asset: &Asset, cx: &mut Context<Self>) {
        let change = self.pot().and_then(|pot| pot.pour(asset));
        self.poured(change, cx);
    }

    fn poured(&mut self, change: Option<zoba_panel::inspect::Change>, cx: &mut Context<Self>) {
        self.wanted = None;
        self.make(change, cx);
        self.hold(cx);
    }

    /// What there is to choose from.
    pub(super) fn draw_shelf(
        &self,
        pot: &Pot,
        sort: Sort,
        look: &'static Look,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let shelf = pot.shelf(sort);
        let now = pot.asset();
        let title = if sort == Sort::Image {
            "Choose a picture"
        } else {
            "Choose a shader"
        };
        let choose = known("paint/choose")
            .role(Role::Button)
            .aria_label(title)
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(px(FACE))
            .rounded(px(6.0))
            .border_1()
            .border_dashed()
            .border_color(look.faint)
            .text_color(look.mute)
            .hover(move |own| own.bg(look.raise).text_color(look.text))
            .tooltip(tip(title, None))
            .child(icon("plus", 18.0))
            .on_click(cx.listener(move |_, _, window, cx| Self::choose(sort, window, cx)));
        let faces: Vec<_> = shelf
            .iter()
            .enumerate()
            .map(|(at, asset)| self.draw_face(at, asset, now == Some(&asset.id), look, cx))
            .collect();
        let words = "Drag the picture or its frame on the page to crop it.";
        let hint = (self.is_held && sort == Sort::Image && pot.sort() == sort).then(|| {
            known("paint/hint")
                .role(Role::Label)
                .aria_label(words)
                .pt(px(10.0))
                .text_size(px(SMALL))
                .text_color(look.faint)
                .child(words)
        });
        div()
            .flex_none()
            .px(px(SIDE))
            .pb(px(12.0))
            .child(
                div()
                    .id("shelf")
                    .flex()
                    .flex_wrap()
                    .gap(px(8.0))
                    .max_h(px(TALL))
                    .overflow_y_scroll()
                    .child(choose)
                    .children(faces),
            )
            .children(hint)
            .into_any_element()
    }

    fn draw_face(
        &self,
        at: usize,
        asset: &Arc<Asset>,
        is_now: bool,
        look: &'static Look,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let face = self.faces.get(&asset.id).cloned().flatten();
        let own = Arc::clone(asset);
        known(("paint/face", at))
            .role(Role::Button)
            .aria_label(title_of(asset))
            .aria_selected(is_now)
            .relative()
            .flex_none()
            .size(px(FACE))
            .rounded(px(6.0))
            .overflow_hidden()
            .bg(look.raise)
            .cursor_pointer()
            .tooltip(tip(title_of(asset), None))
            .children(face.map(|face| img(face).size_full().object_fit(ObjectFit::Cover)))
            .when(is_now, |own| {
                own.child(
                    div()
                        .absolute()
                        .inset_0()
                        .rounded(px(6.0))
                        .border_2()
                        .border_color(look.pick),
                )
            })
            .on_click(cx.listener(move |shown, _, _, cx| shown.pour(&own, cx)))
            .into_any_element()
    }
}
