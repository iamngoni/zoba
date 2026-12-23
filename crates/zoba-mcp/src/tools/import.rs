//
//  Zoba
//  import.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Lets an agent bring in designs made with Pen.

use super::{Run, Tool, read::overview};
use crate::{
    Agent, Reply,
    args::{Answer, Args},
};

/// The most notes about what came out different.
const MOST: usize = 30;

pub(super) const TOOL: Tool = Tool {
    name: "import",
    title: "Bring in a Pen file",
    about: "\
Makes a .zob design from a .pen file, with its pages, components, variables, pictures, scripts and \
shaders. The .pen file stays as it is. The new design goes next to it unless `to` says where, and \
is open afterwards. The answer lists what came out different.",
    takes: r#"{
  "type": "object",
  "required": ["from"],
  "properties": {
    "from": {"type": "string", "description": "The .pen file"},
    "to": {"type": "string", "description": "The .zob file to make"}
  }
}"#,
    only_reads: false,
    run: Run::Alone(run),
};

fn run(agent: &Agent, args: &mut Args) -> Answer<Reply> {
    let from = agent.place(&args.need(&["from", "file", "path"], "the .pen file")?);
    if from.extension().is_none_or(|ending| ending != "pen") {
        return Err(format!("{} isn't a .pen file", from.display()));
    }
    let to = args.text(&["to", "output"])?.map(|to| agent.place(&to));
    let brought = agent
        .desk()
        .bring_in(&from, to.as_deref(), agent.author())
        .map_err(|error| error.to_string())?;
    let mut reply = Reply::text(format!("Made {}.", brought.design.path().display()));
    let path = |path: &std::path::PathBuf| path.display().to_string();
    reply.list("Its libraries:", brought.libraries.iter().map(path));
    reply.list(
        "These libraries were there already, and stay as they are:",
        brought.kept.iter().map(path),
    );
    let notes = &brought.report.notes;
    reply.list("What came out different:", notes.iter().take(MOST));
    if notes.len() > MOST {
        reply.say(&format!("… and {} more", notes.len() - MOST));
    }
    reply.say("");
    overview(agent, &brought.design, &mut reply);
    Ok(reply)
}
