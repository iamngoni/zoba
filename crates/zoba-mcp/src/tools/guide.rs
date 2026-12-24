//
//  Zoba
//  guide.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tells an agent how to design what it was asked for.

use zoba_library::{Given, Guide, GuideShelf, Look, Ready, Sort};

use super::{Run, Tool, style};
use crate::{
    Agent, Reply,
    args::{Answer, Args},
    snippet::ready,
};

/// What anybody reads who makes something new: how to go about it before the
/// rest, and how to draw it after.
const FIRST: &str = "start";
const LAST: &str = "drawing";

/// How many guides of each kind a brief brings.
const JOBS: usize = 2;
const CRAFTS: usize = 2;

/// How many looks a brief brings.
const LOOKS: usize = 4;

pub(super) const TOOL: Tool = Tool {
    name: "guide",
    title: "How to design well",
    about: "\
What to know before you draw. Give it a `brief` when something new is to be made: it returns how to \
go about it, what that kind of thing needs, how to draw with `edit`, and the looks that fit. Do that \
once, before the first layer. Or ask for `topics` by name, such as type, colour, charts, components, \
layout, shaders or format, which has every key a layer can have. Alone it lists them all.",
    takes: r#"{
  "type": "object",
  "properties": {
    "brief": {"type": "string", "description": "What is to be made and for whom, in the user's words, such as \"a landing page for a bakery in Mbare\""},
    "topics": {"type": "array", "items": {"type": "string"}, "description": "Guides to read, by name. \"zoba:paper\" shows a ready-made shader or script"}
  }
}"#,
    only_reads: true,
    run: Run::Alone(run),
};

fn run(_: &Agent, args: &mut Args) -> Answer<Reply> {
    let brief = args.text(&["brief", "task", "job", "prompt", "description", "query"])?;
    let topics = args.list(&[
        "topics", "topic", "guides", "guide", "names", "name", "skills", "skill",
    ])?;
    let topics: Vec<&str> = topics
        .iter()
        .flat_map(|topics| topics.split([',', ';']))
        .map(str::trim)
        .filter(|topic| !topic.is_empty())
        .collect();
    let mut reply = Reply::default();
    let brief = brief.filter(|brief| !brief.trim().is_empty());
    if let Some(brief) = &brief {
        for_brief(brief, &mut reply);
    }
    for topic in &topics {
        about(topic, &mut reply)?;
    }
    if reply.parts.is_empty() {
        list(&[], &mut reply);
        reply.say(
            "\nWith `brief` it gives those that are needed for a job. `style` lists looks, with \
             their colours and fonts.",
        );
    }
    Ok(reply)
}

/// All a guide says.
fn whole(guide: &Guide, reply: &mut Reply) {
    if !reply.parts.is_empty() {
        reply.say("\n");
    }
    reply.say(&format!("# {}\n\n{}", guide.title, guide.text));
}

/// A guide or something ready-made that was asked for by name.
fn about(topic: &str, reply: &mut Reply) -> Answer<()> {
    if let Some(ready) = ready(topic) {
        let ready = ready?;
        reply.say(&format!(
            "# {}\n\n{}\n\n```{}\n{}\n```",
            ready.title,
            described(ready),
            if ready.sort == Sort::Script {
                "js"
            } else {
                "glsl"
            },
            ready.text.trim_end()
        ));
        return Ok(());
    }
    let guide = Guide::named(topic).ok_or_else(|| {
        let names: Vec<&str> = Guide::all().iter().map(|guide| guide.name).collect();
        let hint = match Ready::named(topic) {
            Some(ready) => format!(". `zoba:{}` is something ready to use", ready.name),
            None => String::new(),
        };
        format!(
            "there is no guide `{topic}`{hint}. There are {}",
            names.join(", ")
        )
    })?;
    whole(guide, reply);
    let is_wanted = |sort: &Sort| match guide.name {
        "shaders" => *sort != Sort::Script,
        "scripts" => *sort == Sort::Script,
        _ => false,
    };
    for sort in Sort::ALL.into_iter().filter(is_wanted) {
        let all = Ready::all().iter().filter(|ready| ready.sort == sort);
        reply.list(&format!("\n## {}\n", sort.title()), all.map(described));
    }
    Ok(())
}

