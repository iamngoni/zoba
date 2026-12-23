//
//  Zoba
//  steps_tests.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for everyone's own steps.

use super::*;
use crate::Author;

fn agent() -> Author {
    Author::Agent {
        name: "Claude".into(),
        session: "s3ss10n1".into(),
    }
}

/// Steps after these changes, made one after another from version 1.
fn after(changes: &[(Author, Turn)]) -> AllSteps {
    let notes: Vec<Note> = changes
        .iter()
        .zip(1..)
        .map(|((by, turn), revision)| Note {
            revision,
            at: 0,
            by: by.clone(),
            what: "".into(),
            turn: turn.clone(),
        })
        .collect();
    AllSteps::of(&notes)
}

fn steps(undo: &[&[u64]], redo: &[&[u64]]) -> Steps {
    let owned = |steps: &[&[u64]]| steps.iter().map(|step| step.to_vec()).collect();
    Steps {
        undo: owned(undo),
        redo: owned(redo),
    }
}

#[test]
fn everyone_has_their_own() {
    let user = Author::User;
    let all = after(&[
        (user.clone(), Turn::New),
        (agent(), Turn::New),
        (user.clone(), Turn::New),
        (agent(), Turn::New),
    ]);
    assert_eq!(all.whose("user"), &steps(&[&[1], &[3]], &[]));
    assert_eq!(all.whose("s3ss10n1"), &steps(&[&[2], &[4]], &[]));
    assert_eq!(all.whose("nobody"), &Steps::default());
}

#[test]
fn undoing_moves_a_step_over_and_a_new_one_clears_the_rest() {
    let user = |turn| (Author::User, turn);
    let mut changes = vec![
        user(Turn::New),
        user(Turn::More),
        user(Turn::New),
        user(Turn::Undo(1)),
    ];
    assert_eq!(after(&changes).whose("user"), &steps(&[&[1, 2]], &[&[4]]));
    changes.push(user(Turn::Undo(1)));
    assert_eq!(after(&changes).whose("user"), &steps(&[], &[&[4], &[5]]));
    changes.push(user(Turn::Redo(1)));
    assert_eq!(after(&changes).whose("user"), &steps(&[&[6]], &[&[4]]));
    changes.push(user(Turn::More));
    assert_eq!(after(&changes).whose("user"), &steps(&[&[6, 7]], &[]));
}

#[test]
fn the_user_can_take_back_what_an_agent_did() {
    let back = Turn::Back {
        whose: "s3ss10n1".into(),
        steps: 1,
    };
    let all = after(&[
        (agent(), Turn::New),
        (agent(), Turn::New),
        (Author::User, back),
    ]);
    assert_eq!(all.whose("s3ss10n1"), &steps(&[&[1]], &[]));
    assert_eq!(all.whose("user"), &steps(&[&[3]], &[]));
}

#[test]
fn a_log_that_starts_in_the_middle_makes_sense() {
    let all = after(&[(Author::User, Turn::More), (Author::User, Turn::Undo(4))]);
    assert_eq!(all.whose("user"), &steps(&[], &[&[2]]));
}
