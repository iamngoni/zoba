//
//  Zoba
//  read.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Lets an agent read a design.

use serde_json::Value as Json;
use zoba_doc::{Document, Draft};
use zoba_engine::Design;
use zoba_file::{Layer, Path, Var, VarValue};

use super::{Run, Tool, count, layers};
use crate::{
    Agent, Reply,
    args::{Answer, Args, short},
    say::{Boxes, Lines, Show, box_text},
};

/// The most layers that are listed at once.
const MOST: usize = 400;

/// The most letters that layers take, unless somebody says how deep to go.
/// This leaves room for what comes with every reply.
const LETTERS: usize = crate::reply::MOST - 8_000;

/// The most variables, components and screens an overview lists.
const LISTED: usize = 150;

pub(super) const TOOL: Tool = Tool {
    name: "read",
    title: "Read a design",
    about: "\
Reads a design. With only `file` it gives an overview: pages with their screens, components, \
variables and themes. With `layers` it gives each layer on a line of its own, indented by what it is \
in, as the JSON that `edit` takes, then where it is and how big it turned out. It goes as deep as \
fits, unless `depth` says how deep. `find` lists the layers that fit, such as \"Bill row\", \
{\"text\": \"/rent/i\"}, {\"type\": \"text\", \"size\": 12} or {\"var\": \"accent\"}. To work \
something out from many layers, use `walk` in `edit` instead of reading them all.",
    takes: r#"{
  "type": "object",
  "required": ["file"],
  "properties": {
    "file": {"type": "string", "description": "The design: a path to a .zob file, or the name of one that is open"},
    "layers": {"type": "array", "items": {"type": "string"}, "description": "Layers or pages, by ID, path or name"},
    "find": {"description": "A name, or an object with what the layers have: name, text, type, of, var, asset, component, in, limit, or any key", "anyOf": [{"type": "string"}, {"type": "object"}]},
    "depth": {"type": "number", "description": "How many levels of what is inside"},
    "inside": {"type": "boolean", "description": "Show what uses of components are made of, with the paths of their parts"},
    "values": {"type": "boolean", "description": "Show what variables stand for instead of their names"},
    "version": {"type": "number", "description": "Read an earlier version, from `history`"}
  }
}"#,
    only_reads: true,
    run: Run::OnDesign(run),
};

fn run(agent: &Agent, design: &Design, args: &mut Args) -> Answer<Reply> {
    let (doc, _) = super::version(design, args)?;
    let paths = layers(&doc, args)?;
    let found = args.take_whole(&["find", "query", "search"]);
    let show = Show {
        depth: args.count(&["depth"])?,
        inside: args.flag(&["inside", "resolveInstances"])?.unwrap_or(false),
        values: args.flag(&["values", "resolveVariables"])?.unwrap_or(false),
    };
    let mut reply = Reply::default();
    if let Some(wanted) = found {
        find(agent, design, &doc, &paths, wanted, show, &mut reply)?;
    } else if paths.is_empty() {
        overview_of(agent, design, &doc, &mut reply);
    } else {
        let view = agent.desk().views(design).of(&doc);
        let boxes = Boxes::in_view(&view, &paths);
        let to = |depth: Option<usize>| -> Answer<Lines<'_>> {
            let show = Show { depth, ..show };
            let mut lines = Lines::new(&doc, Some(&boxes), MOST);
            for path in &paths {
                lines.add(show.read(&doc, path)?, 0);
            }
            Ok(lines)
        };
        // Everything if it fits, and otherwise as many levels as do.
        let depth = show.depth;
        let deep = depth.or_else(|| fitting(&doc, &paths, show.inside));
        let mut lines = to(deep)?;
        if depth.is_none() && lines.letters() > LETTERS {
            lines = to(Some(lines.levels_within(LETTERS).saturating_sub(1)))?;
        }
        reply.say(&lines.finish().join("\n"));
    }
    Ok(reply)
}

/// How deep to go so that there aren't too many layers. `None` is all the
/// way.
fn fitting(doc: &Document, paths: &[Path], inside: bool) -> Option<usize> {
    let mut levels: Vec<usize> = Vec::new();
    let mut add = |depth: usize| {
        if levels.len() <= depth {
            levels.resize(depth + 1, 0);
        }
        levels[depth] += 1;
    };
    for path in paths {
        if inside || path.as_id().is_none() {
            let whole = zoba_doc::expand(doc, path.first());
            if let Some(part) = whole.as_ref().and_then(|whole| whole.find(path)) {
                deep(part, 0, &mut add);
            }
            continue;
        }
        add(0);
        doc.walk(path, &mut |_, depth| {
            add(depth + 1);
            true
        });
    }
    let mut sum = 0;
    let all = levels.len();
    let most = levels
        .iter()
        .take_while(|level| {
            sum += **level;
            sum <= MOST
        })
        .count();
    (most < all).then(|| most.saturating_sub(1))
}

fn deep(part: &zoba_doc::Part<'_>, depth: usize, add: &mut impl FnMut(usize)) {
    add(depth);
    for child in &part.children {
        deep(child, depth + 1, add);
    }
}

