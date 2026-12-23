//
//  Zoba
//  check.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tells an agent what looks wrong.

use zoba_engine::Design;
use zoba_file::Path;
use zoba_view::Weight;

use super::{Run, Tool, count, layers, tops};
use crate::{
    Agent, Reply,
    args::{Answer, Args},
    camera::Camera,
};

/// The most mistakes that are listed of each kind.
const MOST: usize = 40;

pub(super) const TOOL: Tool = Tool {
    name: "check",
    title: "Look for mistakes",
    about: "\
Looks for what is wrong: text that is cut off, sticks out or runs into other text, words that can \
hardly be read, layers outside their frame or without a size, things that are almost lined up, \
missing components, variables, pictures and fonts, and scripts that fail. Without `layers` it looks \
at the whole design. `edit` does this for what it changed by itself. What is under \"Maybe\" can be \
meant that way, so look at a picture before you change it.",
    takes: r#"{
  "type": "object",
  "required": ["file"],
  "properties": {
    "file": {"type": "string", "description": "The design: a path to a .zob file, or the name of one that is open"},
    "layers": {"type": "array", "items": {"type": "string"}, "description": "Screens or pages to look at, by ID or name"}
  }
}"#,
    only_reads: true,
    run: Run::OnDesign(run),
};

fn run(agent: &Agent, design: &Design, args: &mut Args) -> Answer<Reply> {
    let doc = design.now().doc;
    let mut layers = layers(&doc, args)?;
    let is_all = layers.is_empty();
    if is_all {
        layers = doc.pages().iter().map(|page| page.id.into()).collect();
    }
    let around = agent.desk().surroundings(design);
    let views = agent.desk().views(design);
    let camera = Camera {
        views: &views,
        doc: &doc,
        around: &around,
        page: doc.id(),
    };
    let view = camera.settled(&layers, None)?;
    let tops = tops(&doc, &layers);
    let mut found = view.check(&tops, &around.look());
    // A layer inside a screen only wants to hear about itself.
    let inside: Vec<&Path> = layers
        .iter()
        .filter(|path| !path.as_id().is_some_and(|id| tops.contains(&id)))
        .filter(|path| doc.page(path.first()).is_none())
        .collect();
    if !inside.is_empty() && inside.len() == layers.len() {
        found.retain(|finding| {
            finding.places.iter().any(|spot| {
                inside.iter().any(|path| {
                    spot.path.starts_with(path) || doc.is_inside(spot.path.first(), path.first())
                })
            })
        });
    }
    if is_all {
        found.extend(view.leftovers());
    }
    let mut reply = Reply::default();
    if found.is_empty() {
        reply.say(&format!(
            "Nothing looks wrong in {}. A picture still shows more than this can see.",
            count(tops.len(), "layer")
        ));
        return Ok(reply);
    }
    for (weight, heading) in [
        (Weight::Broken, "Broken"),
        (Weight::Likely, "Probably wrong"),
        (Weight::Maybe, "Maybe"),
    ] {
        let own: Vec<_> = found
            .iter()
            .filter(|finding| finding.weight() == weight)
            .collect();
        if own.is_empty() {
            continue;
        }
        reply.list(
            &format!("{heading} ({}):", own.len()),
            own.iter().take(MOST),
        );
        if own.len() > MOST {
            reply.say(&format!(
                "… and {} more. Give `layers` to see those of some screens",
                own.len() - MOST
            ));
        }
    }
    Ok(reply)
}
