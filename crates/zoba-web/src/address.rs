//
//  Zoba
//  address.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Reads what people write when they mean a page.

use std::path::{Path, PathBuf};

/// Where the first part of an address ends.
const AFTER: [char; 3] = ['/', '?', '#'];

/// The endings of files that no site has in its name.
const FILES: [&str; 12] = [
    "html", "htm", "xhtml", "svg", "pdf", "txt", "css", "js", "json", "xml", "png", "jpg",
];

/// The address that some words mean, such as `zoba.dev`, `localhost:3000`,
/// `~/page.html` or a file in `folder`. `None` when they mean none.
#[must_use]
pub fn address_of(words: &str, folder: &Path) -> Option<String> {
    let words = words.trim();
    if words.is_empty() || words.contains(char::is_control) {
        return None;
    }
    if has_scheme(words) {
        return Some(words.to_owned());
    }
    if let Some(file) = file(words, folder) {
        return Some(file);
    }
    let host = words.split(AFTER).next().unwrap_or_default();
    if host.is_empty() || host.contains(char::is_whitespace) || host.contains('\\') {
        return None;
    }
    let (name, port) = match host.rsplit_once(':') {
        Some((name, port)) if is_port(port) => (name, true),
        _ => (host, false),
    };
    if is_near(name) || (port && !name.contains('.')) {
        return Some(format!("http://{words}"));
    }
    let is_name = name.contains('.') && !name.starts_with('.') && !name.ends_with('.');
    is_name.then(|| format!("https://{words}"))
}

/// Whether it says by itself how to get there. `localhost:3000` doesn't, and
/// `C:\page.html` is a file.
fn has_scheme(words: &str) -> bool {
    let Some((scheme, rest)) = words.split_once(':') else {
        return false;
    };
    let is_word = scheme.len() > 1
        && scheme.starts_with(|own: char| own.is_ascii_alphabetic())
        && scheme
            .chars()
            .all(|own| own.is_ascii_alphanumeric() || "+-".contains(own));
    let port = rest.split(AFTER).next().unwrap_or_default();
    is_word && !is_port(port)
}

fn is_port(words: &str) -> bool {
    !words.is_empty() && words.len() <= 5 && words.chars().all(|own| own.is_ascii_digit())
}

/// Whether a computer is this one, or in the same house. Hardly any of those
/// speak https.
fn is_near(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    let is_named = name == "localhost"
        || name.starts_with('[')
        || [".localhost", ".local", ".test", ".lan", ".internal"]
            .iter()
            .any(|end| name.ends_with(end));
    is_named || name.parse::<std::net::Ipv4Addr>().is_ok()
}

/// The address of a file or folder on this computer, when that is what is
/// meant.
fn file(words: &str, folder: &Path) -> Option<String> {
    let home = words
        .strip_prefix("~/")
        .or_else(|| words.strip_prefix("~\\"));
    let first = words.split(AFTER).next().unwrap_or_default();
    let ending = first.rsplit_once('.').map_or("", |(_, ending)| ending);
    let is_path = home.is_some()
        || words.starts_with(['/', '\\'])
        || words.starts_with("./")
        || words.starts_with("../")
        || FILES.iter().any(|own| ending.eq_ignore_ascii_case(own))
        || Path::new(words).is_absolute();
    let place = |own: &str| match own.strip_prefix(['~']).filter(|_| home.is_some()) {
        Some(rest) => std::env::home_dir().unwrap_or_default().join(&rest[1..]),
        None => folder.join(own),
    };
    // A name may have a `#` in it. Mostly that is a place on the page.
    let whole = place(words);
    let cut = words.find(['?', '#']).unwrap_or(words.len());
    let (path, rest) = if whole.exists() {
        (whole, "")
    } else {
        (place(&words[..cut]), &words[cut..])
    };
    if !is_path && !path.exists() {
        return None;
    }
    // Without the dots of `./page.html`.
    let path = path.components().collect();
    Some(format!("{}{rest}", of_file(&front(path))))
}

/// The page that a folder shows first.
fn front(path: PathBuf) -> PathBuf {
    let front = path.join("index.html");
    if front.is_file() { front } else { path }
}

/// The address of a file.
#[must_use]
pub fn of_file(path: &Path) -> String {
    use std::fmt::Write as _;

    let mut address = "file://".to_owned();
    let path = path.to_string_lossy().replace('\\', "/");
    if !path.starts_with('/') {
        address.push('/');
    }
    for byte in path.bytes() {
        if byte.is_ascii_alphanumeric() || b"/-._~:@!$&'()*+,;=".contains(&byte) {
            address.push(char::from(byte));
        } else {
            let _ = write!(address, "%{byte:02X}");
        }
    }
    address
}

/// The file that an address leads to.
pub(crate) fn path_of(address: &str) -> Option<PathBuf> {
    let path = address.strip_prefix("file://")?;
    let path = path.split(['?', '#']).next().unwrap_or_default();
    // Windows has its drives first: `/C:/page.html`.
    let drive = path.strip_prefix('/').filter(|own| {
        let mut own = own.chars();
        own.next().is_some_and(|own| own.is_ascii_alphabetic()) && own.next() == Some(':')
    });
    Some(PathBuf::from(unescaped(drive.unwrap_or(path))))
}

/// Letters that an address has as numbers, as in `%C3%A4`.
#[must_use]
pub fn unescaped(text: &str) -> String {
    let mut parts = text.split('%');
    let mut bytes = parts.next().unwrap_or_default().as_bytes().to_vec();
    for part in parts {
        let own = part
            .get(..2)
            .and_then(|own| u8::from_str_radix(own, 16).ok());
        bytes.push(own.unwrap_or(b'%'));
        bytes.extend(&part.as_bytes()[if own.is_some() { 2 } else { 0 }..]);
    }
    String::from_utf8(bytes).unwrap_or_else(|_| text.to_owned())
}

#[cfg(test)]
#[path = "address_tests.rs"]
mod tests;
