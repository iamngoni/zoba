//
//  Zoba
//  comments.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Lets an agent read and answer remarks on a design.

use jiff::{Timestamp, Unit};
use zoba_doc::{Draft, EditError, NewComment};
use zoba_engine::{Design, NotMade};
use zoba_file::{Comment, Id, Reply as Remark};

use super::{Run, Tool, count, layers, when};
use crate::{
    Agent, Reply,
    args::{Answer, Args},
};

/// What the user is called in the comments of a design.
const YOU: &str = "You";

pub(super) const TOOL: Tool = Tool {
    name: "comments",
    title: "Comments",
    about: "\
Reads and answers comments that people and agents leave on layers. Alone it lists those that are \
still open. When the user asks you to deal with their comments, make each change, then `resolve` the \
comment with a few words in `text` about what you did. Don't resolve one you haven't dealt with: \
`reply` instead, and ask.",
    takes: r#"{
  "type": "object",
  "required": ["file"],
  "properties": {
    "file": {"type": "string", "description": "The design: a path to a .zob file, or the name of one that is open"},
    "action": {"type": "string", "enum": ["list", "add", "reply", "resolve", "reopen", "edit", "remove"]},
    "comment": {"type": "string", "description": "The comment's ID"},
    "text": {"type": "string", "description": "What to write"},
    "layer": {"type": "string", "description": "The layer or page a new comment is on"},
    "x": {"type": "number", "description": "How far right of the layer's top left corner a new comment is"},
    "y": {"type": "number", "description": "How far down"},
    "resolved": {"type": "boolean", "description": "List those that are dealt with too"}
  }
}"#,
    only_reads: false,
    run: Run::OnDesign(run),
};

fn run(agent: &Agent, design: &Design, args: &mut Args) -> Answer<Reply> {
    let action = args.text(&["action"])?;
    let text = args.text(&["text", "message", "reply"])?;
    let words = || {
        let given = text.clone().filter(|text| !text.trim().is_empty());
        given.ok_or_else(|| "`text` is missing: what to write".to_owned())
    };
    let remark = |text: String| Remark {
        by: agent.author().to_string().into(),
        agent: true,
        at: now().into(),
        text: text.into(),
    };
    let done = match action.as_deref() {
        None | Some("list") => {
            let is_all = args.flag(&["resolved", "all"])?.unwrap_or(false);
            return Ok(list(design, is_all));
        }
        Some("add") => {
            let doc = design.now().doc;
            let on = layers(&doc, args)?;
            let [on] = &on[..] else {
                return Err("`layer` is missing: the layer or page to comment on".to_owned());
            };
            let new = NewComment {
                // A comment on a part of a use is on the use.
                on: on.first(),
                x: args.number(&["x"])?.unwrap_or(0.0),
                y: args.number(&["y"])?.unwrap_or(0.0),
                first: remark(words()?),
            };
            let mut made = None;
            change(agent, design, "Commented", |draft| {
                made = Some(draft.add_comment(new.clone())?);
                Ok(())
            })?;
            let id = made.map_or_default(|id| id.to_string());
            format!("Commented on {} ({id})", doc.called(&on.first().into()))
        }
        Some("reply" | "answer") => {
            let id = wanted(design, args)?;
            let remark = remark(words()?);
            change(agent, design, "Answered a comment", |draft| {
                draft.reply(id, remark.clone())
            })?;
            "Answered".to_owned()
        }
        Some("resolve") => {
            let id = wanted(design, args)?;
            let remark = text.clone().map(remark);
            change(agent, design, "Dealt with a comment", |draft| {
                if let Some(remark) = &remark {
                    draft.reply(id, remark.clone())?;
                }
                draft.resolve(id, true)
            })?;
            "Resolved".to_owned()
        }
        Some("reopen" | "unresolve") => {
            let id = wanted(design, args)?;
            change(agent, design, "Opened a comment again", |draft| {
                draft.resolve(id, false)
            })?;
            "It is open again".to_owned()
        }
        Some("edit") => {
            let id = own(agent, design, args)?;
            let text = words()?;
            change(agent, design, "Changed a comment", |draft| {
                draft.reword(id, &text)
            })?;
            "Changed".to_owned()
        }
        Some("remove" | "delete") => {
            let id = own(agent, design, args)?;
            change(agent, design, "Removed a comment", |draft| {
                draft.remove_comment(id)
            })?;
            "Removed".to_owned()
        }
        Some(other) => {
            return Err(format!(
                "`action` is list, add, reply, resolve, reopen, edit or remove, not `{other}`"
            ));
        }
    };
    let left = design.now().doc;
    let left = left.comments().filter(|comment| !comment.resolved).count();
    Ok(Reply::text(format!(
        "{done}. {} still open",
        count(left, "comment")
    )))
}

