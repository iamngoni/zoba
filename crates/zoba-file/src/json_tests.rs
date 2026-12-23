//
//  Zoba
//  json_tests.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for reading JSON with useful errors.

use serde_json::json;

use super::*;

#[test]
fn says_where_and_what() {
    let error = Expected::new("a number", &json!("large")).at("gap");
    assert_eq!(error.to_string(), "`gap`: expected a number, got \"large\"");
    let error = Expected::missing("a colour")
        .item(1)
        .at("stops")
        .item(0)
        .at("fill");
    assert_eq!(
        error.to_string(),
        "`fill[0].stops[1]`: expected a colour, got nothing"
    );
    let error = Expected::missing("text").at("text").item(2).at("runs");
    assert_eq!(
        error.to_string(),
        "`runs[2].text`: expected text, got nothing"
    );
    let long = Expected::new("a number", &json!("x".repeat(500))).to_string();
    assert!(long.len() < 100 && long.ends_with("..."), "{long}");
}

#[test]
fn reads_parts() {
    let json = json!({"a": 1, "b": null, "c": ["x", 2]});
    let map = object(&json, "an object").unwrap();
    assert!(object(&json!(1), "an object").is_err());
    let read = |json: &Json| {
        json.as_i64()
            .ok_or_else(|| Expected::new("a whole number", json))
    };
    assert_eq!(field(map, "a", read).unwrap(), Some(1));
    assert_eq!(field(map, "b", read).unwrap(), None);
    assert_eq!(field(map, "z", read).unwrap(), None);
    assert!(
        field(map, "c", read)
            .unwrap_err()
            .to_string()
            .starts_with("`c`:")
    );
    let words = |json: &Json| text(json, "a word").map(str::to_owned);
    assert_eq!(
        list(&map["c"], "words", words).unwrap_err().to_string(),
        "`[1]`: expected a word, got 2"
    );
    assert!(list(&json!(3), "words", words).is_err());
    assert!(only(map, &["a", "b", "c"]).is_ok());
    assert_eq!(
        only(map, &["a", "b"]).unwrap_err().to_string(),
        "expected only a, b, got \"c\""
    );
}
