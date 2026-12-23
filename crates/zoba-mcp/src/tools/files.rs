//
//  Zoba
//  files.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Lets an agent find, open, make and save designs.

use std::{
    collections::VecDeque,
    fs,
    path::{Path as FilePath, PathBuf},
    time::{Duration, Instant},
};

use zoba_engine::Design;

use super::{Run, Tool, count, read::overview};
use crate::{
    Agent, Reply,
    args::{Answer, Args},
};

/// How long to look through a project for designs.
const PATIENCE: Duration = Duration::from_secs(2);

/// The most designs that are listed.
const MOST: usize = 60;

/// Folders that never have designs in them, and take long to look through.
const SKIPPED: [&str; 10] = [
    "node_modules",
    "target",
    "build",
    "dist",
    "Pods",
    "DerivedData",
    "vendor",
    "venv",
    "__pycache__",
    "Library",
];

pub(super) const TOOL: Tool = Tool {
    name: "files",
    title: "Designs",
    about: "\
Finds, opens, makes and saves designs. Alone it lists the designs that are open, those in the \
project's folder, and those that were open lately. With `file` it opens one and says what is in it; \
other tools open a design by themselves too. `new` makes one. Everything is saved within seconds of \
a change, so `save` is only needed when the file has to be up to date right now, such as before it \
is committed to git. Each agent can work on its own design, and several can work on the same one.",
    takes: r#"{
  "type": "object",
  "properties": {
    "action": {"type": "string", "enum": ["list", "open", "new", "save", "close"]},
    "file": {"type": "string", "description": "A path to a .zob file, or the name of a design that is open"},
    "name": {"type": "string", "description": "What to call a new design. Its file's name without this"}
  }
}"#,
    only_reads: false,
    run: Run::Alone(run),
};

fn run(agent: &Agent, args: &mut Args) -> Answer<Reply> {
    let action = args.text(&["action"])?;
    let file = args.text(&["file", "path", "filePath", "design"])?;
    let need = || {
        file.clone()
            .ok_or_else(|| "`file` is missing: the path of a .zob file".to_owned())
    };
    match action.as_deref() {
        None if file.is_none() => Ok(list(agent)),
        Some("list") => Ok(list(agent)),
        None | Some("open") => {
            let design = agent.open(&need()?)?;
            let mut reply = Reply::default();
            overview(agent, &design, &mut reply);
            agent.tell_news(&design, &mut reply);
            Ok(reply)
        }
        Some("new" | "create") => {
            let path = agent.place(&need()?);
            let name = args.text(&["name", "title"])?;
            let engine = agent.desk().engine();
            let design = engine
                .create(&path, name.as_deref(), agent.author())
                .map_err(|error| error.to_string())?;
            let doc = design.now().doc;
            let page = doc.pages().first().map(|page| page.id.to_string());
            Ok(Reply::text(format!(
                "Made {}. Its page is \"{}\" ({})",
                design.path().display(),
                doc.pages().first().map_or("", |page| &page.name),
                page.unwrap_or_default()
            )))
        }
        Some("save") => {
            let design = agent.open(&need()?)?;
            design.save().map_err(|error| error.to_string())?;
            let mut reply = Reply::text(format!("{} is saved.", design.path().display()));
            agent.tell_news(&design, &mut reply);
            Ok(reply)
        }
        Some("close") => {
            let design = agent.open(&need()?)?;
            let engine = agent.desk().engine();
            engine
                .close(&design, agent.author())
                .map_err(|error| error.to_string())?;
            Ok(Reply::text(format!(
                "Closed {}. Everything in it is saved.",
                design.path().display()
            )))
        }
        Some(other) => Err(format!(
            "`action` is list, open, new, save or close, not `{other}`"
        )),
    }
}

fn list(agent: &Agent) -> Reply {
    let engine = agent.desk().engine();
    let open = engine.designs();
    let front = engine.front();
    let mut reply = Reply::default();
    let lines = open.iter().map(|design| {
        let doc = design.now().doc;
        let mut about = vec![format!(
            "{} \"{}\", {}",
            design.path().display(),
            doc.name(),
            count(doc.layer_count(), "layer")
        )];
        if front.as_ref() == Some(design) {
            about.push("The user is looking at it".to_owned());
        }
        about.extend(workers(agent, design));
        about.join(". ")
    });
    reply.list("Open:", lines);
    let is_open = |path: &FilePath| open.iter().any(|design| design.path() == path);
    if let Some(project) = agent.project() {
        let found = designs_in(project);
        let lines = found.iter().filter(|path| !is_open(path)).map(|path| {
            let name = path.strip_prefix(project).unwrap_or(path).display();
            if path.extension().is_some_and(|ending| ending == "pen") {
                format!("{name}, made with Pen. `import` makes a .zob of it")
            } else {
                name.to_string()
            }
        });
        reply.list(&format!("In {}:", project.display()), lines);
    }
    let recent = engine.recent().into_iter();
    let recent = recent.filter(|known| !is_open(&known.path)).take(15);
    reply.list(
        "Open before:",
        recent.map(|known| format!("{} \"{}\"", known.path.display(), known.name)),
    );
    if reply.parts.is_empty() {
        reply.say("There are no designs yet. `files` with `action: \"new\"` makes one");
    }
    reply
}

/// What others are doing in a design right now.
pub(super) fn workers(agent: &Agent, design: &Design) -> Vec<String> {
    let doc = design.now().doc;
    let others = design.workers().into_iter();
    let others = others.filter(|worker| worker.who != *agent.author());
    others
        .map(|worker| {
            let on = worker.on.iter().map(|id| doc.called(&(*id).into()));
            let on = on.collect::<Vec<_>>().join(", ");
            if on.is_empty() {
                format!("{} is working in it: {}", worker.who, worker.what)
            } else {
                format!("{} is working on {on}: {}", worker.who, worker.what)
            }
        })
        .collect()
}

/// The designs in a folder and what is in it, the nearest first.
fn designs_in(folder: &FilePath) -> Vec<PathBuf> {
    let until = Instant::now() + PATIENCE;
    let mut waiting = VecDeque::from([folder.to_owned()]);
    let mut found = Vec::new();
    while let Some(folder) = waiting.pop_front() {
        if Instant::now() > until || found.len() >= MOST {
            break;
        }
        let Ok(entries) = fs::read_dir(&folder) else {
            continue;
        };
        let mut entries: Vec<_> = entries.flatten().collect();
        entries.sort_by_key(fs::DirEntry::file_name);
        for entry in entries {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            let path = entry.path();
            // Links aren't followed, so this never goes in circles.
            let is_folder = entry.file_type().is_ok_and(|kind| kind.is_dir());
            if is_folder {
                if !name.starts_with('.') && !SKIPPED.contains(&&*name) {
                    waiting.push_back(path);
                }
            } else if path
                .extension()
                .is_some_and(|ending| ending == "zob" || ending == "pen")
            {
                found.push(path);
            }
        }
    }
    found.truncate(MOST);
    found
}
