//
//  Zoba
//  check.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tells an agent what looks wrong.

use serde_json::{Value as Json, json};
use zoba_doc::Document;
use zoba_engine::Design;
use zoba_file::{Name, Path};
use zoba_view::{Finding, Problem, Weight};

use super::{Run, Tool, count, layers, tops};
use crate::{
    Agent, Reply,
    args::{Answer, Args},
    camera::Camera,
    easel::lost,
};

/// The most mistakes that are listed of each kind.
const MOST: usize = 40;

/// The most mistakes that are listed for each other theme.
const MOST_IN_THEME: usize = 15;

/// The most things that nothing uses and that get a line each. A look brings
/// more variables than a design needs at first.
const APART: usize = 3;

/// The most other themes that are looked at.
const THEMES: usize = 4;

pub(super) const TOOL: Tool = Tool {
    name: "check",
    title: "Look for mistakes",
    about: "\
Looks for what is wrong: text that is cut off, sticks out or runs into other text, words that can \
hardly be read, layers outside their frame or without a size, things that are almost lined up, \
missing components, variables, pictures and fonts, and scripts that fail. Without `layers` it looks \
at the whole design, and in every theme it has, such as dark mode. `edit` does this for what it \
changed by itself, in the usual theme. What is under \"Maybe\" can be meant that way, so look at a \
picture before you change it.",
    takes: r#"{
  "type": "object",
  "required": ["file"],
  "properties": {
    "file": {"type": "string", "description": "The design: a path to a .zob file, or the name of one that is open"},
    "layers": {"type": "array", "items": {"type": "string"}, "description": "Screens or pages to look at, by ID or name"},
    "theme": {"description": "Look only in this theme, such as {\"mode\": \"dark\"}", "anyOf": [{"type": "string"}, {"type": "object"}]}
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
    let tops = tops(&doc, &layers);
    // A layer inside a screen only wants to hear about itself.
    let inside: Vec<&Path> = layers
        .iter()
        .filter(|path| !path.as_id().is_some_and(|id| tops.contains(&id)))
        .filter(|path| doc.page(path.first()).is_none())
        .collect();
    let is_about = |finding: &Finding| {
        inside.is_empty()
            || inside.len() < layers.len()
            || finding.places.iter().any(|spot| {
                inside.iter().any(|path| {
                    spot.path.starts_with(path) || doc.is_inside(spot.path.first(), path.first())
                })
            })
    };
    let look_in = |theme: Option<&Json>| -> Answer<Vec<Finding>> {
        let view = camera.settled(&layers, theme)?;
        let mut found = view.check(&tops, &around.look());
        found.retain(is_about);
        Ok(found)
    };
    let theme = args.take_whole(&["theme"]);
    let view = camera.settled(&layers, None)?;
    let mut found = look_in(theme.as_ref())?;
    let mut unused = Vec::new();
    if is_all {
        let left = view.leftovers();
        if left.len() > APART {
            unused = together(&left);
        } else {
            found.extend(left);
        }
    }
    let mut elsewhere = Vec::new();
    if theme.is_none() {
        for (name, theme) in other_themes(&doc) {
            let mut own = look_in(Some(&theme))?;
            own.retain(|finding| finding.weight() != Weight::Maybe && !found.contains(finding));
            elsewhere.push((name, own));
        }
    }
    let mut reply = Reply::default();
    let easel = agent.desk().easel();
    let is_meant = |path: &Path| {
        doc.top_of(path.first())
            .is_some_and(|top| tops.contains(&top))
    };
    let lost = lost(design, easel).into_iter();
    let lost: Vec<_> = lost
        .filter(|own| is_all || own.places.iter().any(is_meant))
        .collect();
    reply.list(
        "Only stand-ins, whose pictures never came. Ask for them again, or for others:",
        lost.iter().map(|own| &own.words),
    );
    let coming = easel.under_way(design).into_iter();
    reply.list("Still on their way:", coming.map(|(_, title)| title));
    let is_fine = found.is_empty() && lost.is_empty() && unused.is_empty();
    if is_fine && elsewhere.iter().all(|(_, own)| own.is_empty()) {
        let themes: Vec<_> = elsewhere.iter().map(|(name, _)| name.as_str()).collect();
        let themes = if themes.is_empty() {
            String::new()
        } else {
            format!(", also in {}", themes.join(" and "))
        };
        reply.say(&format!(
            "Nothing looks wrong in {}{themes}. A picture still shows more than this can see.",
            count(tops.len(), "layer")
        ));
        return Ok(reply);
    }
    for (weight, heading) in [
        (Weight::Broken, "Broken"),
        (Weight::Likely, "Probably wrong"),
        (Weight::Maybe, "Maybe"),
    ] {
        let own = found.iter().filter(|finding| finding.weight() == weight);
        let mut own: Vec<String> = own.map(ToString::to_string).collect();
        if weight == Weight::Maybe {
            own.splice(0..0, std::mem::take(&mut unused));
        }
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
    for (name, own) in elsewhere.iter().filter(|(_, own)| !own.is_empty()) {
        reply.list(
            &format!("Only in {name} ({}):", own.len()),
            own.iter().take(MOST_IN_THEME),
        );
        if own.len() > MOST_IN_THEME {
            reply.say(&format!(
                "… and {} more. Give `theme` to see them all",
                own.len() - MOST_IN_THEME
            ));
        }
    }
    Ok(reply)
}

/// What nothing uses, all variables on one line and all pictures on another.
fn together(left: &[Finding]) -> Vec<String> {
    let mut lines = Vec::new();
    let vars = left.iter().filter_map(|own| match &own.problem {
        Problem::UnusedVariable(name) => Some(format!("`${name}`")),
        _ => None,
    });
    let assets = left.iter().filter_map(|own| match &own.problem {
        Problem::UnusedAsset(id) => Some(format!("`{id}`")),
        _ => None,
    });
    let vars: Vec<String> = vars.collect();
    let assets: Vec<String> = assets.collect();
    for (what, all) in [("follows", vars), ("shows", assets)] {
        match &all[..] {
            [] => {}
            [one] => lines.push(format!("nothing {what} {one}")),
            all => lines.push(format!(
                "nothing {what} these {}: {}",
                all.len(),
                all.join(", ")
            )),
        }
    }
    lines
}

/// The themes a design has besides the usual one, each with its name for
/// people. Only those that change something.
fn other_themes(doc: &Document) -> Vec<(String, Json)> {
    let matters = |axis: &Name, value: &Name| {
        let mut themes = doc.vars().iter().flat_map(|var| &var.when);
        themes.any(|(theme, _)| theme.0.get(axis) == Some(value))
    };
    let axes = doc.axes().iter().flat_map(|axis| {
        let others = axis.values.iter().skip(1);
        others.map(|value| (&axis.name, value))
    });
    axes.filter(|(axis, value)| matters(axis, value))
        .take(THEMES)
        .map(|(axis, value)| {
            let theme = json!({axis.to_string(): value.to_string()});
            (format!("{axis} {value}"), theme)
        })
        .collect()
}
