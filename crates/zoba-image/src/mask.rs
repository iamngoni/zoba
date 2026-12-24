//
//  Zoba
//  mask.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Asks the Mac what stands out in a picture.

use std::slice;

use objc2::{AllocAnyThread as _, rc::Retained, runtime::AnyClass};
use objc2_core_video::{
    CVPixelBuffer, CVPixelBufferGetBaseAddress, CVPixelBufferGetBytesPerRow,
    CVPixelBufferGetHeight, CVPixelBufferGetPixelFormatType, CVPixelBufferGetWidth,
    CVPixelBufferLockBaseAddress, CVPixelBufferLockFlags, CVPixelBufferUnlockBaseAddress,
    kCVPixelFormatType_OneComponent32Float, kCVReturnSuccess,
};
use objc2_foundation::{NSArray, NSData, NSDictionary, NSError};
use objc2_vision::{VNGenerateForegroundInstanceMaskRequest, VNImageRequestHandler, VNRequest};
use zoba_draw::Format;

use crate::pixels::Pixels;

/// Why there is no mask.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum CantMask {
    Nothing,
    TooOld,
    Failed(String),
}

/// How much of each pixel is in front, from 0 to 1.
pub(crate) fn mask(picture: &Pixels) -> Result<Vec<f32>, CantMask> {
    // Came with macOS 14.
    if AnyClass::get(c"VNGenerateForegroundInstanceMaskRequest").is_none() {
        return Err(CantMask::TooOld);
    }
    let failed =
        |error: Retained<NSError>| CantMask::Failed(error.localizedDescription().to_string());
    let file = picture
        .file(Format::Png)
        .map_err(|error| CantMask::Failed(error.to_string()))?;
    let handler = VNImageRequestHandler::initWithData_options(
        VNImageRequestHandler::alloc(),
        &NSData::with_bytes(&file),
        &NSDictionary::new(),
    );
    // SAFETY: the class is there, and it is made without any arguments.
    let request = unsafe { VNGenerateForegroundInstanceMaskRequest::new() };
    let one: &VNRequest = &request;
    handler
        .performRequests_error(&NSArray::from_slice(&[one]))
        .map_err(failed)?;
    // SAFETY: the request was made and has been performed.
    let results = unsafe { request.results() };
    let seen = results
        .and_then(|results| results.firstObject())
        .ok_or(CantMask::Nothing)?;
    // SAFETY: it is what was found with this very handler.
    let buffer = unsafe {
        let all = seen.allInstances();
        if all.count() == 0 {
            return Err(CantMask::Nothing);
        }
        seen.generateScaledMaskForImageForInstances_fromRequestHandler_error(&all, &handler)
    };
    let buffer = buffer.map_err(failed)?;
    let mask = read(&buffer, picture)
        .ok_or_else(|| CantMask::Failed("its mask can't be read".to_owned()))?;
    if mask.iter().any(|solid| *solid > 0.5) {
        Ok(mask)
    } else {
        Err(CantMask::Nothing)
    }
}

/// The values of a mask, which has to be as large as the picture.
fn read(buffer: &CVPixelBuffer, picture: &Pixels) -> Option<Vec<f32>> {
    let (width, height) = (picture.width, picture.height);
    let is_right = CVPixelBufferGetWidth(buffer) == width
        && CVPixelBufferGetHeight(buffer) == height
        && CVPixelBufferGetPixelFormatType(buffer) == kCVPixelFormatType_OneComponent32Float;
    if !is_right {
        return None;
    }
    let reads = CVPixelBufferLockFlags::ReadOnly;
    // SAFETY: the buffer is unlocked again below, with the same flags.
    if unsafe { CVPixelBufferLockBaseAddress(buffer, reads) } != kCVReturnSuccess {
        return None;
    }
    let start = CVPixelBufferGetBaseAddress(buffer).cast::<u8>();
    let long = CVPixelBufferGetBytesPerRow(buffer);
    let mut mask = Vec::with_capacity(width * height);
    if !start.is_null() && long >= width * 4 {
        for row in 0..height {
            // SAFETY: while the buffer is locked, it has `height` rows of
            // `long` bytes each, from `start` on, that nobody writes to.
            let bytes = unsafe { slice::from_raw_parts(start.add(row * long), width * 4) };
            let values = bytes.as_chunks::<4>().0;
            mask.extend(values.iter().map(|value| f32::from_ne_bytes(*value)));
        }
    }
    // SAFETY: it was locked above.
    unsafe { CVPixelBufferUnlockBaseAddress(buffer, reads) };
    (mask.len() == width * height).then_some(mask)
}
