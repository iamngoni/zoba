//
//  Zoba
//  comment_tests.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for comments.

use serde_json::json;

use super::*;

#[test]
fn reads_the_comment_in_the_contract() {
    let json = json!({"comment": "c0mm3nt1", "in": "h0me1234", "x": 120, "y": 48, "by": "Claude Code", "agent": true, "at": "2026-12-23T14:30:00Z",
        "text": "Should this say Due or Owed?", "replies": [{"by": "You", "at": "2026-12-23T14:41:00Z", "text": "Due"}], "resolved": true, "mood": "calm"});
    let comment = Comment::from_json(json.as_object().unwrap()).unwrap();
    assert!(comment.resolved && comment.first.agent && !comment.replies[0].agent);
    assert_eq!(Json::Object(comment.to_json()), json);
}

#[test]
fn needs_its_parts() {
    let good =
        json!({"comment": "c0mm3nt1", "in": "h0me1234", "by": "You", "at": "now", "text": "Hi"});
    let read = |json: &Json| Comment::from_json(json.as_object().unwrap());
    assert_eq!(read(&good).unwrap().x, Real::ZERO);
    for key in ["comment", "in", "by", "at", "text"] {
        let mut bad = good.clone();
        bad.as_object_mut().unwrap().shift_remove(key);
        assert!(
            read(&bad)
                .unwrap_err()
                .to_string()
                .contains(&format!("`{key}`")),
            "{key}"
        );
        bad[key] = json!(5);
        assert!(read(&bad).is_err(), "{key}");
    }
    let mut bad = good;
    bad["replies"] = json!([{"by": "You"}]);
    assert!(
        read(&bad)
            .unwrap_err()
            .to_string()
            .starts_with("`replies[0].at`")
    );
}
