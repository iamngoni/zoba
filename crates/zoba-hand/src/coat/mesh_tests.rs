//
//  Zoba
//  mesh_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for changing the points of a mesh.

use zoba_file::{Bind, Color, Real};

use super::*;

fn mesh() -> PaintKind {
    PaintKind::Mesh {
        columns: 3,
        rows: 2,
        colors: vec![Bind::Is(Color::BLACK); 6],
        points: Vec::new(),
    }
}

fn points(paint: &PaintKind) -> Vec<MeshPoint> {
    match paint {
        PaintKind::Mesh { points, .. } => points.clone(),
        _ => unreachable!(),
    }
}

fn get(point: Option<Point>) -> (f64, f64) {
    point.unwrap().map(Real::get).into()
}

#[test]
fn a_point_moves_and_the_others_stay() {
    let mut paint = mesh();
    move_point(&mut paint, 1, (0.6, 0.2));
    let own = points(&paint);
    assert_eq!(own.len(), 6);
    let at: Vec<_> = own.iter().map(|own| get(Some(own.at))).collect();
    assert_eq!(
        at,
        [
            (0.0, 0.0),
            (0.6, 0.2),
            (1.0, 0.0),
            (0.0, 1.0),
            (0.5, 1.0),
            (1.0, 1.0)
        ]
    );
    assert!(own.iter().all(|own| own.handles == [None; 4]));
    // There are no more of them.
    move_point(&mut paint, 9, (0.0, 0.0));
    assert_eq!(points(&paint), own);
    let mut plain = PaintKind::Solid(Bind::Is(Color::BLACK));
    move_point(&mut plain, 0, (0.0, 0.0));
    move_bend(&mut plain, 0, 0, (0.0, 0.0), false);
    let_go(&mut plain, 0, None);
    assert_eq!(plain, PaintKind::Solid(Bind::Is(Color::BLACK)));
}

#[test]
fn a_handle_takes_the_one_across_from_it_along() {
    let mut paint = mesh();
    // The one on the right of the point in the middle.
    move_bend(&mut paint, 1, 1, (0.5, 0.3), false);
    let own = points(&paint)[1].handles;
    assert_eq!(get(own[1]), (0.0, 0.3));
    let (x, y) = get(own[0]);
    assert!(x.abs() < 1e-9 && y < -0.1, "as long as it was: {x} {y}");
    assert_eq!([own[2], own[3]], [None, None]);

    let mut paint = mesh();
    move_bend(&mut paint, 1, 1, (0.5, 0.3), true);
    assert_eq!(points(&paint)[1].handles[0], None);
    // At the edge there is only one.
    move_bend(&mut paint, 0, 1, (0.2, 0.2), false);
    let own = points(&paint)[0].handles;
    assert_eq!((own[0], get(own[1])), (None, (0.2, 0.2)));

    let_go(&mut paint, 0, Some(1));
    assert_eq!(points(&paint)[0].handles, [None; 4]);
    let_go(&mut paint, 1, None);
    assert_eq!(points(&paint)[1].handles, [None; 4]);
    move_bend(&mut paint, 77, 1, (0.2, 0.2), false);
}
