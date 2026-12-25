//
//  Zoba
//  look.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Asks the Mac what it sees in a photo, and how beautiful that is.

use std::{collections::HashMap, sync::LazyLock};

use objc2::runtime::AnyClass;
use objc2_vision::{VNCalculateImageAestheticsScoresRequest, VNClassifyImageRequest};

use crate::vision::Vision;

/// What it isn't this sure of, from 0 to 1, isn't there.
const SURE: f32 = 0.1;

/// What the Mac says about a picture.
#[derive(Clone, Debug, Default)]
pub(crate) struct Look {
    /// How beautiful it is, from -1, which nobody wants to look at, to 1.
    /// There is none before macOS 15.
    pub(crate) score: Option<f32>,
    /// Whether it is only there to show or remember something, as pictures of
    /// receipts and of things for sale are.
    pub(crate) is_plain: bool,
    /// What is in it, as named in [`THINGS`], and how sure it is of that.
    pub(crate) things: HashMap<String, f32>,
}

/// Everything a Mac can see in a picture, such as `bread` and `living_room`.
pub(crate) static THINGS: LazyLock<Vec<String>> = LazyLock::new(|| {
    // SAFETY: both only make something new and read from it.
    let things = unsafe { VNClassifyImageRequest::new().supportedIdentifiersAndReturnError() };
    let things = things.map(|things| things.iter().map(|own| own.to_string()).collect());
    things.unwrap_or_default()
});

/// Looks at a picture. There is nothing to say about what can't be read.
pub(crate) fn look(file: &[u8]) -> Look {
    let vision = Vision::of(file);
    // SAFETY: it is made without any arguments.
    let things = unsafe { VNClassifyImageRequest::new() };
    let can_judge = AnyClass::get(c"VNCalculateImageAestheticsScoresRequest").is_some();
    // SAFETY: the class is there, and it is made without any arguments.
    let score = can_judge.then(|| unsafe { VNCalculateImageAestheticsScoresRequest::new() });
    // One that fails has no answer, and the other one may still have its own.
    let _ = vision.ask(&things);
    let _ = score.as_ref().map(|own| vision.ask(own));
    // SAFETY: the requests were made and have been performed, and the rest only
    // reads what they found.
    let (things, score) = unsafe {
        let things = things.results().map(|all| {
            let all = all.iter().filter(|own| own.confidence() >= SURE);
            all.map(|own| (own.identifier().to_string(), own.confidence()))
                .collect()
        });
        let score = score.and_then(|own| own.results()?.firstObject());
        (
            things,
            score.map(|own| (own.overallScore(), own.isUtility())),
        )
    };
    let score = score.filter(|(own, _)| own.is_finite());
    Look {
        score: score.map(|(own, _)| own),
        is_plain: score.is_some_and(|(_, is_plain)| is_plain),
        things: things.unwrap_or_default(),
    }
}

#[cfg(test)]
#[path = "look_tests.rs"]
mod tests;
