//
//  Zoba
//  grid.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Places layers in columns and rows.

use zoba_doc::Column;

/// The part of a grid one layer covers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cell {
    /// The first column it is in.
    pub column: usize,
    /// The first row it is in.
    pub row: usize,
    /// How many columns it covers.
    pub columns: usize,
    /// How many rows it covers.
    pub rows: usize,
}

/// Gives each layer the next free place that is big enough, row by row, and
/// says how many rows that takes.
pub(crate) fn cells(
    spans: impl Iterator<Item = (usize, usize)>,
    columns: usize,
) -> (Vec<Cell>, usize) {
    let columns = columns.max(1);
    let mut taken: Vec<bool> = Vec::new();
    let mut cells = Vec::new();
    let mut from = 0;
    for (wide, tall) in spans {
        let (wide, tall) = (wide.clamp(1, columns), tall.max(1));
        let free = |at: usize, taken: &[bool]| {
            at % columns + wide <= columns
                && (0..tall).all(|down| {
                    (0..wide).all(|across| {
                        !taken
                            .get(at + down * columns + across)
                            .copied()
                            .unwrap_or(false)
                    })
                })
        };
        let mut at = from;
        while !free(at, &taken) {
            at += 1;
        }
        let end = at + (tall - 1) * columns + wide;
        if taken.len() < end {
            taken.resize(end, false);
        }
        for down in 0..tall {
            taken[at + down * columns..][..wide].fill(true);
        }
        cells.push(Cell {
            column: at % columns,
            row: at / columns,
            columns: wide,
            rows: tall,
        });
        from = at + wide;
    }
    (cells, taken.len().div_ceil(columns))
}

fn spaces(count: usize, gap: f64) -> f64 {
    #[expect(clippy::cast_precision_loss, reason = "nobody has that many columns")]
    let spaces = count.saturating_sub(1) as f64;
    spaces * gap
}

/// How wide each column is. `wishes` is how wide each layer would like to be,
/// with nothing for one that fills. Without `room` the grid hugs, so columns
/// that share are as wide as what is in them asks for.
pub(crate) fn column_widths(
    columns: &[Column],
    cells: &[Cell],
    wishes: &[f64],
    gap: f64,
    room: Option<f64>,
) -> Vec<f64> {
    let mut widths: Vec<f64> = columns
        .iter()
        .map(|column| {
            if let Column::Is(width) = column {
                *width
            } else {
                0.0
            }
        })
        .collect();
    let mut wide = Vec::new();
    for (cell, wish) in cells.iter().zip(wishes) {
        if cell.columns > 1 {
            wide.push((cell, *wish));
        } else if columns.get(cell.column) == Some(&Column::Hug) {
            widths[cell.column] = widths[cell.column].max(*wish);
        }
    }
    let span = |cell: &Cell| cell.column..(cell.column + cell.columns).min(columns.len());
    for (cell, wish) in &wide {
        let has: f64 = widths[span(cell)].iter().sum::<f64>() + spaces(cell.columns, gap);
        let shares = columns[span(cell)]
            .iter()
            .any(|column| matches!(column, Column::Share(_)));
        let last = span(cell).rev().find(|at| columns[*at] == Column::Hug);
        if let (false, Some(last)) = (shares, last) {
            widths[last] += (wish - has).max(0.0);
        }
    }
    let share = |at: usize| {
        if let Column::Share(share) = columns[at] {
            share.max(0.0)
        } else {
            0.0
        }
    };
    let shares: f64 = (0..columns.len()).map(share).sum();
    if shares > 0.0 {
        let unit = if let Some(room) = room {
            (room - widths.iter().sum::<f64>() - spaces(columns.len(), gap)).max(0.0) / shares
        } else {
            let asked = cells.iter().zip(wishes).map(|(cell, wish)| {
                let held: f64 = widths[span(cell)].iter().sum::<f64>() + spaces(cell.columns, gap);
                let shares: f64 = span(cell).map(share).sum();
                if shares > 0.0 {
                    (wish - held).max(0.0) / shares
                } else {
                    0.0
                }
            });
            asked.fold(0.0, f64::max)
        };
        for (at, width) in widths.iter_mut().enumerate() {
            if share(at) > 0.0 {
                *width = unit * share(at);
            }
        }
    }
    widths
}

/// How tall each row is. `wishes` is `None` for a layer that fills. Rows where
/// everything fills share what is left of `room`.
pub(crate) fn row_heights(
    count: usize,
    cells: &[Cell],
    wishes: &[Option<f64>],
    gap: f64,
    room: Option<f64>,
) -> Vec<f64> {
    let mut heights = vec![0.0_f64; count];
    let mut fills = vec![None; count];
    for (cell, wish) in cells.iter().zip(wishes).filter(|(cell, _)| cell.rows == 1) {
        heights[cell.row] = heights[cell.row].max(wish.unwrap_or(0.0));
        fills[cell.row] = Some(fills[cell.row].unwrap_or(true) && wish.is_none());
    }
    for (cell, wish) in cells.iter().zip(wishes).filter(|(cell, _)| cell.rows > 1) {
        let span = cell.row..cell.row + cell.rows;
        let has: f64 = heights[span.clone()].iter().sum::<f64>() + spaces(cell.rows, gap);
        heights[span.end - 1] += (wish.unwrap_or(0.0) - has).max(0.0);
    }
    let open: Vec<usize> = (0..count).filter(|row| fills[*row] == Some(true)).collect();
    if let Some(room) = room.filter(|_| !open.is_empty()) {
        let left = room - heights.iter().sum::<f64>() - spaces(count, gap);
        #[expect(clippy::cast_precision_loss, reason = "nobody has that many rows")]
        let each = left.max(0.0) / open.len() as f64;
        for row in open {
            heights[row] += each;
        }
    }
    heights
}

/// Where a run of columns or rows starts, and how big it is.
pub(crate) fn reach(sizes: &[f64], from: usize, count: usize, gap: f64) -> (f64, f64) {
    #[expect(clippy::cast_precision_loss, reason = "nobody has that many columns")]
    let before = sizes[..from.min(sizes.len())].iter().sum::<f64>() + gap * from as f64;
    let end = (from + count).min(sizes.len());
    (
        before,
        sizes[from.min(end)..end].iter().sum::<f64>() + spaces(count, gap),
    )
}

#[cfg(test)]
#[path = "grid_tests.rs"]
mod tests;
