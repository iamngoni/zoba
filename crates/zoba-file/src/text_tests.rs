//
//  Zoba
//  text_tests.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for words and runs.

use serde_json::json;

use super::*;

#[test]
fn takes_a_price_as_words() {
    assert_eq!(
        TextValue::from_json(&json!("$450.00")).unwrap(),
        TextValue::from("$450.00")
    );
    assert_eq!(
        TextValue::from_json(&json!("$name")).unwrap().to_json(),
        json!("$name")
    );
    assert_eq!(
        TextValue::from_json(&json!(42)).unwrap(),
        TextValue::from("42")
    );
    let var = json!({"var": "greeting"});
    assert_eq!(TextValue::from_json(&var).unwrap().to_json(), var);
    assert_eq!(
        TextValue::from_json(&json!({"var": "$greeting"}))
            .unwrap()
            .to_json(),
        var
    );
    for bad in [
        json!(null),
        json!({"var": ""}),
        json!({"var": "a", "b": 1}),
        json!({"text": "a"}),
    ] {
        assert!(TextValue::from_json(&bad).is_err(), "{bad}");
    }
}

#[test]
fn keeps_runs() {
    let run = json!({"text": "Friday", "weight": 700, "fill": "$accent"});
    assert_eq!(Run::from_json(&run).unwrap().to_json(), run);
    let says = |json| Run::from_json(&json).unwrap_err().to_string();
    assert!(says(json!({"weight": 700})).contains("`text`"));
    assert!(says(json!({"text": 1})).contains("`text`: expected text"));
    assert!(says(json!({"text": "a", "gap": 4})).contains("part way"));
}
