//
//  Zoba
//  names.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Finds things by name, and guesses what a name that isn't there was meant
//! to be.

/// How many letters have to be added, dropped, changed or swapped to turn
/// one word into another, whatever their case.
fn distance(from: &str, to: &str) -> usize {
    let letters = |word: &str| {
        word.chars()
            .flat_map(char::to_lowercase)
            .collect::<Vec<char>>()
    };
    let (from, to) = (letters(from), letters(to));
    let mut before = vec![0; to.len() + 1];
    let mut last: Vec<usize> = (0..=to.len()).collect();
    for (i, a) in from.iter().enumerate() {
        let mut row = vec![i + 1; to.len() + 1];
        for (j, b) in to.iter().enumerate() {
            row[j + 1] = (last[j] + usize::from(a != b))
                .min(last[j + 1] + 1)
                .min(row[j] + 1);
            if i > 0 && j > 0 && *a == to[j - 1] && from[i - 1] == *b {
                row[j + 1] = row[j + 1].min(before[j - 1] + 1);
            }
        }
        before = std::mem::replace(&mut last, row);
    }
    last[to.len()]
}

/// `a frame`, `an icon`.
pub(crate) fn a(what: &str) -> String {
    let article = if what.starts_with(['a', 'e', 'i', 'o']) {
        "an"
    } else {
        "a"
    };
    format!("{article} {what}")
}

/// A kind of layer with its name in quotes, cut short when it is long.
pub(crate) fn titled(kind: &str, name: &str) -> String {
    let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
    if name.is_empty() || name == kind {
        kind.to_owned()
    } else if name.chars().count() > 30 {
        format!(
            "{kind} \"{}…\"",
            name.chars().take(29).collect::<String>().trim_end()
        )
    } else {
        format!("{kind} \"{name}\"")
    }
}

/// The few names closest to one that isn't there, best first.
pub(crate) fn closest<'a>(wanted: &str, names: impl IntoIterator<Item = &'a str>) -> Vec<&'a str> {
    let most = (wanted.chars().count() / 3).max(2);
    let lower = wanted.to_lowercase();
    let mut close: Vec<(usize, &str)> = names
        .into_iter()
        .filter(|name| !name.is_empty())
        .filter_map(|name| {
            let far = distance(wanted, name);
            if far <= most {
                return Some((far, name));
            }
            let name_lower = name.to_lowercase();
            let holds = lower.chars().count() > 2
                && (name_lower.contains(&lower)
                    || (name_lower.chars().count() > 2 && lower.contains(&name_lower)));
            holds.then_some((most + 1, name))
        })
        .collect();
    close.sort_unstable();
    close.dedup();
    close.truncate(3);
    close.into_iter().map(|(_, name)| name).collect()
}

/// ". Did you mean `a` or `b`?", or nothing when nothing is close.
pub(crate) fn did_you_mean<'a>(wanted: &str, names: impl IntoIterator<Item = &'a str>) -> String {
    match closest(wanted, names).as_slice() {
        [] => String::new(),
        [one] => format!(". Did you mean `{one}`?"),
        [most @ .., last] => {
            let most: Vec<String> = most.iter().map(|name| format!("`{name}`")).collect();
            format!(". Did you mean {} or `{last}`?", most.join(", "))
        }
    }
}

#[cfg(test)]
#[path = "names_tests.rs"]
mod tests;