fn find(
    agent: &Agent,
    design: &Design,
    doc: &Document,
    within: &[Path],
    mut wanted: Json,
    show: Show,
    reply: &mut Reply,
) -> Answer<()> {
    // Some programs write objects as text.
    if let Json::String(text) = &wanted
        && let Ok(map @ Json::Object(_)) = serde_json::from_str(text)
    {
        wanted = map;
    }
    let mut draft = Draft::new(doc);
    let mut found = draft.find_all(&wanted).map_err(|error| error.what)?;
    if !within.is_empty() {
        found.retain(|path| {
            within.iter().any(|around| {
                path.starts_with(around) || doc.is_inside(path.first(), around.first())
            })
        });
    }
    if found.is_empty() {
        reply.say(&format!("No layer fits {}.", short(&wanted)));
        return Ok(());
    }
    let shown = &found[..found.len().min(MOST)];
    let view = agent.desk().views(design).of(doc);
    let boxes = Boxes::in_view(&view, shown);
    let show = Show {
        depth: show.depth.or(Some(0)),
        ..show
    };
    let mut lines = Lines::new(doc, Some(&boxes), MOST);
    for path in shown {
        lines.add(show.read(doc, path)?, 0);
    }
    reply.say(&format!("{} fit:", count(found.len(), "layer")));
    reply.say(&lines.finish().join("\n"));
    if found.len() > shown.len() {
        reply.say(&format!("… and {} more", found.len() - shown.len()));
    }
    Ok(())
}

/// What is in a design, in as few words as it takes.
pub(super) fn overview(agent: &Agent, design: &Design, reply: &mut Reply) {
    overview_of(agent, design, &design.now().doc, reply);
}

fn overview_of(agent: &Agent, design: &Design, doc: &Document, reply: &mut Reply) {
    reply.say(&format!(
        "\"{}\" in {}, {}",
        doc.name(),
        design.path().display(),
        count(doc.layer_count(), "layer")
    ));
    let axes = doc.axes().iter();
    reply.list(
        "Themes:",
        axes.map(|axis| format!("{}: {}", axis.name, axis.values.join(", "))),
    );
    let libraries = doc.libraries().iter();
    reply.list(
        "Libraries:",
        libraries.map(|library| {
            let linked = doc.linked().get(&library.name);
            let what = linked.map_or("it can't be opened".to_owned(), |linked| {
                count(linked.components().len(), "component")
            });
            format!("{}: {}, {what}", library.name, library.file)
        }),
    );
    let vars = doc.vars();
    let listed = vars.iter().take(LISTED).map(|var| variable(var));
    reply.list(&format!("Variables ({}):", vars.len()), listed);
    if vars.len() > LISTED {
        reply.say(&format!("… and {} more", vars.len() - LISTED));
    }
    let components = doc.components();
    let named = components.iter().take(LISTED);
    let named = named.map(|layer| component(doc, layer));
    reply.list(&format!("Components ({}):", components.len()), named);
    if components.len() > LISTED {
        reply.say(&format!("… and {} more", components.len() - LISTED));
    }
    let view = agent.desk().views(design).of(doc);
    let mut left = LISTED;
    for page in doc.pages() {
        let tops = doc.children(&page.id.into());
        let heading = format!(
            "Page \"{}\" ({}), {}",
            page.name,
            page.id,
            count(tops.len(), "layer")
        );
        let laid = view.tops(&tops[..tops.len().min(left)]);
        let lines = laid.iter().map(|top| {
            let called = doc.called(&top.node.path);
            format!("{called} {}", box_text(&top.node.rect))
        });
        reply.say(&heading);
        for line in lines {
            reply.say(&format!("- {line}"));
        }
        if tops.len() > left {
            reply.say(&format!("… and {} more", tops.len() - left));
        }
        left = left.saturating_sub(tops.len()).max(20);
    }
    let open = doc.comments().filter(|comment| !comment.resolved).count();
    if open > 0 {
        reply.say(&format!(
            "{} waiting for an answer. `comments` shows them",
            count(open, "comment")
        ));
    }
}

fn variable(var: &Var) -> String {
    let value = |value: &VarValue| {
        let json = value.to_json();
        json.as_str().map_or_else(|| short(&json), str::to_owned)
    };
    let mut parts = vec![format!("{}: {}", var.name, value(&var.value))];
    for (theme, own) in &var.when {
        let theme = theme
            .0
            .iter()
            .map(|(axis, value)| format!("{axis} {value}"));
        let theme = theme.collect::<Vec<_>>().join(" and ");
        parts.push(format!("in {theme} {}", value(own)));
    }
    parts.extend(var.about.iter().map(ToString::to_string));
    parts.join(", ")
}

fn component(doc: &Document, layer: &Layer) -> String {
    let mut parts = vec![doc.called(&layer.id.into())];
    let map = layer.to_json();
    if let Some(Json::Object(props)) = map.get("props") {
        let names: Vec<_> = props.keys().map(String::as_str).collect();
        parts.push(format!("takes {}", names.join(", ")));
    }
    if let Some(Json::Object(variants)) = map.get("variants") {
        let axes = variants.iter().map(|(axis, values)| {
            let values = values.as_array().into_iter().flatten();
            let values: Vec<_> = values.filter_map(Json::as_str).collect();
            format!("{axis}: {}", values.join("|"))
        });
        parts.push(format!("variants {}", axes.collect::<Vec<_>>().join(", ")));
    }
    parts.extend(map.get("about").and_then(Json::as_str).map(str::to_owned));
    parts.join(", ")
}
