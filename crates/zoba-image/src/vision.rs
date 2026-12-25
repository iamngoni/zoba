//
//  Zoba
//  vision.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! The way to ask macOS about a picture.

use std::sync::{Mutex, MutexGuard, PoisonError};

use objc2::{AllocAnyThread as _, rc::Retained};
use objc2_foundation::{NSArray, NSData, NSDictionary, NSError};
use objc2_vision::{VNImageRequestHandler, VNRequest};

/// Vision does parts of its work in a queue with only so many places. When
/// several ask at once, those that have a place wait for parts that never get
/// one, for good.
static TURN: Mutex<()> = Mutex::new(());

/// A picture to ask about. While there is one, nobody else asks.
pub(crate) struct Vision {
    handler: Retained<VNImageRequestHandler>,
    _turn: MutexGuard<'static, ()>,
}

impl Vision {
    /// Waits until it is one's turn.
    pub(crate) fn of(file: &[u8]) -> Self {
        let turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
        let handler = VNImageRequestHandler::initWithData_options(
            VNImageRequestHandler::alloc(),
            &NSData::with_bytes(file),
            &NSDictionary::new(),
        );
        Self {
            handler,
            _turn: turn,
        }
    }

    /// Asks one thing, and waits for the answer, which the request has then.
    pub(crate) fn ask(&self, request: &VNRequest) -> Result<(), Retained<NSError>> {
        let requests = NSArray::from_slice(&[request]);
        self.handler.performRequests_error(&requests)
    }

    pub(crate) fn handler(&self) -> &VNImageRequestHandler {
        &self.handler
    }
}
