//
//  Zoba
//  command.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What can be asked of the `zoba` command.

use std::path::PathBuf;

use clap::{Args, Parser, Subcommand};

/// Designs that people and agents work on together.
#[derive(Debug, Parser)]
#[command(name = "zoba", version, max_term_width = 100)]
pub(crate) struct Cli {
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Debug, Subcommand)]
pub(crate) enum Command {
    /// Open designs in the window
    Open {
        /// The .zob files. Without any, the window opens as it was
        files: Vec<PathBuf>,
    },
    /// Make a design
    New {
        /// Where, such as designs/home.zob
        file: PathBuf,
        /// What to call it. The file's name without this
        #[arg(long)]
        name: Option<String>,
    },
    /// Make a design from a web page, a .pen file, an SVG or a picture
    Import {
        /// An address such as stripe.com, or a file, which stays as it is
        from: String,
        /// The .zob file to make. Next to the file without this, or here
        to: Option<PathBuf>,
        /// Only this part of a web page, as a CSS selector such as header
        #[arg(long)]
        part: Option<String>,
        /// What a web page is seen on, such as tablet or phone
        #[arg(long)]
        device: Option<String>,
        /// How wide the window of a web page is, such as 1200
        #[arg(long)]
        width: Option<f64>,
        /// Ask a web page for its dark look
        #[arg(long)]
        dark: bool,
    },
    /// Write layers as pictures, documents, web pages or a prototype
    Export {
        #[command(flatten)]
        what: Layers,
        /// The file to write, or a folder when there are several
        #[arg(short, long)]
        to: PathBuf,
        /// png, jpeg, webp, svg, pdf, html, tailwind, css or prototype. Not needed when the file ends with it
        #[arg(long)]
        format: Option<String>,
        /// How many pixels a unit takes. Several, such as 1,2,3, write a file
        /// for each
        #[arg(long, value_delimiter = ',')]
        scale: Vec<f64>,
        #[command(flatten)]
        theme: Theme,
    },
    /// Say what is in a design, or in some of its layers
    Read {
        #[command(flatten)]
        what: Layers,
        /// How many levels of what is inside
        #[arg(long)]
        depth: Option<u32>,
        /// List the layers with this name or text instead
        #[arg(long)]
        find: Option<String>,
    },
    /// Take pictures of layers
    Screenshot {
        #[command(flatten)]
        what: Layers,
        /// The file to write. Several pictures get a number
        #[arg(short, long, default_value = "screenshot.png")]
        output: PathBuf,
        /// overview, normal or detail, or how many pixels the longest side has
        #[arg(long)]
        size: Option<String>,
        #[command(flatten)]
        theme: Theme,
    },
    /// Look for what is wrong in a design
    Check {
        #[command(flatten)]
        what: Layers,
    },
    /// Change a design with JavaScript
    Edit {
        /// The .zob file
        file: PathBuf,
        /// The script. Without this, or as -, what is typed or piped in
        script: Option<PathBuf>,
    },
    /// List the versions of a design
    History {
        /// The .zob file
        file: PathBuf,
    },
    /// Use any tool the way agents do
    Tool {
        /// What it is called, such as comments. Without this, the tools are
        /// listed
        name: Option<String>,
        /// What it takes, as JSON. Paths in it have to be whole
        args: Option<String>,
    },
    /// Let agents such as Claude Code and Codex use Zoba
    Connect {
        /// Which ones. All that are installed without this
        agents: Vec<String>,
    },
    /// Get a newer Zoba, if there is one
    Update {
        /// Only say whether there is one
        #[arg(long)]
        check: bool,
    },
    /// Speak MCP on standard input and output. Agents start this themselves
    Mcp,
    /// Work without a window, for agents on a computer nobody sits at
    Serve {
        /// Stop when nobody has needed it for this many minutes
        #[arg(long, value_name = "MINUTES")]
        idle: Option<u64>,
    },
    /// Put two versions of a design together, for git
    #[command(after_help = MERGING)]
    Merge {
        /// The version both started from
        base: PathBuf,
        /// Our version. The result is written here
        ours: PathBuf,
        /// The other version
        theirs: PathBuf,
    },
}

const MERGING: &str = "\
To have git use this for every design, run these once:

  git config --global merge.zob.name \"Zoba designs\"
  git config --global merge.zob.driver \"zoba merge %O %A %B\"
  echo '*.zob merge=zob' >> .gitattributes";

/// Layers of a design.
#[derive(Debug, Args)]
pub(crate) struct Layers {
    /// The .zob file
    pub file: PathBuf,
    /// Layers or pages, by name or ID
    pub layers: Vec<String>,
}

#[derive(Debug, Args)]
pub(crate) struct Theme {
    /// The theme to see it in, such as dark or mode=dark,density=compact
    #[arg(long)]
    pub theme: Option<String>,
}

#[cfg(test)]
#[path = "command_tests.rs"]
mod tests;
