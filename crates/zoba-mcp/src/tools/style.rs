//
//  Zoba
//  style.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Shows an agent what a design could look like.

use zoba_file::Color;
use zoba_library::Look;

use super::{Run, Tool};
use crate::{
    Agent, Reply,
    args::{Answer, Args},
    snippet::{color, look},
};

/// How many looks a brief brings.
const FITTING: usize = 5;

pub(super) const TOOL: Tool = Tool {
    name: "style",
    title: "Looks to start from",
    about: "\
Zoba's looks: each has an idea, fonts, colours for light and dark that can be read, corners, and what \
to do with them. Alone it lists them. With a `brief` it gives the ones that fit, and with a `name` \
all about one. useStyle(\"ledger\") in `edit` then sets its variables, and useStyle(\"ledger\", \
{accent: \"#7A1535\"}) builds it around a brand's own colour. A brand that has its own colours and \
type comes before any look.",
    takes: r##"{
  "type": "object",
  "properties": {
    "name": {"type": "string", "description": "A look to see in full, such as \"ledger\""},
    "brief": {"type": "string", "description": "What is to be made, or how it should feel: \"a calm app for savings groups\""},
    "accent": {"type": "string", "description": "A colour of the brand to work it out around, such as \"#7A1535\""}
  }
}"##,
    only_reads: true,
    run: Run::Alone(run),
};

fn run(_: &Agent, args: &mut Args) -> Answer<Reply> {
    let name = args.text(&["name", "style", "look", "id"])?;
    let brief = args.text(&["brief", "for", "feel", "query", "prompt", "description"])?;
    let tags = args.list(&["tags", "words", "keywords"])?;
    let accent = args.text(&["accent", "color", "colour"])?;
    let accent = accent.map(|text| color(&text)).transpose()?;
    let mut reply = Reply::default();
    if let Some(name) = name {
        whole(look(&name)?, accent, &mut reply);
        return Ok(reply);
    }
    let brief = [brief.unwrap_or_default(), tags.join(", ")].join(" ");
    let found = Look::for_brief(&brief);
    let is_asked = !brief.trim().is_empty();
    if found.is_empty() {
        if is_asked {
            reply.say("None of them says that it is for this. These are all there are:");
        }
        list(Look::all().iter(), &mut reply);
    } else {
        reply.say("The ones that fit best:");
        list(found.iter().take(FITTING).copied(), &mut reply);
        let others = Look::all().iter();
        let others =
            others.filter(|look| found.iter().take(FITTING).all(|one| one.name != look.name));
        let others: Vec<&str> = others.map(|look| look.name).collect();
        reply.say(&format!("\nThe others: {}", others.join(", ")));
    }
    reply.say("\n`name` gives all about one of them.");
    Ok(reply)
}

fn list<'a>(looks: impl Iterator<Item = &'a Look>, reply: &mut Reply) {
    for look in looks {
        reply.say(&format!("- {}", line(look)));
    }
}

/// A look in a line.
pub(super) fn line(look: &Look) -> String {
    let [light, dark] = look.tones(None);
    let (tone, place) = if look.is_dark_first {
        (dark, ", at home in the dark")
    } else {
        (light, "")
    };
    let fonts = if look.display.name == look.text.name {
        look.display.name.to_owned()
    } else {
        format!("{} with {}", look.display.name, look.text.name)
    };
    format!(
        "{}: {}. {fonts}, {} and {} on {}{place}",
        look.name, look.about, tone.accent, tone.second, tone.ground
    )
}

/// All about a look.
fn whole(look: &Look, accent: Option<Color>, reply: &mut Reply) {
    let with = accent.map_or_default(|accent| format!(", {{accent: \"{accent}\"}}"));
    let mut lines = vec![
        format!("# {}", look.title),
        String::new(),
        format!(
            "{}. Good for {}. It feels {}.",
            look.about,
            look.suits.join(", "),
            look.feels.join(", ")
        ),
        String::new(),
        format!(
            "useStyle(\"{}\"{with}) in `edit` sets all of this as variables, so that `fill: \
             \"$ground\"` and `font: \"$font-text\"` work, in light and in dark:",
            look.name
        ),
        String::new(),
        "| Variable | Light | Dark | For |".to_owned(),
        "|---|---|---|---|".to_owned(),
    ];
    let [light, dark] = look.tones(accent);
    let both = light.named().into_iter().zip(dark.named());
    lines.extend(both.map(|((name, about, light), (_, _, dark))| {
        format!("| {name} | {light} | {dark} | {about} |")
    }));
    lines.push(String::new());
    let fonts = [
        ("font-display", look.display, "the largest words"),
        ("font-text", look.text, "what is read"),
        ("font-label", look.label, "labels and buttons"),
        ("font-mono", look.mono, "code, and figures that line up"),
    ];
    lines.extend(fonts.map(|(name, font, about)| {
        format!("- {name}: {}, for {about}, in {}", font.name, font.weight)
    }));
    let [small, middle, large] = look.radius;
    lines.push(format!(
        "- weight-display {}, weight-text {}, weight-label {}, radius-s {small}, radius-m \
         {middle}, radius-l {large}, border {}",
        look.display.weight, look.text.weight, look.label.weight, look.border
    ));
    lines.push(String::new());
    lines.push(look.text_about.to_owned());
    reply.say(&lines.join("\n"));
}
