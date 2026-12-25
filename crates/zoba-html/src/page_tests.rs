//
//  Zoba
//  page_tests.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for turning whole pages, and parts of them, into layers.

use crate::testing::{SMALL, Turned, html, open, turned_of};
use zoba_web::Site;

/// For looking at many at once while working on it.
#[test]
fn gallery() {
    let folder = std::path::PathBuf::from(std::env::var("GALLERY").unwrap());
    let only = std::env::var("ONLY_PAGE").unwrap_or_default();
    let mut all: Vec<_> = std::fs::read_dir(&folder)
        .unwrap()
        .map(|own| own.unwrap().path())
        .collect();
    all.retain(|own| own.extension().is_some_and(|own| own == "html"));
    all.retain(|own| only.is_empty() || only.split(',').any(|one| own.file_stem().unwrap() == one));
    all.sort();
    let site = Site::new(&[]);
    let photo = std::fs::read(folder.join("photo.png")).unwrap();
    site.put("/photo.png", "image/png", &photo);
    site.put("/dot.svg", "image/svg+xml", br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20"><circle cx="10" cy="10" r="9" fill="#e08a66"/></svg>"##);
    site.put("/logo.svg", "image/svg+xml", br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 40 30" width="40" height="30"><rect width="40" height="30" rx="6" fill="#17231f"/><path d="M8 22 20 8l12 14z" fill="#f2c14e"/></svg>"##);
    site.put("/sprite.svg", "image/svg+xml", br##"<svg xmlns="http://www.w3.org/2000/svg"><symbol id="star" viewBox="0 0 24 24"><path d="M12 2l3 7h7l-6 4 3 8-7-5-7 5 3-8-6-4h7z" fill="currentColor"/></symbol></svg>"##);
    std::thread::scope(|scope| {
        for path in &all {
            let site = &site;
            scope.spawn(move || {
                let name = path.file_stem().unwrap().to_str().unwrap().to_owned();
                site.put(
                    &format!("/{name}"),
                    "text/html; charset=utf-8",
                    html(&std::fs::read_to_string(path).unwrap()).as_bytes(),
                );
                let page = open(site, &format!("/{name}"), SMALL);
                let own: Turned = turned_of(&page, None).unwrap();
                let far = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| own.apart()))
                    .unwrap_or(9.0);
                own.leave(&name);
                eprintln!(
                    "GALLERY {name:10} {far:.4} {} {} {:?}",
                    own.layers.count, own.layers.is_same, own.layers.notes
                );
            });
        }
    });
}
