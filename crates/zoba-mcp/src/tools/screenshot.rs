//
//  Zoba
//  screenshot.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Shows an agent what a design looks like.

use std::time::Duration;

use zoba_engine::Design;

use super::{Run, Tool, page_in_sight, scene::Scene};
use crate::{
    Agent, Reply,
    args::{Answer, Args},
    camera::{Ask, Camera},
};

/// How long photos and the like get to arrive.
const PATIENCE: Duration = Duration::from_secs(10);

pub(super) const TOOL: Tool = Tool {
    name: "screenshot",
    title: "Take a picture",
    about: "\
Shows what layers look like: one picture for each. Without `layers` it shows the page the user is \
on. Look at every screen you made or changed before you say it is done, first whole and then the \
parts that matter with `size: \"detail\"`. `theme` shows a layer in another theme without changing \
it, such as {\"mode\": \"dark\"}.",
    takes: r#"{
  "type": "object",
  "required": ["file"],
  "properties": {
    "file": {"type": "string", "description": "The design: a path to a .zob file, or the name of one that is open"},
    "version": {"type": "number", "description": "See an earlier version, from `history`"},
    "layers": {"type": "array", "items": {"type": "string"}, "description": "Layers or pages, by ID, path or name"},
    "size": {"description": "\"overview\", \"detail\" for a closer look, or how many pixels the longest side may have. 1200 without it", "anyOf": [{"type": "string"}, {"type": "number"}]},
    "area": {"type": "object", "description": "Only a part of the layer, from its top left corner", "properties": {"x": {"type": "number"}, "y": {"type": "number"}, "w": {"type": "number"}, "h": {"type": "number"}}, "required": ["w", "h"]},
    "margin": {"type": "number", "description": "How much of what is around it to show too"},
    "alone": {"type": "boolean", "description": "Without what is behind it and over it"},
    "together": {"type": "boolean", "description": "All of the layers in one picture"},
    "theme": {"description": "The theme to see it in", "anyOf": [{"type": "string"}, {"type": "object"}]},
    "background": {"type": "string", "description": "A colour to put behind it, or \"none\""},
    "scale": {"type": "number", "description": "Exactly how many pixels a unit takes, instead of `size`"}
  }
}"#,
    only_reads: true,
    run: Run::OnDesign(run),
};

fn run(agent: &Agent, design: &Design, args: &mut Args) -> Answer<Reply> {
    let scene = Scene::read(agent, design, args, (true, PATIENCE))?;
    let ask = Ask::read(args)?;
    let views = agent.desk().views(design);
    let camera = Camera {
        views: &views,
        doc: &scene.doc,
        around: &agent.desk().surroundings(design),
        page: page_in_sight(design, &scene.doc),
    };
    let mut reply = Reply::default();
    camera.take(&scene.layers, &ask, &mut reply)?;
    scene.tell(&mut reply);
    Ok(reply)
}
