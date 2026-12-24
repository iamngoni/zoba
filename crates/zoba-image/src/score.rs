//
//  Zoba
//  score.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Asks the Mac how beautiful a photo is.

use objc2::{AllocAnyThread as _, runtime::AnyClass};
use objc2_foundation::{NSArray, NSData, NSDictionary};
use objc2_vision::{VNCalculateImageAestheticsScoresRequest, VNImageRequestHandler, VNRequest};

/// From -1, which nobody wants to look at, to 1. There is none before
/// macOS 15, and for what can't be read.
pub(crate) fn score(file: &[u8]) -> Option<f32> {
    AnyClass::get(c"VNCalculateImageAestheticsScoresRequest")?;
    let handler = VNImageRequestHandler::initWithData_options(
        VNImageRequestHandler::alloc(),
        &NSData::with_bytes(file),
        &NSDictionary::new(),
    );
    // SAFETY: the class is there, and it is made without any arguments.
    let request = unsafe { VNCalculateImageAestheticsScoresRequest::new() };
    let one: &VNRequest = &request;
    handler
        .performRequests_error(&NSArray::from_slice(&[one]))
        .ok()?;
    // SAFETY: the request was made and has been performed.
    let results = unsafe { request.results() };
    let seen = results?.firstObject()?;
    // SAFETY: this only reads a number.
    let score = unsafe { seen.overallScore() };
    score.is_finite().then_some(score)
}

#[cfg(test)]
#[path = "score_tests.rs"]
mod tests;
