//
//  Zoba
//  selection.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tells an agent what the user is looking at.

use super::{Run, Tool, files::workers};
use crate::{
    Agent, Reply,
    args::{Answer, Args},
    say::{Boxes, Lines, Show},
};

/// The most selected layers that are shown.
const MOST: usize = 60;

pub(super) const TOOL: Tool = Tool {
    name: "selection",
    title: "What the user sees",
    about: "\
Says what the user is looking at: the design in front, the page, the part of it that is in view, and \
the layers they have selected. Use it when they say \"this\", \"here\" or \"the selected one\". It \
also says who else is working in the design.",
    takes: r#"{
  "type": "object",
  "properties": {
    "file": {"type": "string", "description": "A design to ask about. The one in front of the user without this"}
  }
}"#,
    only_reads: true,
    run: Run::Alone(run),
};

fn run(agent: &Agent, args: &mut Args) -> Answer<Reply> {
    let engine = agent.desk().engine();
    let design = match args.text(&["file", "path", "design"])? {
        Some(file) => agent.open(&file)?,
        None => match engine.front() {
            Some(front) => agent.open(&front.path().to_string_lossy())?,
            None => {
                return Ok(Reply::text(
                    "The user has no design in front of them. `files` lists the designs there are",
                ));
            }
        },
    };
    let doc = design.now().doc;
    let selection = design.selection();
    let mut reply = Reply::text(format!("{} \"{}\"", design.path().display(), doc.name()));
    let page = selection.page.and_then(|page| doc.page(page));
    if let Some(page) = page {
        reply.say(&format!("On page \"{}\" ({})", page.name, page.id));
    }
    if let Some(view) = selection.view {
        let near = |value: f64| value.round() + 0.0;
        reply.say(&format!(
            "In view: {}×{} at {},{}, at {}%",
            near(view.w),
            near(view.h),
            near(view.x),
            near(view.y),
            near(view.zoom * 100.0)
        ));
    }
    let there = selection.layers.iter();
    let there = there.filter(|path| doc.layer(path.first()).is_some());
    let layers: Vec<_> = there.cloned().collect();
    if layers.is_empty() {
        reply.say("Nothing is selected");
    } else {
        let view = agent.desk().views(&design).of(&doc);
        let shown = &layers[..layers.len().min(MOST)];
        let boxes = Boxes::in_view(&view, shown);
        let mut lines = Lines::new(&doc, Some(&boxes), MOST);
        let show = Show {
            depth: Some(0),
            ..Show::default()
        };
        for path in shown {
            // A part that has gone since isn't selected any more.
            if let Ok(map) = show.read(&doc, path) {
                lines.add(map, 0);
            }
        }
        reply.say("Selected:");
        reply.say(&lines.finish().join("\n"));
        if layers.len() > shown.len() {
            reply.say(&format!("… and {} more", layers.len() - shown.len()));
        }
    }
    for worker in workers(agent, &design) {
        reply.say(&worker);
    }
    agent.tell_news(&design, &mut reply);
    Ok(reply)
}