/// Now, the way comments write it.
fn now() -> String {
    let now = Timestamp::now();
    now.round(Unit::Second).unwrap_or(now).to_string()
}

fn wanted(design: &Design, args: &mut Args) -> Answer<Id> {
    let wanted = args.need(&["comment", "id"], "the comment's ID")?;
    let id: Id = wanted
        .parse()
        .map_err(|_| format!("`{wanted}` isn't a comment's ID"))?;
    let doc = design.now().doc;
    if doc.comment(id).is_none() {
        return Err(format!("there is no comment {id}"));
    }
    Ok(id)
}

/// A comment that the agent wrote itself. Nobody else's words are its to
/// change.
fn own(agent: &Agent, design: &Design, args: &mut Args) -> Answer<Id> {
    let id = wanted(design, args)?;
    let doc = design.now().doc;
    let is_own = doc
        .comment(id)
        .is_some_and(|comment| *comment.first.by == *agent.author().to_string());
    if is_own {
        Ok(id)
    } else {
        Err("somebody else wrote that comment, so it isn't yours to change. Use `reply` or `resolve`".to_owned())
    }
}

/// Changes a design in a way that nobody else's work is in the way of.
pub(super) fn change(
    agent: &Agent,
    design: &Design,
    what: &str,
    mut make: impl FnMut(&mut Draft) -> Result<(), EditError>,
) -> Answer<()> {
    let done = design.edit(agent.author(), what, |now| {
        let mut draft = Draft::new(&now.doc);
        make(&mut draft)?;
        Ok(draft.finish().0)
    });
    done.map(drop)
        .map_err(|error: NotMade<EditError>| match error {
            NotMade::Failed(error) => error.what,
            NotMade::Stopped(stopped) => stopped.to_string(),
        })
}

fn list(design: &Design, is_all: bool) -> Reply {
    let doc = design.now().doc;
    let mut all: Vec<&Comment> = doc
        .comments()
        .map(|comment| &**comment)
        .filter(|comment| is_all || !comment.resolved)
        .collect();
    all.sort_by(|one, other| one.first.at.cmp(&other.first.at));
    let mut reply = Reply::default();
    for comment in &all {
        let state = if comment.resolved { ", resolved" } else { "" };
        reply.say(&format!(
            "{} on {}, {} right and {} down{state}:",
            comment.id,
            doc.called(&comment.on.into()),
            comment.x,
            comment.y
        ));
        for remark in std::iter::once(&comment.first).chain(&comment.replies) {
            // Whoever wrote the file may have put anything there.
            let at = remark.at.parse::<Timestamp>();
            let at = at.map_or_else(|_| remark.at.to_string(), |at| when(at.as_millisecond()));
            // `You` is what the user is called there, and not the agent.
            let by = if remark.agent || *remark.by != *YOU {
                &*remark.by
            } else {
                "The user"
            };
            reply.say(&format!("  {by} ({at}): {}", remark.text));
        }
    }
    if all.is_empty() {
        reply.say(if is_all {
            "There are no comments"
        } else {
            "No comments are open"
        });
    }
    reply
}
