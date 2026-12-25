//
//  Zoba
//  agent.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! One agent's connection, and what it has open.

use std::{
    fmt,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};

use zoba_engine::{Author, Design, Session};
use zoba_file::JsonMap;

use crate::{
    Desk, Reply,
    args::{Answer, Args},
    desk::lock,
    news::told,
    snippet::Bench,
    tools::{Run, Tool},
};

/// One agent's connection to the designs. The agent is gone when this is.
pub struct Agent {
    desk: Desk,
    session: Session,
    /// The folder of the project it works in, if it does.
    project: Option<PathBuf>,
    /// Where its snippets run, one for each design, so that values they keep
    /// don't get mixed up.
    benches: Mutex<Vec<(Design, Arc<Mutex<Bench>>)>>,
}

impl fmt::Debug for Agent {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Agent({})", self.author())
    }
}

impl Agent {
    /// Lets an agent in. `name` is what people see, such as "Claude", and
    /// `project` is the folder it works in, which paths are relative to.
    #[must_use]
    pub fn new(desk: &Desk, name: &str, project: Option<PathBuf>) -> Self {
        Self {
            desk: desk.clone(),
            session: desk.engine().join_from(name, project.as_deref()),
            project,
            benches: Mutex::default(),
        }
    }

    /// Who its changes are by.
    #[must_use]
    pub const fn author(&self) -> &Author {
        self.session.author()
    }

    /// The desk it works at.
    #[must_use]
    pub const fn desk(&self) -> &Desk {
        &self.desk
    }

    /// The folder it works in. One that works in no project has the place
    /// where designs go that belong to none.
    pub(crate) fn folder(&self) -> &Path {
        let own = self.project.as_ref();
        own.unwrap_or_else(|| &self.desk.engine().places().designs)
    }

    /// Uses a tool. This can take a while, so it shouldn't be called on a
    /// thread that has other things to do.
    #[must_use]
    pub fn call(&self, tool: &str, args: JsonMap) -> Reply {
        let Some(tool) = Tool::ALL.iter().find(|own| own.name == tool) else {
            let names: Vec<_> = Tool::ALL.iter().map(|tool| tool.name).collect();
            return Reply::error(format!(
                "there is no tool `{tool}`. There are {}",
                names.join(", ")
            ));
        };
        let mut args = Args::new(args);
        let mut reply = match tool.run {
            Run::Alone(run) => run(self, &mut args).unwrap_or_else(Reply::error),
            Run::OnDesign(run) => match self.design(&mut args) {
                Ok(design) => {
                    let reply = run(self, &design, &mut args);
                    let mut reply = reply.unwrap_or_else(Reply::error);
                    self.tell_news(&design, &mut reply);
                    reply
                }
                Err(error) => Reply::error(error),
            },
        };
        // Arguments that were never looked at aren't wrong when something
        // else was.
        if !reply.is_error {
            for name in args.left() {
                reply.say(&format!(
                    "Take note: `{}` doesn't take `{name}`, so that did nothing.",
                    tool.name
                ));
            }
        }
        reply.within_reason()
    }

    /// The design a tool was asked about. It is opened when it isn't yet.
    fn design(&self, args: &mut Args) -> Answer<Design> {
        let what = "the path of a .zob file, or the name of one that is open. `files` lists them";
        let wanted = args.need(&["file", "path", "filePath", "design"], what)?;
        self.open(&wanted)
    }

    pub(crate) fn open(&self, wanted: &str) -> Answer<Design> {
        let engine = self.desk.engine();
        let path = self.place(wanted);
        if path.extension().is_some_and(|kind| kind == "pen") {
            return Err(format!(
                "{} is a Pen file. Bring it in with `import`, which makes a .zob file and leaves \
                 this one as it is",
                path.display()
            ));
        }
        let with_ending = path.with_added_extension("zob");
        for path in [&path, &with_ending] {
            if path.is_file() {
                let opened = engine.open(path, self.author());
                return opened.map_err(|error| error.to_string());
            }
        }
        let open = engine.designs();
        let is_called = |design: &&Design| {
            let path = design.path();
            let is = |name: Option<&std::ffi::OsStr>| name.is_some_and(|name| name == wanted);
            is(path.file_name()) || is(path.file_stem()) || &**design.now().doc.name() == wanted
        };
        let named: Vec<&Design> = open.iter().filter(is_called).collect();
        if let [design] = named[..] {
            let opened = engine.open(&design.path(), self.author());
            return opened.map_err(|error| error.to_string());
        }
        let open: Vec<_> = open
            .iter()
            .map(|design| format!("`{}`", design.path().display()))
            .collect();
        let open = if open.is_empty() {
            "No design is open".to_owned()
        } else {
            format!("These are open: {}", open.join(", "))
        };
        Err(format!(
            "there is no design at {}. {open}. To make one, use `files` with `action: \"new\"`",
            path.display()
        ))
    }

    /// Where a path an agent gave leads.
    pub(crate) fn place(&self, path: &str) -> PathBuf {
        let path = path.trim().trim_start_matches("file://");
        let path = match path.strip_prefix("~/") {
            Some(rest) => std::env::home_dir().unwrap_or_default().join(rest),
            None => zoba_engine::typed(path),
        };
        // One that is absolute stays as it is.
        self.folder().join(path)
    }

    /// Where its snippets for a design run.
    pub(crate) fn bench(&self, design: &Design) -> Arc<Mutex<Bench>> {
        let mut benches = lock(&self.benches);
        // Those of designs it has closed are of no use to anybody.
        benches.retain(|(own, _)| own.is_open_for(self.author()));
        if let Some((_, bench)) = benches.iter().find(|(own, _)| own == design) {
            return Arc::clone(bench);
        }
        let bench = Arc::default();
        benches.push((design.clone(), Arc::clone(&bench)));
        bench
    }

    /// Adds what others changed since this agent last looked. From then on it
    /// knows.
    pub(crate) fn tell_news(&self, design: &Design, reply: &mut Reply) {
        let news = design.look(self.author());
        let news = news.map_or_else(Vec::new, |news| told(&news));
        reply.list("Changed by others since you last looked:", news);
        let landed = self.desk.easel().news(self.author(), design);
        reply.list("What became of pictures you wanted:", landed);
        let notices = design.notices();
        reply.list("About the file:", notices);
        reply.list("Not right with the file:", design.troubles());
    }
}

#[cfg(test)]
#[path = "agent_tests.rs"]
mod tests;
