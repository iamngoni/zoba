//
//  Zoba
//  connect.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! The agents on this Mac, and whether they can draw here.

use std::{
    ffi::OsString,
    path::{Path as FilePath, PathBuf},
};

use gpui_kit::{
    AnyElement, AppContext as _, ClipboardItem, Context, EventEmitter, IntoElement,
    ParentElement as _, Render, SharedString, StatefulInteractiveElement as _, Styled as _, Window,
    div, prelude::FluentBuilder as _, px,
};
use zoba_mcp::connect::{Known, by_hand};

use crate::{
    look::{Look, SMALL, paint},
    ui::{known, press},
};

/// What is needed to tell agents about Zoba.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ways {
    /// The `zoba` command.
    pub command: PathBuf,
    /// The folders where programs are, as a shell has them.
    pub path: OsString,
    /// The user's own folder, where agents keep their settings.
    pub home: PathBuf,
}

/// How far an agent is.
#[derive(Clone, Debug, PartialEq, Eq)]
enum State {
    /// It doesn't know of Zoba yet.
    New,
    /// It is being told.
    Told,
    Connected,
    /// Why it couldn't be told.
    Failed(SharedString),
}

/// Something that is good to know.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Told(pub SharedString);

/// The agents on this Mac.
#[derive(Debug, Default)]
pub struct Connect {
    ways: Option<Ways>,
    agents: Vec<(Known, State)>,
}

impl EventEmitter<Told> for Connect {}

fn state(known: &Known, home: &FilePath) -> State {
    if known.has_zoba(home) {
        State::Connected
    } else {
        State::New
    }
}

impl Connect {
    /// Looks which agents there are.
    pub fn look(&mut self, ways: Ways, cx: &mut Context<Self>) {
        self.ways = Some(ways.clone());
        let looked = cx.background_spawn(async move {
            let folders: Vec<PathBuf> = std::env::split_paths(&ways.path).collect();
            let here = Known::ALL.into_iter().filter(|own| own.is_in(&folders));
            here.map(|own| (own, state(&own, &ways.home)))
                .collect::<Vec<_>>()
        });
        cx.spawn(async move |own, cx| {
            let agents = looked.await;
            let done = own.update(cx, |own, cx| {
                own.agents = agents;
                cx.notify();
            });
            // The window may be gone by now.
            done.ok();
        })
        .detach();
    }

    /// Whether anything is known yet.
    #[must_use]
    pub const fn is_known(&self) -> bool {
        self.ways.is_some()
    }

    /// Tells an agent about Zoba.
    fn connect(&mut self, name: &'static str, cx: &mut Context<Self>) {
        let Some(ways) = self.ways.clone() else {
            return;
        };
        let Some((known, state)) = self.agents.iter_mut().find(|(own, _)| own.name == name) else {
            return;
        };
        if matches!(state, State::Told | State::Connected) {
            return;
        }
        *state = State::Told;
        cx.notify();
        let known = *known;
        let told = cx.background_spawn(async move { known.add(&ways.command, &ways.path) });
        cx.spawn(async move |own, cx| {
            let state = match told.await {
                Ok(None) => State::Connected,
                Ok(Some(why)) => State::Failed(why.into()),
                Err(error) => State::Failed(error.to_string().into()),
            };
            let done = own.update(cx, |own, cx| {
                if state == State::Connected {
                    let words = format!(
                        "{} can draw here now. Ask it to use Zoba in a new session.",
                        known.title
                    );
                    cx.emit(Told(words.into()));
                }
                let mut agents = own.agents.iter_mut();
                if let Some((_, own)) = agents.find(|(own, _)| own.name == name) {
                    *own = state;
                }
                cx.notify();
            });
            done.ok();
        })
        .detach();
    }

    /// Copies what any other agent takes in its settings.
    fn copy_settings(&self, cx: &mut Context<Self>) {
        let Some(ways) = &self.ways else { return };
        cx.write_to_clipboard(ClipboardItem::new_string(by_hand(&ways.command)));
        let words = "Copied. Paste it in the MCP settings of your agent.";
        cx.emit(Told(words.into()));
    }

    fn draw_agent(
        (agent, state): &(Known, State),
        look: &'static Look,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let name = agent.name;
        let color = paint(zoba_hand::Busy::color_of(agent.title));
        let is_connected = *state == State::Connected;
        let quiet = |words: &'static str| div().text_color(look.faint).child(words);
        let end = match state {
            State::Connected => quiet("Connected").into_any_element(),
            State::Told => quiet("Connecting…").into_any_element(),
            State::New | State::Failed(_) => {
                let words = if *state == State::New {
                    "Connect"
                } else {
                    "Try again"
                };
                press::word(SharedString::from(format!("connect/{name}")), words, cx)
                    .aria_label(format!("{words}: {}", agent.title))
                    .text_color(look.pick)
                    .on_click(cx.listener(move |own, _, _, cx| own.connect(name, cx)))
                    .into_any_element()
            }
        };
        let row = div()
            .flex()
            .items_center()
            .gap(px(10.0))
            .h(px(30.0))
            .child(
                div()
                    .size(px(7.0))
                    .mx(px(4.5))
                    .flex_none()
                    .rounded_full()
                    .when(is_connected, |own| own.bg(color))
                    .when(!is_connected, |own| own.border_1().border_color(color)),
            )
            .child(div().flex_1().child(agent.title))
            .child(end);
        let why = match state {
            State::Failed(why) => Some(
                div()
                    .pl(px(26.0))
                    .pb(px(6.0))
                    .text_size(px(SMALL))
                    .text_color(look.bad)
                    .child(why.clone()),
            ),
            _ => None,
        };
        known(SharedString::from(format!("known/{name}")))
            .child(row)
            .children(why)
            .into_any_element()
    }
}

impl Render for Connect {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = Look::of(cx);
        let agents = self
            .agents
            .iter()
            .map(|own| Self::draw_agent(own, look, cx));
        let agents: Vec<_> = agents.collect();
        let other =
            div()
                .flex()
                .items_center()
                .gap(px(10.0))
                .h(px(30.0))
                .child(div().flex_1().pl(px(26.0)).text_color(look.mute).child(
                    if agents.is_empty() {
                        "Any agent that speaks MCP"
                    } else {
                        "Any other"
                    },
                ))
                .child(
                    press::word("connect/other", "Copy settings", cx)
                        .text_color(look.pick)
                        .on_click(cx.listener(|own, _, _, cx| own.copy_settings(cx))),
                );
        div()
            .flex()
            .flex_col()
            .children(agents)
            .when(self.is_known(), |own| own.child(other))
    }
}

#[cfg(test)]
#[path = "connect_tests.rs"]
mod tests;
