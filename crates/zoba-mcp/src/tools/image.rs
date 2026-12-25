//
//  Zoba
//  image.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Lets an agent find, make and change pictures without a snippet.

use std::time::Duration;

use serde_json::{Value as Json, json};
use zoba_doc::Draft;
use zoba_engine::Design;
use zoba_file::{JsonMap, Path};
use zoba_image::Wanted;

use super::{Run, Tool, edit, page_in_sight};
use crate::{
    Agent, Reply,
    args::{Answer, Args},
    camera::{Ask, Camera},
    easel::is_wish,
    sheet::sheet,
};

/// How long programs wait for a tool before they give up on it. Codex does so
/// after a minute, and Claude Code hardly ever.
const PATIENCE: Duration = Duration::from_secs(45);
const CLAUDES: Duration = Duration::from_secs(240);

/// The longest anybody may want to wait.
const LONGEST: f64 = 600.0;

/// From how many layers on they are shown in one picture.
const MANY: usize = 4;

pub(super) const TOOL: Tool = Tool {
    name: "image",
    title: "Find and make pictures",
    about: "\
Gets pictures into a design. Say what is wanted with one of these, and with `layers` where it goes:
- photo: finds a photo that anybody may use. art: the same for paintings and prints from museums. \
Without `layers` both show what there is, with numbers for `pick`
- new: has a picture made that isn't anywhere yet. drawing: a flat illustration, and icons: a set \
that matches. These two become shapes in the design's own colours, in the place of their layers
- cut: true takes away what is behind the thing a picture shows. background puts something else \
there, change alters the picture, and trace: true turns it into shapes. All of them start from the \
picture that the layers show, or from `of`

Photos take seconds, and what has to be made takes a minute or two. The user's own Codex or \
Antigravity makes it, so ask for what the design needs and not for many to choose from. This tool \
waits, and shows how it turned out. In `edit` the same words work wherever a colour does, for many \
places at once and without waiting: insert({type: \"rect\", w: 400, h: 300, fill: {photo: \"bread \
on a table\"}}), {drawing: \"a bicycle\", w: 320} as a layer, or image(\"Hero\", {new: \"…\", cut: \
true}). The guide `pictures` says how to choose.",
    takes: r#"{
  "type": "object",
  "properties": {
    "file": {"type": "string", "description": "The design. Not needed to see which photos and art there are"},
    "layers": {"type": "array", "items": {"type": "string"}, "description": "The layers that get it, by ID or name. A rect or frame, not a group"},
    "photo": {"type": "string", "description": "What a photo is to show, in a few plain words such as \"bread on a table\""},
    "art": {"type": "string", "description": "What a work of art is to show, such as \"stormy sea\""},
    "new": {"type": "string", "description": "What a new picture shows, with the light, the angle and the mood"},
    "drawing": {"type": "string", "description": "What a flat drawing shows"},
    "icons": {"type": "array", "items": {"type": "string"}, "description": "What each icon shows, one for each of the layers"},
    "cut": {"type": "boolean", "description": "Without its background. Goes with photo and new too"},
    "background": {"type": "string", "description": "What to put behind the thing in the picture"},
    "change": {"type": "string", "description": "What should be different in the picture"},
    "trace": {"type": "boolean", "description": "Turn the picture into shapes"},
    "of": {"type": "string", "description": "The picture to start from: a file, an asset, a layer or an address"},
    "pick": {"type": "number", "description": "Which of the photos that were shown, from 1. Without it, the best one that suits the place and isn't in the design yet"},
    "style": {"type": "string", "description": "What new pictures, drawings and icons look like, such as \"thin even lines, round ends\""},
    "colors": {"description": "The colours a drawing may have, such as [\"$ink\", \"$accent\"], or \"any\". The design's own without this", "anyOf": [{"type": "string"}, {"type": "array", "items": {"type": "string"}}]},
    "holes": {"type": "boolean", "description": "For cut: whether what is seen through the thing goes too, as in a cup's handle"},
    "painter": {"type": "string", "enum": ["codex", "antigravity"], "description": "Who makes it. The one the user chose without this"},
    "wait": {"type": "number", "description": "How many seconds to wait at most. 0 goes on at once, and the picture comes by itself"}
  }
}"#,
    only_reads: false,
    run: Run::Alone(run),
};

