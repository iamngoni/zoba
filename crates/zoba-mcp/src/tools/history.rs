//
//  Zoba
//  history.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Lets an agent look back, and go back.

use zoba_engine::{Author, Design, Lost, NotMade, Undone, Version};

use super::{Run, Tool, when};
use crate::{
    Agent, Reply,
    args::{Answer, Args},
};

/// How many versions are listed when nobody says.
const LISTED: usize = 25;
/// What comes before the things that weren't taken back.
const KEPT: &str = "This stayed, because it was changed since:";

pub(super) const TOOL: Tool = Tool {
    name: "history",
    title: "Earlier versions",
    about: "\
Every change is kept, with who made it. Alone it lists the latest ones. `undo` takes back your own \
last change and `redo` makes it again; with a `version` from the list, `undo` takes back just that \
change, and everything since stays. `name` marks how the design is now, so that it is easy to find \
and is kept for good: do that before big changes. `restore` makes the design as it was at a version, \
as a change of its own. `read` and `screenshot` can show an earlier version without bringing it \
back.",
    takes: r#"{
  "type": "object",
  "required": ["file"],
  "properties": {
    "file": {"type": "string", "description": "The design: a path to a .zob file, or the name of one that is open"},
    "action": {"type": "string", "enum": ["list", "undo", "redo", "name", "restore"]},
    "steps": {"type": "number", "description": "How many changes to undo or redo. 1 without this"},
    "whose": {"type": "string", "description": "Undo somebody else's last change instead. Only when the user asks for it"},
    "name": {"type": "string", "description": "What to call the version, for `name`"},
    "version": {"type": "number", "description": "The version to restore, to undo by itself or to name"},
    "before": {"type": "number", "description": "List the versions before this one"},
    "count": {"type": "number", "description": "How many to list"}
  }
}"#,
    only_reads: false,
    run: Run::OnDesign(run),
};

fn run(agent: &Agent, design: &Design, args: &mut Args) -> Answer<Reply> {
    let revision = |number: usize| u64::try_from(number).unwrap_or(u64::MAX);
    match args.text(&["action"])?.as_deref() {
        None | Some("list") => {
            let before = args.count(&["before"])?.map(revision);
            let most = args.count(&["count", "limit", "most"])?.unwrap_or(LISTED);
            Ok(list(design, before, most.clamp(1, 200)))
        }
        Some("undo") => {
            if let Some(wanted) = args.count(&["version", "revision"])? {
                return take_back(agent, design, revision(wanted));
            }
            let steps = args.count(&["steps", "count"])?.unwrap_or(1).clamp(1, 100);
            let whose = args.text(&["whose", "by"])?;
            let whose = whose.map(|name| author(agent, design, &name)).transpose()?;
            let me = agent.author();
            Ok(repeat(
                steps,
                "Took back",
                "There is nothing to take back",
                || match &whose {
                    Some(whose) if whose != me => design.take_back(me, whose),
                    _ => design.undo(me),
                },
            ))
        }
        Some("redo") => {
            let steps = args.count(&["steps", "count"])?.unwrap_or(1).clamp(1, 100);
            Ok(repeat(
                steps,
                "Made again",
                "There is nothing to make again",
                || design.redo(agent.author()),
            ))
        }
        Some("name") => {
            let name = args.need(&["name"], "what to call the version")?;
            let wanted = args.count(&["version", "revision"])?.map(revision);
            let named = match wanted {
                Some(wanted) => design.name_version_at(agent.author(), wanted, &name),
                None => design.name_version(agent.author(), &name),
            };
            let named = named.map_err(|error| error.to_string())?;
            Ok(Reply::text(format!(
                "Version {} is called \"{}\" now",
                named.revision, named.name
            )))
        }
        Some("restore") => {
            let wanted = args.count(&["version", "revision"])?;
            let wanted = wanted.map(revision).ok_or_else(|| {
                "`version` is missing. `history` alone lists the versions there are".to_owned()
            })?;
            let done = design.restore(agent.author(), wanted).map_err(why)?;
            Ok(Reply::text(done.made.map_or_else(
                || format!("The design is as it was at version {wanted} already"),
                |made| {
                    format!(
                        "The design is as it was at version {wanted}. This is version {}, and \
                         `undo` takes it back",
                        made.note.revision
                    )
                },
            )))
        }
        Some(other) => Err(format!(
            "`action` is list, undo, redo, name or restore, not `{other}`"
        )),
    }
}

