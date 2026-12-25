//
//  Zoba
//  linux.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! The graphics card on Linux.

#[path = "../../src/canvas/surface/linux/vulkan.rs"]
mod vulkan;

use skia_safe::gpu::DirectContext;

pub fn gpu() -> DirectContext {
    // It has to be there for as long as anything is drawn, which is always.
    let vulkan = Box::leak(Box::new(vulkan::Vulkan::find().unwrap()));
    vulkan.skia().clone()
}
