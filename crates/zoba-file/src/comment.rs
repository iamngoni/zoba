//
//  Zoba
//  comment.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Comments pinned to a layer or a page.

use std::sync::Arc;

use serde_json::{Value as Json, json};

use crate::{
    Expected, Id, JsonMap, Real,
    json::{list, object, text},
};

/// An answer to a comment.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reply {
    /// Who wrote it.
    pub by: Arc<str>,
    /// Whether an agent wrote it.
    pub agent: bool,
    /// When, as RFC 3339.
    pub at: Arc<str>,
    /// What it says.
    pub text: Arc<str>,
}

/// A remark left on the design, with its answers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Comment {
    /// Its ID.
    pub id: Id,
    /// The layer or page it is on.
    pub on: Id,
    /// How far right of the layer's top-left corner its marker is.
    pub x: Real,
    /// How far down.
    pub y: Real,
    /// The remark itself.
    pub first: Reply,
    /// The answers, oldest first.
    pub replies: Vec<Reply>,
    /// Whether it has been dealt with.
    pub resolved: bool,
    /// Keys this version doesn't know.
    pub extra: Option<Arc<JsonMap>>,
}

fn reply(map: &JsonMap) -> Result<Reply, Expected> {
    let words = |key: &'static str| match map.get(key) {
        Some(json) => text(json, "text")
            .map(Arc::from)
            .map_err(|error| error.at(key)),
        None => Err(Expected::missing("text").at(key)),
    };
    Ok(Reply {
        by: words("by")?,
        agent: map.get("agent").and_then(Json::as_bool).unwrap_or(false),
        at: words("at")?,
        text: words("text")?,
    })
}

fn put(map: &mut JsonMap, reply: &Reply) {
    map.insert("by".into(), json!(*reply.by));
    if reply.agent {
        map.insert("agent".into(), json!(true));
    }
    map.insert("at".into(), json!(*reply.at));
    map.insert("text".into(), json!(*reply.text));
}

impl Comment {
    pub(crate) fn from_json(map: &JsonMap) -> Result<Self, Expected> {
        let id = |key: &'static str| {
            let json = map.get(key).unwrap_or(&Json::Null);
            json.as_str()
                .and_then(|id| id.parse().ok())
                .ok_or_else(|| Expected::new("an ID of 8 letters and digits", json).at(key))
        };
        let number = |key: &str| {
            map.get(key)
                .and_then(Json::as_f64)
                .and_then(Real::new)
                .unwrap_or(Real::ZERO)
        };
        Ok(Self {
            id: id("comment")?,
            on: id("in")?,
            x: number("x"),
            y: number("y"),
            first: reply(map)?,
            replies: match map.get("replies") {
                None => Vec::new(),
                Some(json) => list(json, "a list of replies", |json| {
                    reply(object(json, "a reply")?)
                })
                .map_err(|error| error.at("replies"))?,
            },
            resolved: map.get("resolved").and_then(Json::as_bool).unwrap_or(false),
            extra: crate::file::extra(
                map,
                &[
                    "comment", "in", "x", "y", "by", "agent", "at", "text", "replies", "resolved",
                ],
            ),
        })
    }

    pub(crate) fn to_json(&self) -> JsonMap {
        let mut map = JsonMap::new();
        map.insert("comment".into(), json!(self.id.as_str()));
        map.insert("in".into(), json!(self.on.as_str()));
        map.insert("x".into(), self.x.to_json());
        map.insert("y".into(), self.y.to_json());
        put(&mut map, &self.first);
        if !self.replies.is_empty() {
            let replies = self.replies.iter().map(|reply| {
                let mut map = JsonMap::new();
                put(&mut map, reply);
                Json::Object(map)
            });
            map.insert("replies".into(), replies.collect());
        }
        if self.resolved {
            map.insert("resolved".into(), json!(true));
        }
        crate::file::put_extra(&mut map, self.extra.as_ref());
        map
    }
}

#[cfg(test)]
#[path = "comment_tests.rs"]
mod tests;
