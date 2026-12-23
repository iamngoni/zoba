//
//  Zoba
//  bring_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for bringing in designs made with Pen.

use std::fs;

use serde_json::{Value as Json, json};

use super::*;
use crate::testing::Office;

fn pen(office: &Office, name: &str, design: &Json) -> PathBuf {
    let path = office.at(name);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, design.to_string()).unwrap();
    path
}

fn page(children: &Json) -> Json {
    json!({"version": "2.28", "children": children})
}

#[test]
fn a_design_is_made_next_to_the_original() {
    let office = Office::new();
    let home = json!([{"type": "frame", "id": "home", "name": "Home", "width": 402, "height": 874,
                       "children": [{"type": "text", "id": "t", "content": "Bills"}]}]);
    let from = pen(&office, "app.pen", &page(&home));
    let before = fs::read(&from).unwrap();
    let brought = office.desk.bring_in(&from, None, &Author::User).unwrap();
    assert_eq!(brought.design.path(), office.at("app.zob"));
    let doc = brought.design.now().doc;
    assert_eq!(&**doc.name(), "app");
    assert_eq!(doc.layer_count(), 2);
    assert_eq!(fs::read(&from).unwrap(), before);
    // It isn't written over by bringing the original in again.
    let again = office.desk.bring_in(&from, None, &Author::User);
    assert_eq!(
        again.unwrap_err().to_string(),
        format!(
            "there is already a file at {}",
            office.at("app.zob").display()
        )
    );
    let to = office.at("new/other.zob");
    fs::create_dir(office.at("new")).unwrap();
    let other = office
        .desk
        .bring_in(&from, Some(&to), &Author::User)
        .unwrap();
    assert_eq!(other.design.path(), to);
}

#[test]
fn its_libraries_come_with_it() {
    let office = Office::new();
    let kit = json!([{"type": "frame", "id": "button", "name": "Button", "reusable": true,
                      "width": 100, "height": 40}]);
    pen(&office, "kit.lib.pen", &page(&kit));
    let mut app = page(&json!([{"type": "ref", "id": "pay", "ref": "kit:button"}]));
    app["imports"] = json!({"kit": "kit.lib.pen"});
    let from = pen(&office, "app.pen", &app);
    let brought = office.desk.bring_in(&from, None, &Author::User).unwrap();
    assert_eq!(brought.libraries, [office.at("kit.lib.zob")]);
    assert!(brought.kept.is_empty());
    let doc = brought.design.now().doc;
    assert_eq!(doc.linked().len(), 1, "it is there to be used at once");
    // Another design with the same library uses the one that is there.
    let from = pen(&office, "site.pen", &app);
    let brought = office.desk.bring_in(&from, None, &Author::User).unwrap();
    assert!(brought.libraries.is_empty());
    assert_eq!(brought.kept, [office.at("kit.lib.zob")]);
    assert_eq!(brought.design.now().doc.linked().len(), 1);
}

#[test]
fn what_is_not_a_design_is_refused() {
    let office = Office::new();
    let bring = |from: &FilePath| {
        let brought = office.desk.bring_in(from, None, &Author::User);
        brought.unwrap_err().to_string()
    };
    let gone = office.at("gone.pen");
    assert!(bring(&gone).starts_with(&format!("{} can't be read: ", gone.display())));
    let odd = office.at("odd.pen");
    fs::write(&odd, "not a design").unwrap();
    assert!(
        bring(&odd).starts_with(&format!("{}: ", odd.display())),
        "{}",
        bring(&odd)
    );
    assert!(!office.at("odd.zob").exists());
}
