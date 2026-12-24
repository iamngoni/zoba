//
//  Zoba
//  tip.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! A few words that show when the pointer rests on something.

use gpui_kit::{
    AnyView, App, AppContext as _, Context, IntoElement, ParentElement as _, Render, SharedString,
    Styled as _, Window, div, prelude::FluentBuilder as _, px,
};

use crate::look::{Look, SMALL};

struct Tip {
    title: SharedString,
    key: Option<SharedString>,
}

/// Says what something does, and which keys do it too.
pub fn tip(
    title: impl Into<SharedString>,
    key: Option<String>,
) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
    let title = title.into();
    let key: Option<SharedString> = key.map(Into::into);
    move |_, cx| {
        let (title, key) = (title.clone(), key.clone());
        cx.new(|_| Tip { title, key }).into()
    }
}

impl Render for Tip {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = Look::of(cx);
        // The space around it keeps it away from the pointer.
        div().p(px(10.0)).child(
            div()
                .flex()
                .gap(px(10.0))
                .max_w(px(320.0))
                .px(px(8.0))
                .py(px(4.0))
                .rounded(px(6.0))
                .bg(look.raise)
                .border_1()
                .border_color(look.line)
                .shadow_md()
                .text_size(px(SMALL))
                .text_color(look.text)
                .child(self.title.clone())
                .when_some(self.key.clone(), |tip, key| {
                    tip.child(div().flex_none().text_color(look.faint).child(key))
                }),
        )
    }
}
