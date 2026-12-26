//
//  Zoba
//  unix_tests.rs
//
//  Created by Ngonidzashe Mangudya on 26/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for what browsers say about themselves on a Mac and on Linux.

use super::*;

#[test]
fn it_is_heard_what_stops_a_browser() {
    let place = "[2957:2957:1226/015810.544441:FATAL:sandbox/linux/setuid_sandbox_host.cc:172]";
    let said = |own: &str| what_stops_it(&format!("{place} {own}\n"));
    let why = "The SUID sandbox helper binary was found, but is not configured correctly. You need \
               to make sure that /opt/edge/msedge-sandbox is owned by root and has mode 4755";
    assert_eq!(said(&format!("{why}.")).as_deref(), Some(why));
    // Dots inside of addresses end no sentence, and what is long is cut where
    // one does.
    let see = "No usable sandbox! See https://example.com/a.b.md";
    let long = format!("{see}. {}. {}.", "Later ".repeat(20), "More ".repeat(60));
    let short = format!("{see}. {}", "Later ".repeat(20).trim_end());
    assert_eq!(said(&long), Some(short));
    let whole = "One sentence ".repeat(40);
    assert_eq!(said(&whole).as_deref(), Some(whole.trim_end()));
    // The system says it when something is missing.
    let misses = "error while loading shared libraries: libnss3.so: cannot open shared object \
                  file: No such file or directory";
    let line = format!("/opt/chrome/chrome: {misses}\n");
    assert_eq!(what_stops_it(&line).as_deref(), Some(misses));
    // What doesn't stop it is nobody's business.
    for line in [
        "[2328:2328:1226/015755.945993:ERROR:dbus/object_proxy.cc:572] Failed to call method",
        "#0 0x55b1514ec6f2 base::debug::CollectStackTrace()",
        "[1:1:FATAL:somewhere] \n",
        "",
    ] {
        assert_eq!(what_stops_it(line), None, "{line}");
    }
}
