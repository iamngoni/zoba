//
//  Zoba
//  windows.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! The graphics card on Windows.

use skia_safe::gpu::{self, DirectContext, Protected, d3d};
use windows::Win32::Graphics::{
    Direct3D::D3D_FEATURE_LEVEL_11_0,
    Direct3D12::{D3D12_COMMAND_QUEUE_DESC, D3D12CreateDevice, ID3D12CommandQueue, ID3D12Device},
    Dxgi::{
        CreateDXGIFactory2, DXGI_CREATE_FACTORY_FLAGS, DXGI_GPU_PREFERENCE_HIGH_PERFORMANCE,
        IDXGIAdapter1, IDXGIFactory6,
    },
};

pub fn gpu() -> DirectContext {
    // SAFETY: everything handed over is there until each call is done, and
    // Skia keeps what it needs.
    unsafe {
        let factory: IDXGIFactory6 = CreateDXGIFactory2(DXGI_CREATE_FACTORY_FLAGS(0)).unwrap();
        let adapter: IDXGIAdapter1 = factory
            .EnumAdapterByGpuPreference(0, DXGI_GPU_PREFERENCE_HIGH_PERFORMANCE)
            .unwrap();
        let mut device: Option<ID3D12Device> = None;
        D3D12CreateDevice(&adapter, D3D_FEATURE_LEVEL_11_0, &raw mut device).unwrap();
        let device = device.unwrap();
        // It takes every kind of work when nobody says otherwise.
        let kind = D3D12_COMMAND_QUEUE_DESC::default();
        let queue: ID3D12CommandQueue = device.CreateCommandQueue(&raw const kind).unwrap();
        let backend = d3d::BackendContext {
            adapter,
            device,
            queue,
            memory_allocator: None,
            protected_context: Protected::No,
        };
        gpu::direct_contexts::make_d3d(&backend, None).unwrap()
    }
}
