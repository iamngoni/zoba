//
//  Zoba
//  read_tests.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for asking a page about itself.

use super::*;
use crate::{
    layers_of,
    testing::{opened, studio, turned},
};

#[test]
fn a_page_is_afterwards_as_it_was() {
    const ALL: &str = "[document.documentElement.outerHTML, \
        document.querySelector('my-card').shadowRoot.innerHTML, document.adoptedStyleSheets.length, \
        document.getAnimations().map((own) => own.playState).join(), scrollY].join('\\n')";
    let own = opened(
        "<style>.t{transform:rotate(20deg);width:80px;height:40px;background:#C8562F;margin:40px}
           .t::after{content:'';display:block;width:9px;height:9px;background:#fff;rotate:45deg}
           .f{animation:fade 3s infinite alternate}@keyframes fade{to{opacity:.4}}</style>
         <div class=t style='color:#fff'>Turned</div><p class=f>Moving</p><i>\u{E001}</i>
         <details><summary>More</summary>Folded</details>
         <my-card></my-card><input value='Typed'>
         <script>customElements.define('my-card', class extends HTMLElement {
           constructor() { super(); this.attachShadow({mode: 'open'}).innerHTML = '<b>Inside</b>'; } })</script>",
    );
    let before = own.page.run(ALL).unwrap();
    layers_of(&own.page, None, PATIENCE, studio()).unwrap();
    assert_eq!(own.page.run(ALL).unwrap(), before);
    // Also when only something on it was asked for, and when there is nothing.
    layers_of(&own.page, Some(".t"), PATIENCE, studio()).unwrap();
    layers_of(&own.page, Some("#nobody"), PATIENCE, studio()).unwrap_err();
    assert_eq!(own.page.run(ALL).unwrap(), before);
}

#[test]
fn nothing_is_turned_while_somebody_reads() {
    // Scripts go on turning it, and styles insist on it.
    let own = opened(
        "<style>i{display:block;width:80px;height:40px;margin:60px}</style>
         <i id=moved></i><i id=held style='transform:rotate(20deg)!important'></i>
         <script>const turn = () => { moved.style.transform = 'rotate(20deg)'; requestAnimationFrame(turn) };
         turn()</script>",
    );
    let looks = || {
        let ask = "new Promise((done) => setTimeout(() => done([moved, held].map((own) => \
            [Math.round(own.getBoundingClientRect().width), own.getAttribute('style')])), 100))";
        own.page.run(ask).unwrap()
    };
    let before = looks();
    assert_eq!((&before[0][0], &before[1][0]), (&json!(89), &json!(89)));
    let reading = Reading::begin(&own.page, None, Instant::now() + PATIENCE).unwrap();
    let now = looks();
    assert_eq!((&now[0][0], &now[1][0]), (&json!(80), &json!(80)));
    drop(reading);
    assert_eq!(looks(), before);
}

#[test]
fn parts_are_called_what_the_code_of_the_page_calls_them() {
    let own = turned(
        "<style>div,article{background:#eee;padding:10px;margin:10px}</style>
         <article id=react>One</article><div id=vue>Two</div><div id=svelte>Three</div>
         <script>
           const react = {type: 'article'};
           const card = {type: function PriceCard() {}, child: react};
           const outer = {type: {displayName: 'ThemeProvider'}, child: card};
           [react.return, card.return, outer.return] = [card, outer, {type: 'main', child: outer}];
           document.querySelector('#react').__reactFiber$x1 = react;
           const vue = document.querySelector('#vue');
           vue.__vueParentComponent = {type: {__file: 'src/parts/OrderList.vue'}, subTree: {el: vue}};
           document.querySelector('#svelte').__svelte_meta = {loc: {file: 'src/TotalRow.svelte'}};
         </script>",
    );
    let names = own.names();
    for name in ["Price card", "Order list", "Total row"] {
        assert!(names.iter().any(|own| own == name), "{name} in {names:?}");
    }
    let card = own.at("Price card");
    assert_eq!(card["about"], "<PriceCard> article#react");
}

#[test]
fn letters_are_in_the_font_that_has_them() {
    // Every system has a font with these, and none has them in Arial.
    let own = opened("<p style='font-family:Arial'>Latin</p><p style='font-family:Arial'>😀🎨</p>");
    let reading = Reading::begin(&own.page, None, Instant::now() + PATIENCE).unwrap();
    let mut texts = Vec::new();
    reading.root.walk(&mut |one| {
        texts.extend(one.kids.iter().filter_map(|kid| match kid {
            crate::tree::Kid::Text(own) => Some(own.node),
            crate::tree::Kid::Element(_) => None,
        }));
    });
    let faces = reading.faces(&texts);
    // Linux has another one in its place, which is as wide.
    let arial = if cfg!(target_os = "linux") {
        "Liberation Sans"
    } else {
        "Arial"
    };
    assert_eq!(faces[&texts[0]].family, arial);
    assert_ne!(faces[&texts[1]].family, arial, "it has no such letters");
}
