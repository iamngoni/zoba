//
//  Zoba
//  ask.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Commands that use the tools agents have.

use std::{
    env, fs,
    io::{self, Read as _},
    path::{Path, PathBuf, is_separator},
    process::ExitCode,
};

use base64::{Engine as _, engine::general_purpose::STANDARD};
use serde_json::{Map, Value as Json, json};
use zoba_mcp::{Answer, Relay, Said, Tool, name_of, on_the_web};

use crate::command::{Command, Layers, Theme};

/// What people see when somebody works from the command line.
const WHO: &str = "Terminal";

/// A use of a tool, and what to do with the pictures that come of it.
#[derive(Debug, PartialEq)]
struct Use {
    tool: String,
    args: Map<String, Json>,
    pictures: Option<PathBuf>,
}

/// Does what a command says, and prints what comes of it.
pub(crate) fn ask(relay: &Relay, command: Command) -> Result<ExitCode, String> {
    let Some(wanted) = wanted(command)? else {
        for tool in Tool::ALL {
            println!(
                "{}: {}\n{}\n{}\n",
                tool.name, tool.title, tool.about, tool.takes
            );
        }
        return Ok(ExitCode::SUCCESS);
    };
    let tool = Tool::ALL.iter().find(|tool| tool.name == wanted.tool);
    let only_reads = tool.is_some_and(|tool| tool.only_reads);
    let answer = relay
        .call(WHO, &wanted.tool, &wanted.args, only_reads)
        .map_err(|error| error.to_string())?;
    let pictures = wanted.pictures.as_deref();
    let said = tell(&answer, pictures).map_err(|error| error.to_string())?;
    if answer.is_error {
        return Err(said);
    }
    println!("{said}");
    Ok(ExitCode::SUCCESS)
}

/// What a command comes down to. `None` lists the tools.
fn wanted(command: Command) -> Result<Option<Use>, String> {
    let (tool, args, pictures) = match command {
        Command::New { file, name } => {
            let args = json!({"action": "new", "file": whole(&file)?, "name": name});
            ("files", args, None)
        }
        Command::Import {
            from,
            to,
            part,
            device,
            width,
            dark,
        } => {
            let here = env::current_dir().map_err(|error| error.to_string())?;
            let address = on_the_web(&from, &here);
            // What is on the web has no file to put the design next to.
            let beside = address.as_deref().map(name_of);
            let beside = beside.map(|name| Path::new(&name).with_added_extension("zob"));
            let to = to.or(beside).as_deref().map(whole).transpose()?;
            let from = address.map_or_else(|| whole(Path::new(&from)), Ok)?;
            let args = json!({
                "from": from, "to": to, "part": part, "device": device, "w": width,
                "dark": dark.then_some(true),
            });
            ("import", args, None)
        }
        Command::Export {
            what,
            to,
            format,
            scale,
            theme,
        } => {
            // A folder has to look like one, also when it isn't there yet.
            let is_folder = to.to_string_lossy().ends_with(is_separator);
            let slash = if is_folder { "/" } else { "" };
            let to = format!("{}{slash}", whole(&to)?.trim_end_matches(is_separator));
            let mut args = of(&what)?;
            args["to"] = json!(to);
            args["format"] = json!(format);
            args["theme"] = seen_in(&theme);
            if !scale.is_empty() {
                args["scale"] = json!(scale);
            }
            ("export", args, None)
        }
        Command::Read { what, depth, find } => {
            let mut args = of(&what)?;
            args["depth"] = json!(depth);
            args["find"] = json!(find);
            ("read", args, None)
        }
        Command::Screenshot {
            what,
            output,
            size,
            theme,
        } => {
            let mut args = of(&what)?;
            args["theme"] = seen_in(&theme);
            args["size"] = size.map_or(Json::Null, |size| {
                size.parse::<u32>().map_or_else(|_| json!(size), Json::from)
            });
            ("screenshot", args, Some(output))
        }
        Command::Check { what } => ("check", of(&what)?, None),
        Command::Edit { file, script } => {
            // As in other commands, `-` is what is typed or piped in.
            let code = match script.filter(|script| script.as_os_str() != "-") {
                Some(script) => fs::read_to_string(&script)
                    .map_err(|error| format!("{}: {error}", script.display()))?,
                None => typed().map_err(|error| error.to_string())?,
            };
            ("edit", json!({"file": whole(&file)?, "code": code}), None)
        }
        Command::History { file } => ("history", json!({"file": whole(&file)?}), None),
        Command::Tool { name: None, .. } => return Ok(None),
        Command::Tool {
            name: Some(name),
            args,
        } => {
            let args = args.as_deref().unwrap_or("{}");
            let args = serde_json::from_str(args)
                .map_err(|error| format!("what the tool takes isn't JSON: {error}"))?;
            let pictures = Some("screenshot.png".into());
            return Ok(Some(Use {
                tool: name,
                args: args_of(args)?,
                pictures,
            }));
        }
        other => return Err(format!("{other:?} isn't about a tool")),
    };
    let mut args = args_of(args)?;
    // What wasn't said is left out.
    args.retain(|_, value| !value.is_null());
    Ok(Some(Use {
        tool: tool.to_owned(),
        args,
        pictures,
    }))
}