/// What is needed for something new.
fn for_brief(brief: &str, reply: &mut Reply) {
    let found = Guide::for_brief(brief);
    let of = |shelf: GuideShelf, most: usize| {
        let own = found.iter().filter(move |guide| guide.shelf == shelf);
        own.filter(|guide| guide.name != FIRST).take(most).copied()
    };
    let named = |name: &str| Guide::named(name).into_iter();
    let given: Vec<&Guide> = named(FIRST)
        .chain(of(GuideShelf::Jobs, JOBS))
        .chain(of(GuideShelf::Craft, CRAFTS))
        .chain(named(LAST))
        .collect();
    for guide in &given {
        whole(guide, reply);
    }
    let looks = Look::for_brief(brief);
    if looks.is_empty() {
        reply.say(
            "\n# Looks\n\nNothing in the brief says what it should look like. `style` lists looks \
             with their colours and fonts.",
        );
    } else {
        reply.say("\n# Looks that may fit\n");
        for look in looks.iter().take(LOOKS) {
            reply.say(&format!("- {}", style::line(look)));
        }
        reply.say(
            "\n`style` with a look's name gives all of it, and without one it lists all there are.",
        );
    }
    reply.say("\n# Other guides");
    let names: Vec<&str> = given.iter().map(|guide| guide.name).collect();
    list(&names, reply);
    // What those that were given send people to, the special ones first.
    let is_usual = |guide: &&&Guide| [FIRST, LAST].contains(&guide.name);
    let (usual, own): (Vec<&Guide>, Vec<&Guide>) = given.iter().partition(is_usual);
    let mut with: Vec<&str> = Vec::new();
    for name in own.iter().chain(&usual).flat_map(|guide| &guide.with) {
        if !names.contains(name) && !with.contains(name) {
            with.push(name);
        }
    }
    if !with.is_empty() {
        reply.say(&format!(
            "\nFor this, these are worth reading too: {}. Ask for them with `topics`.",
            with.join(", ")
        ));
    }
}

/// Every guide in a line, but for some.
fn list(but: &[&str], reply: &mut Reply) {
    for shelf in GuideShelf::ALL {
        let own = Guide::all().iter().filter(|guide| guide.shelf == shelf);
        let own = own.filter(|guide| !but.contains(&guide.name));
        let lines = own.map(|guide| format!("{}: {}", guide.name, guide.about));
        reply.list(&format!("\n{}:", shelf.title()), lines);
    }
}

/// Something ready-made in a line, with all that it takes.
fn described(ready: &Ready) -> String {
    let takes: Vec<String> = ready.takes.iter().map(taken).collect();
    format!(
        "`zoba:{}` {} Takes {}",
        ready.name,
        ready.about,
        takes.join("; ")
    )
}

/// Such as `gap = 5 (2.5 to 24): how far apart the lines are`.
fn taken(given: &Given) -> String {
    let usual = match (given.variable, given.usual) {
        ("", "") => "\"\"",
        ("", usual) => usual,
        (variable, _) => variable,
    };
    let range = if given.range.starts_with('"') {
        format!(" ({})", given.range)
    } else {
        let mut ends = given.range.split(',').map(str::trim);
        match (ends.next(), ends.next()) {
            (Some(least), Some(most)) => format!(" ({least} to {most})"),
            _ => String::new(),
        }
    };
    // It goes on after a colon, so it starts small, unless it is a name.
    let mut letters = given.about.chars();
    let first = letters.next().map(|first| first.to_lowercase().to_string());
    let about = format!("{}{}", first.unwrap_or_default(), letters.as_str());
    format!("{} = {usual}{range}: {about}", given.name)
}
