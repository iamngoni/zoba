//
//  Zoba
//  grid_tests.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use proptest::{collection::vec, prelude::*};

use super::*;

fn placed(spans: &[(usize, usize)], columns: usize) -> (Vec<(usize, usize)>, usize) {
    let (cells, rows) = cells(spans.iter().copied(), columns);
    (
        cells.iter().map(|cell| (cell.column, cell.row)).collect(),
        rows,
    )
}

#[test]
fn fills_rows_in_turn() {
    assert_eq!(
        placed(&[(1, 1); 5], 3),
        (vec![(0, 0), (1, 0), (2, 0), (0, 1), (1, 1)], 2)
    );
    assert_eq!(
        placed(&[(1, 1), (2, 1), (2, 1)], 2),
        (vec![(0, 0), (0, 1), (0, 2)], 3),
        "one that is too wide starts a new row"
    );
    assert_eq!(
        placed(&[(1, 2), (1, 1), (1, 1), (1, 1)], 2),
        (vec![(0, 0), (1, 0), (1, 1), (0, 2)], 3),
        "others go round one that is tall"
    );
    assert_eq!(
        placed(&[(9, 1)], 2),
        (vec![(0, 0)], 1),
        "nothing is wider than the grid"
    );
    assert_eq!(placed(&[], 2), (vec![], 0));
    assert_eq!(placed(&[(1, 1)], 0), (vec![(0, 0)], 1));
}

#[test]
fn shares_out_columns() {
    let columns = [
        Column::Is(50.0),
        Column::Hug,
        Column::Share(1.0),
        Column::Share(2.0),
    ];
    let (cells, _) = cells([(1, 1); 5].into_iter(), 4);
    let wishes = [10.0, 30.0, 20.0, 10.0, 0.0];
    assert_eq!(
        column_widths(&columns, &cells, &wishes, 10.0, Some(200.0)),
        [50.0, 30.0, 30.0, 60.0]
    );
    assert_eq!(
        column_widths(&columns, &cells, &wishes, 10.0, None),
        [50.0, 30.0, 20.0, 40.0],
        "a grid that hugs keeps the shares in proportion"
    );
    assert_eq!(
        column_widths(&columns, &cells, &wishes, 10.0, Some(20.0)),
        [50.0, 30.0, 0.0, 0.0]
    );
}

#[test]
fn wide_layers_ask_for_room_too() {
    let hug = [Column::Hug, Column::Hug];
    let (all, _) = cells([(2, 1), (1, 1), (1, 1)].into_iter(), 2);
    assert_eq!(
        column_widths(&hug, &all, &[100.0, 20.0, 30.0], 10.0, None),
        [20.0, 70.0]
    );
    assert_eq!(
        column_widths(&hug, &all, &[10.0, 20.0, 30.0], 10.0, None),
        [20.0, 30.0]
    );
    let shares = [Column::Share(1.0), Column::Share(3.0)];
    assert_eq!(
        column_widths(&shares, &all, &[90.0, 5.0, 5.0], 10.0, None),
        [20.0, 60.0]
    );
}

#[test]
fn rows_are_as_tall_as_what_is_in_them() {
    let (all, rows) = cells([(1, 1), (1, 2), (1, 1), (1, 1)].into_iter(), 2);
    assert_eq!(rows, 3);
    assert_eq!(
        row_heights(
            rows,
            &all,
            &[Some(10.0), Some(50.0), Some(20.0), Some(5.0)],
            10.0,
            None
        ),
        [10.0, 30.0, 5.0]
    );
    assert_eq!(
        row_heights(
            rows,
            &all,
            &[Some(10.0), None, Some(20.0), None],
            10.0,
            Some(100.0)
        ),
        [10.0, 20.0, 50.0],
        "a row where everything fills takes what is left"
    );
    assert_eq!(row_heights(0, &[], &[], 10.0, Some(100.0)), [] as [f64; 0]);
}

#[test]
fn reaches_over_gaps() {
    let sizes = [10.0, 20.0, 30.0];
    assert_eq!(reach(&sizes, 0, 1, 5.0), (0.0, 10.0));
    assert_eq!(reach(&sizes, 1, 2, 5.0), (15.0, 55.0));
}

proptest! {
    #![proptest_config(zoba_file::testing::config(256))]

    #[test]
    fn cells_never_overlap(spans in vec((1usize..5, 1usize..4), 0..24), columns in 1usize..6) {
        let (cells, rows) = cells(spans.into_iter(), columns);
        let mut taken = std::collections::HashSet::new();
        for cell in &cells {
            prop_assert!(cell.column + cell.columns <= columns && cell.row + cell.rows <= rows);
            for row in cell.row..cell.row + cell.rows {
                for column in cell.column..cell.column + cell.columns {
                    prop_assert!(taken.insert((row, column)));
                }
            }
        }
    }

    #[test]
    fn columns_fill_the_room(wishes in vec(0.0..80.0f64, 0..12), room in 0.0..500.0f64) {
        let columns = [Column::Hug, Column::Share(1.0), Column::Is(20.0), Column::Share(0.5)];
        let (cells, _) = cells(std::iter::repeat_n((1, 1), wishes.len()), 4);
        let widths = column_widths(&columns, &cells, &wishes, 4.0, Some(room));
        let all = widths.iter().sum::<f64>() + 12.0;
        prop_assert!((all - room.max(widths[0] + 32.0)).abs() < 1e-6);
    }
}
