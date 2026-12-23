//
//  Zoba
//  flow.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Breaks a row into lines.

use std::ops::Range;

/// The children on each line, when a line has `room`. `advances` is how much
/// of a line each child takes, or `None` for one that isn't in the row.
///
/// Without `room` there is only one line. A child too big for any line gets
/// one to itself.
pub(crate) fn lines(advances: &[Option<f64>], gap: f64, room: Option<f64>) -> Vec<Range<usize>> {
    let Some(room) = room else {
        return std::iter::once(0..advances.len())
            .filter(|line| !line.is_empty())
            .collect();
    };
    let mut lines = Vec::new();
    let mut start = 0;
    let mut used: Option<f64> = None;
    for (index, advance) in advances.iter().enumerate() {
        let Some(advance) = advance else {
            continue;
        };
        used = Some(match used {
            // Sums of fractions can be a hair more than the room they fill.
            Some(used) if used + gap + advance > room + 0.001 => {
                lines.push(start..index);
                start = index;
                *advance
            }
            Some(used) => used + gap + advance,
            None => *advance,
        });
    }
    if start < advances.len() {
        lines.push(start..advances.len());
    }
    lines
}

#[cfg(test)]
#[path = "flow_tests.rs"]
mod tests;
