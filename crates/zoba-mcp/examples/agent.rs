//
//  Zoba
//  agent.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Uses the tools the way an agent does, to see what it gets to see.
//!
//! `cargo run -p zoba-mcp --example agent -- home fonts project pictures < calls`
//!
//! `calls` has a call on each line, such as `read {"file": "home.zob"}`.
//! A line that starts with `code ` and a file's name runs the JavaScript in
//! that file with `edit` on the design named before.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "a tool for whoever works on Zoba"
)]

use std::{
    env, fs,
    io::{BufRead as _, stdin},
    path::PathBuf,
    time::Instant,
};

use serde_json::{Map, Value, json};
use zoba_engine::{Clock, Engine, Places};
use zoba_mcp::{Agent, Desk, Part};
use zoba_view::Studio;

fn main() {
    zoba_web::stand_in();
    let mut args = env::args().skip(1).map(PathBuf::from);
    let mut next = || args.next().expect("home, fonts, project and pictures");
    let (home, fonts, project, pictures) = (next(), next(), next(), next());
    fs::create_dir_all(&pictures).unwrap();
    let engine = Engine::start(Places::in_home(&home), Clock::default()).unwrap();
    let desk = Desk::new(engine, Studio::open(fonts).unwrap());
    let agent = Agent::new(&desk, "Claude", Some(project));
    let mut taken = 0;
    let mut file = String::new();
    for line in stdin().lock().lines() {
        let line = line.unwrap();
        let Some((tool, rest)) = line.trim().split_once(' ') else {
            continue;
        };
        let (tool, args) = if tool == "code" {
            let code = fs::read_to_string(rest).unwrap();
            ("edit", json!({"file": file, "code": code}))
        } else {
            (tool, serde_json::from_str(rest).expect("an object"))
        };
        let args: Map<String, Value> = args.as_object().expect("an object").clone();
        if let Some(Value::String(own)) = args.get("file") {
            file.clone_from(own);
        }
        let start = Instant::now();
        let reply = agent.call(tool, args);
        let time = start.elapsed();
        println!(
            "\n===== {tool}, {time:?}{}",
            if reply.is_error { ", an error" } else { "" }
        );
        for part in &reply.parts {
            match part {
                Part::Text(text) => println!("{text}"),
                Part::Picture { data, mime, .. } => {
                    taken += 1;
                    let ending = mime.rsplit('/').next().unwrap_or("png");
                    let path = pictures.join(format!("{taken}.{ending}"));
                    fs::write(&path, data).unwrap();
                    println!("[{}, {} KB]", path.display(), data.len() / 1000);
                }
            }
        }
    }
    drop(agent);
    for (path, trouble) in desk.engine().shut_down() {
        println!("{}: {trouble}", path.display());
    }
}
