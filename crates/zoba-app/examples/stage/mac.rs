//
//  Zoba
//  mac.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! The graphics card of a Mac.

use objc2::rc::Retained;
use objc2_metal::{MTLCreateSystemDefaultDevice, MTLDevice};
use skia_safe::gpu::{self, DirectContext, mtl};

pub fn gpu() -> DirectContext {
    let device = MTLCreateSystemDefaultDevice().unwrap();
    let queue = device.newCommandQueue().unwrap();
    // SAFETY: Skia keeps both for as long as it needs them.
    let backend = unsafe {
        mtl::BackendContext::new(
            Retained::as_ptr(&device).cast_mut().cast(),
            Retained::as_ptr(&queue).cast_mut().cast(),
        )
    };
    gpu::direct_contexts::make_metal(&backend, None).unwrap()
}