fn run(agent: &Agent, args: &mut Args) -> Answer<Reply> {
    let file = args.text(&["file", "path", "filePath"])?;
    let layers = args.list(&[
        "layers", "layer", "target", "nodeIds", "nodeId", "ids", "id",
    ])?;
    let wait = args.number(&["wait"])?;
    let what = args.text(&["what", "intent"])?;
    let wish = args.rest();
    if layers.is_empty() {
        let wanted = [("photo", Wanted::Photo), ("art", Wanted::Art)];
        let wanted = wanted.into_iter().find_map(|(key, wanted)| {
            let words = wish.get(key)?.as_str()?;
            Some((key, wanted, words))
        });
        return match wanted {
            Some((key, wanted, words)) => look(agent, key, wanted, words),
            None if is_wish(&wish) => Err(format!(
                "`layers` is missing: what is to show it. Without a layer for it yet, make one \
                 with `edit`: insert({{type: \"rect\", w: 400, h: 300, fill: {}}})",
                Json::Object(wish)
            )),
            None => Err(
                "say what you want, such as photo: \"bread on a table\", new: \"…\" or cut: true"
                    .to_owned(),
            ),
        };
    }
    let file = file.ok_or_else(|| {
        "`file` is missing: the path of the .zob file that the layers are in".to_owned()
    })?;
    let design = agent.open(&file)?;
    let most = wait.map_or_else(
        || patience(&agent.author().to_string()),
        |own| Duration::from_secs_f64(own.clamp(0.0, LONGEST)),
    );
    put_in(agent, &design, &layers, wish, what, most)
}

/// How long to wait when nobody says so.
fn patience(name: &str) -> Duration {
    if name.to_lowercase().contains("claude") {
        CLAUDES
    } else {
        PATIENCE
    }
}

/// Shows what there is for some words.
fn look(agent: &Agent, key: &str, wanted: Wanted, words: &str) -> Answer<Reply> {
    let all = agent.desk().easel().search(wanted, words)?;
    let files: Vec<&[u8]> = all.iter().map(|own| own.small.as_slice()).collect();
    let (picture, size) = sheet(agent.desk().studio(), &files)?;
    let mut reply = Reply::text(format!("What there is for \"{words}\":"));
    reply.picture(picture, "image/jpeg", size);
    for (at, seen) in all.iter().enumerate() {
        let (w, h) = seen.found.size;
        let needs = if seen.found.needs_credit {
            ". Its maker has to be named where it is shown"
        } else {
            ""
        };
        reply.say(&format!(
            "{}. {}, {w} × {h}{needs}",
            at + 1,
            seen.found.credit()
        ));
    }
    let last = all.len().min(3);
    let wish = json!({key: words, "pick": last});
    reply.say(&format!(
        "To use number {last}, give `layers` with the same words and pick: {last}, or use {wish} \
         as a fill in `edit`. Plainer or other words find others."
    ));
    Ok(reply)
}

/// Has layers show a picture, and shows how it turned out.
fn put_in(
    agent: &Agent,
    design: &Design,
    layers: &[String],
    wish: JsonMap,
    what: Option<String>,
    most: Duration,
) -> Answer<Reply> {
    let code = format!("image({}, {})", json!(layers), Json::Object(wish));
    let mut work = JsonMap::from_iter([
        ("code".to_owned(), Json::String(code)),
        ("check".to_owned(), Json::Bool(false)),
    ]);
    work.extend(what.map(|what| ("what".to_owned(), Json::String(what))));
    let edited = edit::carry_out(agent, design, &mut Args::new(work))?;
    if edited.reply.is_error {
        // What there is to say about snippets helps nobody here.
        let words = edited.reply.words();
        let why = words.lines().next().unwrap_or_default();
        return Err(why.trim_start_matches("Line 1: ").to_owned());
    }
    let easel = agent.desk().easel();
    easel.wait(design, &edited.coming, false, most);
    let mut left = easel.under_way(design);
    left.retain(|(id, _)| edited.coming.contains(id));
    let mut reply = Reply::default();
    agent.tell_news(design, &mut reply);
    reply.list("Still on their way:", left.iter().map(|(_, title)| title));
    if !left.is_empty() {
        reply.say(
            "They take their places by themselves, so go on with something else meanwhile and look \
             with `screenshot` later.",
        );
    }
    if left.len() < edited.coming.len() || edited.coming.is_empty() {
        show(agent, design, layers, &mut reply);
    }
    if reply.parts.is_empty() {
        reply.say("Done.");
    }
    Ok(reply)
}

/// Adds what some layers look like now.
fn show(agent: &Agent, design: &Design, layers: &[String], reply: &mut Reply) {
    let doc = design.now().doc;
    let draft = Draft::new(&doc);
    let paths = layers.iter().filter_map(|name| draft.find(name).ok());
    let paths: Vec<Path> = paths.collect();
    let keys = json!({"size": "overview", "together": paths.len() >= MANY});
    let keys = keys.as_object().cloned().unwrap_or_default();
    let views = agent.desk().views(design);
    let camera = Camera {
        views: &views,
        doc: &doc,
        around: &agent.desk().surroundings(design),
        page: page_in_sight(design, &doc),
    };
    let taken = Ask::read(&mut Args::new(keys)).and_then(|ask| camera.take(&paths, &ask, reply));
    if let Err(error) = taken {
        reply.say(&format!("It can't be shown here: {error}"));
    }
}

#[cfg(test)]
#[path = "image_tests.rs"]
mod tests;
