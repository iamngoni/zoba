//
//  Zoba
//  programs.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Programs that stand in for Zoba's own and for its installer.

use std::{fs, path::Path};

/// Puts a program somewhere that says it is Zoba of this version.
pub(crate) fn program(path: &Path, version: &str) {
    stand_in(path, &format!("say\nzoba {version}"));
}

/// An installer that copies files, notes what it was told, and ends.
pub(crate) struct Setup<'a> {
    pub(crate) from: &'a Path,
    pub(crate) to: &'a Path,
    pub(crate) code: i32,
}

impl Setup<'_> {
    pub(crate) fn write(&self, path: &Path) {
        let (from, to) = (self.from.display(), self.to.display());
        stand_in(path, &format!("copy\n{from}\n{to}\n{}", self.code));
    }
}

/// A script that does what it is meant to.
#[cfg(unix)]
fn stand_in(path: &Path, what: &str) {
    use std::os::unix::fs::PermissionsExt as _;
    let lines: Vec<_> = what.lines().collect();
    let text = match lines[..] {
        ["say", words] => format!("echo '{words}'\n"),
        ["copy", from, to, code] => format!(
            "echo \"$@\" >'{to}/told'\nfor own in '{from}'/*; do\n\
             [ ! -f \"$own\" ] || cp \"$own\" '{to}/' || exit 9\ndone\nexit {code}\n"
        ),
        _ => unreachable!("{what}"),
    };
    fs::write(path, format!("#!/bin/sh\n{text}")).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}

/// A program that reads what it is meant to do at its own end, because Windows
/// starts nothing else.
#[cfg(windows)]
fn stand_in(path: &Path, what: &str) {
    use std::{process::Command, sync::OnceLock};
    const SOURCE: &str = r#"
        use std::{env, fs, process};
        fn main() {
            let own = fs::read(env::current_exe().unwrap()).unwrap();
            let mark = b"\n-- what to do --\n";
            let at = own.windows(mark.len()).rposition(|part| part == mark).unwrap();
            let what = String::from_utf8(own[at + mark.len()..].to_vec()).unwrap();
            let lines: Vec<_> = what.lines().collect();
            if lines[0] == "say" {
                println!("{}", lines[1]);
                return;
            }
            let given: Vec<_> = env::args().skip(1).collect();
            fs::write(format!("{}/told", lines[2]), given.join(" ")).unwrap();
            for own in fs::read_dir(lines[1]).unwrap() {
                let own = own.unwrap();
                fs::copy(own.path(), format!("{}/{}", lines[2], own.file_name().display())).unwrap();
            }
            process::exit(lines[3].parse().unwrap());
        }
    "#;
    static BUILT: OnceLock<Vec<u8>> = OnceLock::new();
    let built = BUILT.get_or_init(|| {
        let folder = tempfile::tempdir().unwrap();
        let [source, program] = ["it.rs", "it.exe"].map(|name| folder.path().join(name));
        fs::write(&source, SOURCE).unwrap();
        let mut rustc = Command::new("rustc");
        rustc
            .args(["--edition", "2024", "-o"])
            .arg(&program)
            .arg(&source);
        assert!(rustc.status().unwrap().success());
        fs::read(program).unwrap()
    });
    let mut bytes = built.clone();
    bytes.extend(b"\n-- what to do --\n");
    bytes.extend(what.as_bytes());
    fs::write(path, bytes).unwrap();
}
