//
//  Zoba
//  title.rs
//
//  Created by Ngonidzashe Mangudya on 26/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What a file is called that has its name from something people have typed.

/// A title as a file can have it on every system: `Home / dark` is
/// `Home - dark`. There may be nothing left of it.
#[must_use]
pub fn file_title(title: &str) -> String {
    let clean: String = title
        .chars()
        .map(|letter| match letter {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '-',
            letter if letter.is_control() => ' ',
            letter => letter,
        })
        .collect();
    let clean = clean.split_whitespace().collect::<Vec<_>>().join(" ");
    clean.trim_matches(['.', ' ']).to_owned()
}

#[cfg(test)]
#[path = "title_tests.rs"]
mod tests;
