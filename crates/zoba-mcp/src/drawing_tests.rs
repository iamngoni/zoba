//
//  Zoba
//  drawing_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use crate::testing::Office;

#[test]
fn a_drawing_becomes_layers_of_the_size_it_is_wanted_in() {
    let office = Office::new();
    let svg =
        b"<svg viewBox='0 0 40 20'><title>Two  &amp; one</title><rect width='10' height='20'/>\
        <text x='12' y='15' font-family='Inter' font-size='10'>One</text></svg>";
    let own = office.desk.drawing(svg, None).unwrap();
    assert_eq!((own.width, own.height), (40.0, 20.0));
    assert_eq!(own.title.as_deref(), Some("Two & one"));
    assert_eq!(own.families().into_iter().collect::<Vec<_>>(), ["Inter"]);
    assert_eq!(own.count(), 2);
    let small = office
        .desk
        .drawing(svg, Some((f64::INFINITY, 5.0)))
        .unwrap();
    assert_eq!((small.width, small.height), (10.0, 5.0));
    assert_eq!(small.layers[1]["size"], 2.5);
    let wrong = office.desk.drawing(b"<svg><g></svg>", None).unwrap_err();
    assert!(wrong.to_string().starts_with("the SVG can't be read: "));
}
