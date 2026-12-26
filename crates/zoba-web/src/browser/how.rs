//
//  Zoba
//  how.rs
//
//  Created by Ngonidzashe Mangudya on 26/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! How browsers are started: without a window, alone, and so that they only
//! speak to the sites whose pages Zoba reads.
//!
//! Left to themselves, all of them speak to their makers as well. Whenever
//! something here changes, or a browser is added, have one with a new profile
//! write down for three minutes what it does (`--log-net-log`), once with a
//! page from disk and once with one from the web.

use std::{ffi::OsString, path::Path};

const HOW: &[&str] = &[
    "--headless=new",
    "--remote-debugging-pipe",
    "--no-first-run",
    "--no-default-browser-check",
    "--disable-background-networking",
    // Its pages lie behind each other, and all of them have to go on.
    "--disable-background-timer-throttling",
    "--disable-backgrounding-occluded-windows",
    "--disable-breakpad",
    "--disable-component-update",
    "--disable-default-apps",
    "--disable-domain-reliability",
    "--disable-extensions",
    // Without these Chrome asks Google at every start what its search can do
    // here, for the time and for a key to lists of dangerous sites, and opens a
    // connection it may need. Edge asks which experiments it is a part of, and
    // Bing about shops.
    "--disable-features=Translate,MediaRouter,OptimizationHints,AutofillServerCommunication,\
     AimEnabled,NetworkTimeServiceQuerying,SafeBrowsingHashPrefixRealTimeLookups,PreconnectToSearch,\
     msUXConfigService,msEdgeShoppingCohorts,msEdgeShoppingUI",
    // They also ask Google who is signed in. Newer ones needn't when they may
    // see that nobody is. The others ask at a door that is always closed.
    "--enable-features=SkipListAccountsWithoutGaiaCookies",
    "--gaia-url=http://127.0.0.1:9",
    "--disable-renderer-backgrounding",
    "--disable-sync",
    // The windows of this one are pages of its own, which never come up without
    // somebody who sees them. With this it is like the others.
    "--disable-vivaldi",
    // It has no passwords to keep, and asking for the keychain would open a
    // window.
    "--use-mock-keychain",
    "--password-store=basic",
    "--hide-scrollbars",
    "--mute-audio",
    "--no-pings",
];

/// Where browsers ask for something all by themselves, or tell something, and
/// have no switch against it. These addresses lead nowhere for them.
const NOWHERE: &[&str] = &[
    // Chrome counts its users, and gets parts that it lacks.
    "clients1.google.com",
    "update.googleapis.com",
    // Edge gets lists of ads and pictures, says how it is doing, and shows
    // Microsoft the address of every page.
    "edge.microsoft.com",
    "edge-consumer-static.azureedge.net",
    "*.events.data.microsoft.com",
    "*.smartscreen.microsoft.com",
    // Brave counts its users too, gets what its ads need, and a dictionary.
    "usage-ping.brave.com",
    "*.ads.brave.com",
    "dict.brave.com",
];

/// The most bytes it keeps of what it has seen.
const CACHE: u64 = 200 << 20;

/// What a browser is started with that has its profile in this folder.
pub(super) fn switches(profile: &Path) -> Vec<OsString> {
    let nowhere = NOWHERE.iter().map(|own| format!("MAP {own} ~NOTFOUND"));
    let nowhere = nowhere.collect::<Vec<_>>().join(",");
    let own = [
        format!("--host-resolver-rules={nowhere}"),
        format!("--disk-cache-size={CACHE}"),
    ];
    let mut folder = OsString::from("--user-data-dir=");
    folder.push(profile);
    let all = HOW.iter().map(OsString::from);
    let all = all.chain(own.map(OsString::from));
    all.chain([folder, "about:blank".into()]).collect()
}