fn why(error: NotMade<Lost>) -> String {
    match error {
        NotMade::Failed(lost) => lost.to_string(),
        NotMade::Stopped(stopped) => stopped.to_string(),
    }
}

/// Takes back one change from the list.
fn take_back(agent: &Agent, design: &Design, version: u64) -> Answer<Reply> {
    let done = design.revert(agent.author(), version..=version);
    let done = done.map_err(why)?;
    let mut reply = Reply::default();
    match done.made {
        Some(made) => reply.say(&format!(
            "{}. This is version {}",
            made.note.what, made.note.revision
        )),
        None => reply.say(&format!(
            "Nothing changed: there is nothing left of version {version} to take back"
        )),
    }
    reply.list(KEPT, done.kept.iter().take(20));
    Ok(reply)
}

/// Undoes or redoes a few steps, and says what they were.
fn repeat(
    steps: usize,
    verb: &str,
    nothing: &str,
    mut step: impl FnMut() -> Option<Undone>,
) -> Reply {
    let mut reply = Reply::default();
    for _ in 0..steps {
        let Some(undone) = step() else { break };
        reply.say(&format!(
            "{verb}: {}. This is version {}",
            undone.made.note.what, undone.made.note.revision
        ));
        reply.list(KEPT, undone.kept.iter().take(20));
    }
    if reply.parts.is_empty() {
        reply.say(nothing);
    }
    reply
}

/// Somebody who changed the design, by what they are called.
fn author(agent: &Agent, design: &Design, name: &str) -> Answer<Author> {
    let is = |author: &Author| {
        let called = author.to_string();
        called.eq_ignore_ascii_case(name)
            || (author.is_user() && matches!(name, "user" | "me" | "you"))
    };
    let versions = design.history(None, 500).into_iter();
    let mut found: Vec<Author> = Vec::new();
    for author in versions
        .filter_map(|version| version.note)
        .map(|note| note.by)
    {
        if !found.contains(&author) {
            found.push(author);
        }
    }
    if let Some(author) = found.iter().find(|author| is(author)) {
        return Ok(author.clone());
    }
    if is(agent.author()) {
        return Ok(agent.author().clone());
    }
    let names: Vec<_> = found.iter().map(ToString::to_string).collect();
    Err(format!(
        "nobody called \"{name}\" changed it lately. These did: {}",
        names.join(", ")
    ))
}

fn list(design: &Design, before: Option<u64>, most: usize) -> Reply {
    let mut reply = Reply::default();
    if before.is_none() {
        let named = design.named_versions();
        reply.list(
            "With names:",
            named
                .iter()
                .rev()
                .take(30)
                .map(|named| format!("{} \"{}\", {}", named.revision, named.name, when(named.at))),
        );
    }
    let versions = design.history(before, most);
    reply.list("Latest first:", versions.iter().map(line));
    if versions.len() == most
        && let Some(last) = versions.last()
    {
        reply.say(&format!(
            "`before: {}` lists the ones before",
            last.revision
        ));
    }
    if reply.parts.is_empty() {
        reply.say("Nothing has been changed yet");
    }
    reply
}

fn line(version: &Version) -> String {
    let mut parts = vec![version.revision.to_string(), when(version.at)];
    if let Some(note) = &version.note {
        parts.push(format!("{}: {}", note.by, note.says()));
    }
    if let Some(name) = &version.name {
        parts.push(format!("called \"{name}\""));
    }
    parts.join(", ")
}
