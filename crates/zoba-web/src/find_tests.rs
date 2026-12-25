//
//  Zoba
//  find_tests.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for finding a browser.

use std::fs;

use super::*;

#[test]
fn the_usual_one_comes_first_wherever_it_is() {
    let here = tempfile::tempdir().unwrap();
    let [all, own] = ["all", "own"].map(|name| here.path().join(name));
    let folders = [all.clone(), own.clone()];
    assert_eq!(browser(&folders), None);
    let put = |folder: &PathBuf, program: &str| {
        let path = folder.join(program);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, "").unwrap();
        path
    };
    let edge = put(&all, KNOWN[2].1);
    assert_eq!(browser(&folders), Some(("Edge", edge)));
    let chrome = put(&own, KNOWN[0].1);
    assert_eq!(browser(&folders), Some(("Chrome", chrome)));
}
