//
//  Zoba
//  export.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Lets an agent write layers as files.

use zoba_engine::Design;

use super::{Run, Tool, layers, page_in_sight, version};
use crate::{
    Agent, Reply,
    args::{Answer, Args},
    camera::Camera,
    export::{Asked, show, write},
};

pub(super) const TOOL: Tool = Tool {
    name: "export",
    title: "Export layers and variables",
    about: "\
Writes layers as files: png, jpeg, webp, svg or pdf. Several layers, or a page with several screens, go \
in a folder with a file for each, named after the layer. A pdf has a page for each layer instead. \
Pictures are see-through where the layer is, and twice as big as the layer unless `scale` says \
otherwise. Without `layers` it writes the design's variables as code, in every theme: css, tailwind, \
dart, swift or rust. Whatever is text comes back in the reply when there is no `to`.",
    takes: r#"{
  "type": "object",
  "required": ["file"],
  "properties": {
    "file": {"type": "string", "description": "The design: a path to a .zob file, or the name of one that is open"},
    "version": {"type": "number", "description": "See an earlier version, from `history`"},
    "layers": {"type": "array", "items": {"type": "string"}, "description": "Layers or pages, by ID, path or name. Leave it out for the design's variables"},
    "to": {"type": "string", "description": "The file to write, or the folder when there are several"},
    "format": {"type": "string", "enum": ["png", "jpeg", "webp", "svg", "pdf", "css", "tailwind", "dart", "swift", "rust"], "description": "Not needed when `to` ends with it"},
    "scale": {"description": "Pixels to a unit: 2 without it. A list such as [1, 2, 3] writes one file for each", "anyOf": [{"type": "number"}, {"type": "array", "items": {"type": "number"}}]},
    "quality": {"type": "number", "description": "For jpeg and webp, from 1 to 100: 90 without it"},
    "background": {"type": "string", "description": "A colour to put behind it"},
    "theme": {"description": "The theme to write it in, such as {\"mode\": \"dark\"}", "anyOf": [{"type": "string"}, {"type": "object"}]},
    "shadows": {"type": "boolean", "description": "Make room for shadows that fall outside the layer"},
    "words": {"type": "boolean", "description": "Keep an svg's text as text, which needs its fonts to be there. Without it, text is drawn as shapes"}
  }
}"#,
    only_reads: false,
    run: Run::OnDesign(run),
};

fn run(agent: &Agent, design: &Design, args: &mut Args) -> Answer<Reply> {
    let doc = version(design, args)?;
    let layers = layers(&doc, args)?;
    let asked = Asked::read(args, |path| agent.place(path))?;
    let views = agent.desk().views(design);
    let camera = Camera {
        views: &views,
        doc: &doc,
        around: &agent.desk().surroundings(design),
        page: page_in_sight(design, &doc),
    };
    let done = asked.make(&camera, &layers)?;
    let mut reply = Reply::default();
    if asked.is_shown {
        reply.say(&show(&done.files));
    } else {
        reply.list("Written:", write(&done.files)?);
    }
    reply.list("What to know:", done.notes);
    Ok(reply)
}
