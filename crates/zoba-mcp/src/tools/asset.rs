//
//  Zoba
//  asset.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Lets an agent keep scripts, shaders and pictures in a design.

use serde_json::Value as Json;
use zoba_engine::Design;
use zoba_export::weight;
use zoba_file::{Asset, AssetData, AssetId};

use super::{Run, Tool, comments::change, count};
use crate::{
    Agent, Reply,
    args::{Answer, Args},
    easel::{credit, wished},
    snippet::{edited, mime_of, read_picture, ready, text_of},
};

pub(super) const TOOL: Tool = Tool {
    name: "asset",
    title: "Scripts, shaders and pictures",
    about: "\
Works with what is kept inside a design: scripts that draw layers, shaders that paint them, SVGs and \
pictures. Alone it lists them. `write` keeps a new text and gives its ID, for {type: \"script\", \
asset: id} or fill: {paint: \"shader\", asset: id}. With `id` it takes the place of an old one \
everywhere. `edit` changes a part of a text. `add` brings in a picture from disk, for fill: {paint: \
\"image\", asset: id}. An ID comes from the content, so a changed asset has a new one, and the \
layers that used the old one are changed to it.",
    takes: r#"{
  "type": "object",
  "required": ["file"],
  "properties": {
    "file": {"type": "string", "description": "The design: a path to a .zob file, or the name of one that is open"},
    "action": {"type": "string", "enum": ["list", "read", "write", "edit", "add"]},
    "id": {"type": "string", "description": "The asset's ID"},
    "name": {"type": "string", "description": "What to call a new one, such as dots.js or grain.sksl"},
    "text": {"type": "string", "description": "The whole text of a script, shader or SVG"},
    "changes": {"type": "array", "description": "For `edit`", "items": {"type": "object", "required": ["find", "replace"], "properties": {"find": {"type": "string"}, "replace": {"type": "string"}, "all": {"type": "boolean"}}}},
    "from": {"type": "string", "description": "A picture on disk, for `add`"}
  }
}"#,
    only_reads: false,
    run: Run::OnDesign(run),
};

fn run(agent: &Agent, design: &Design, args: &mut Args) -> Answer<Reply> {
    let action = args.text(&["action"])?;
    let id = args.text(&["id", "asset", "assetId"])?;
    let name = args.text(&["name"])?;
    let text = args.text(&["text", "content", "code"])?;
    let changes = args.take_whole(&["changes", "edits"]);
    let from = args.text(&["from", "path", "picture"])?;
    // What was given says what is wanted.
    let action = action
        .as_deref()
        .unwrap_or(match (&id, &text, &changes, &from) {
            (_, _, _, Some(_)) => "add",
            (_, _, Some(_), _) => "edit",
            (_, Some(_), _, _) => "write",
            (Some(_), ..) => "read",
            _ => "list",
        });
    let old = |id: Option<&String>| {
        let id = id.ok_or_else(|| "`id` is missing: the asset's ID".to_owned())?;
        find(design, id)
    };
    match action {
        "list" => Ok(list(design)),
        "read" => {
            if let Some(ready) = id.as_deref().and_then(ready) {
                return ready.map(|ready| Reply::text(ready.text));
            }
            let asset = old(id.as_ref())?;
            text_of(&asset).map(Reply::text)
        }
        "write" => {
            let text = text.ok_or_else(|| "`text` is missing: what to keep".to_owned())?;
            let Some(id) = &id else {
                let name = name.ok_or_else(|| {
                    "`name` is missing: what to call it, such as dots.js".to_owned()
                })?;
                let asset = Asset::text(&name, mime_of(&name, &text), &text);
                return keep(agent, design, &asset);
            };
            let old = old(Some(id))?;
            swap(agent, design, &old, &text)
        }
        "edit" => {
            let old = old(id.as_ref())?;
            let changes = changes.unwrap_or(Json::Array(Vec::new()));
            swap(agent, design, &old, &edited(&text_of(&old)?, &changes)?)
        }
        "add" => {
            let from = from.ok_or_else(|| "`from` is missing: a picture on disk".to_owned())?;
            let asset = read_picture(&agent.place(&from))?;
            keep(agent, design, &asset)
        }
        other => Err(format!(
            "`action` is list, read, write, edit or add, not `{other}`"
        )),
    }
}

fn find(design: &Design, id: &str) -> Answer<Asset> {
    let doc = design.now().doc;
    let found = id.parse::<AssetId>().ok().and_then(|id| doc.asset(&id));
    found
        .map(|asset| (**asset).clone())
        .ok_or_else(|| format!("there is no asset `{id}`. `asset` alone lists them"))
}

fn list(design: &Design) -> Reply {
    let doc = design.now().doc;
    let used = doc.references().assets;
    let mut reply = Reply::default();
    let lines = doc.assets().map(|asset| {
        let mut about = vec![asset.mime.to_string()];
        about.extend(asset.size.map(|(w, h)| format!("{w}×{h}")));
        about.push(match &asset.data {
            AssetData::Bytes(bytes) => weight(bytes.len()),
            AssetData::Text(text) => weight(text.len()),
            AssetData::File(file) | AssetData::Stored(file) => format!("kept in {file}"),
        });
        if let Some(wish) = wished(asset) {
            about.push(format!("stands in for {wish}"));
        }
        if let Some((credit, is_needed)) = credit(asset) {
            let needed = if is_needed {
                ", who has to be named"
            } else {
                ""
            };
            about.push(format!("{credit}{needed}"));
        }
        if !used.contains(&asset.id) {
            about.push("not used, so it won't be saved".to_owned());
        }
        format!("{}: {}", asset.id, about.join(", "))
    });
    reply.list("In the design:", lines);
    if reply.parts.is_empty() {
        reply.say("The design has no scripts, shaders or pictures");
    }
    reply
}

fn keep(agent: &Agent, design: &Design, asset: &Asset) -> Answer<Reply> {
    let mut id = asset.id.clone();
    let what = format!("Added {}", asset.id.name());
    change(agent, design, &what, |draft| {
        id = draft.add_asset(asset.clone());
        Ok(())
    })?;
    let size = asset.size.map_or_default(|(w, h)| format!(", {w}×{h}"));
    Ok(Reply::text(format!(
        "{id}{size}. It is kept once a layer uses it"
    )))
}

fn swap(agent: &Agent, design: &Design, old: &Asset, text: &str) -> Answer<Reply> {
    let new = Asset::text(old.id.name(), &old.mime, text);
    if new.id == old.id {
        return Ok(Reply::text(format!("{} is that already", old.id)));
    }
    let mut done = (new.id.clone(), 0);
    let what = format!("Changed {}", old.id.name());
    change(agent, design, &what, |draft| {
        done = draft.swap_asset(&old.id, new.clone())?;
        Ok(())
    })?;
    let (id, users) = done;
    Ok(Reply::text(format!(
        "It is {id} now, in {}",
        count(users, "layer")
    )))
}