fn args_of(args: Json) -> Result<Map<String, Json>, String> {
    match args {
        Json::Object(args) => Ok(args),
        other => Err(format!("what a tool takes is an object, not {other}")),
    }
}

/// The design and layers a command is about.
fn of(what: &Layers) -> Result<Json, String> {
    let layers = (!what.layers.is_empty()).then_some(&what.layers);
    Ok(json!({"file": whole(&what.file)?, "layers": layers}))
}

/// `dark`, or `mode=dark,density=compact`.
fn seen_in(theme: &Theme) -> Json {
    let Some(theme) = &theme.theme else {
        return Json::Null;
    };
    let axes = theme.split(',').map(|axis| axis.split_once('='));
    let axes: Option<Map<String, Json>> = axes
        .map(|axis| axis.map(|(axis, value)| (axis.trim().to_owned(), json!(value.trim()))))
        .collect();
    axes.map_or_else(|| json!(theme), Json::Object)
}

/// The whole path, because Zoba isn't in the folder this was typed in.
fn whole(path: &Path) -> Result<String, String> {
    let path = std::path::absolute(path).map_err(|error| error.to_string())?;
    Ok(path.display().to_string())
}

fn typed() -> io::Result<String> {
    let mut text = String::new();
    io::stdin().read_to_string(&mut text)?;
    Ok(text)
}

/// An answer in words. Its pictures become files.
fn tell(answer: &Answer, pictures: Option<&Path>) -> io::Result<String> {
    let many = answer.parts.iter();
    let many = many.filter(|part| matches!(part, Said::Picture { .. }));
    let many = many.count();
    let mut lines = Vec::new();
    let mut taken = 0;
    for part in &answer.parts {
        match (part, pictures) {
            (Said::Text(text), _) => lines.push(text.clone()),
            (Said::Picture { data, mime }, Some(path)) => {
                taken += 1;
                let path = numbered(path, mime, (many > 1).then_some(taken));
                fs::write(&path, STANDARD.decode(data).map_err(io::Error::other)?)?;
                lines.push(format!("Wrote {}", path.display()));
            }
            (Said::Picture { .. }, None) => {}
        }
    }
    Ok(lines.join("\n"))
}

/// Where a picture goes. What it is decides what the name ends in, because a
/// big one may have become a jpeg.
fn numbered(path: &Path, mime: &str, number: Option<usize>) -> PathBuf {
    let ending = match mime.rsplit('/').next() {
        Some("jpeg") => "jpg",
        Some(kind) => kind,
        None => "png",
    };
    let stem = path.file_stem().unwrap_or_default().to_string_lossy();
    let number = number.map_or_else(String::new, |number| format!("-{number}"));
    let is_same = path.extension().is_some_and(|own| {
        own.eq_ignore_ascii_case(ending) || (ending == "jpg" && own.eq_ignore_ascii_case("jpeg"))
    });
    let own = path.extension().filter(|_| is_same);
    let ending = own.map_or_else(|| ending.into(), |own| own.to_string_lossy());
    path.with_file_name(format!("{stem}{number}.{ending}"))
}

#[cfg(test)]
#[path = "ask_tests.rs"]
mod tests;
