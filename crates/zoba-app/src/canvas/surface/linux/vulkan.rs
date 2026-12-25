//
//  Zoba
//  vulkan.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! A graphics card that Skia draws on through Vulkan, without any window.
//!
//! Vulkan is looked for when Zoba runs. Where it isn't, or where only the
//! processor would play the part of a card, there is no [`Vulkan`].

use std::{
    ffi::c_void,
    mem, ptr,
    sync::{Mutex, PoisonError},
};

use ash::{
    Device, Entry, Instance,
    vk::{self, Handle as _},
};
use skia_safe::gpu::{
    self, DirectContext,
    vk::{BackendContext, GetProcOf, Version},
};

/// Skia needs this one, and every card of the last ten years has it.
const LEAST: u32 = vk::API_VERSION_1_1;

/// Drivers that nobody uses at the moment. They are never let go of: Skia calls
/// one even while its very last picture goes, and nobody can say when that is.
static SPARE: Mutex<Vec<Driver>> = Mutex::new(Vec::new());

/// Skia's way to a graphics card, and the card itself.
pub struct Vulkan {
    skia: DirectContext,
    /// There until this is dropped.
    driver: Option<Driver>,
}

/// A graphics card that is ready.
struct Driver {
    kind: vk::PhysicalDeviceType,
    card: vk::PhysicalDevice,
    device: Device,
    /// The number of its queue.
    family: u32,
    instance: Instance,
    /// What the functions of the others are in.
    entry: Entry,
}

impl Vulkan {
    /// The first graphics card there is. Vulkan names the one first that the
    /// user prefers. Skia does better on the processor than through one that
    /// only plays a card.
    pub fn find() -> Option<Self> {
        Self::among(|kind| kind != vk::PhysicalDeviceType::CPU)
    }

    /// The first one of a kind that will do.
    pub fn among(will_do: fn(vk::PhysicalDeviceType) -> bool) -> Option<Self> {
        let mut spare = SPARE.lock().unwrap_or_else(PoisonError::into_inner);
        let used = spare.iter().position(|own| will_do(own.kind));
        let used = used.map(|at| spare.swap_remove(at));
        drop(spare);
        let driver = match used {
            Some(driver) => driver,
            None => Driver::load(will_do)?,
        };
        Some(Self {
            skia: driver.skia()?,
            driver: Some(driver),
        })
    }

    /// What Skia draws with.
    pub const fn skia(&mut self) -> &mut DirectContext {
        &mut self.skia
    }
}

impl Drop for Vulkan {
    fn drop(&mut self) {
        let has_failed = self.skia.abandoned();
        // Pictures may be left that were made with it. They are empty then, and
        // ask nothing of the card any more.
        self.skia.release_resources_and_abandon();
        let Some(driver) = self.driver.take() else {
            return;
        };
        if has_failed {
            // It is of no use to anybody, but has to stay.
            mem::forget(driver);
        } else {
            let mut spare = SPARE.lock().unwrap_or_else(PoisonError::into_inner);
            spare.push(driver);
        }
    }
}

impl Driver {
    /// Gets the first card of a kind that will do ready.
    #[expect(unsafe_code, reason = "Vulkan is a library in C")]
    fn load(will_do: fn(vk::PhysicalDeviceType) -> bool) -> Option<Self> {
        // SAFETY: It is the library of the system, and it stays loaded for as
        // long as anything of it is used.
        let entry = unsafe { Entry::load() }.ok()?;
        let app = vk::ApplicationInfo::default().api_version(LEAST);
        let wanted = vk::InstanceCreateInfo::default().application_info(&app);
        // SAFETY: Everything `wanted` points at is alive.
        let instance = unsafe { entry.create_instance(&wanted, None) }.ok()?;
        // SAFETY: The instance has just been made.
        let cards = unsafe { instance.enumerate_physical_devices() }.unwrap_or_default();
        let found = cards.into_iter().find_map(|card| {
            // SAFETY: The card comes from this instance.
            let about = unsafe { instance.get_physical_device_properties(card) };
            let kind = about.device_type;
            let fits = about.api_version >= LEAST && will_do(kind);
            let (device, family) = fits.then(|| open(&instance, card))??;
            Some((kind, card, device, family))
        });
        let Some((kind, card, device, family)) = found else {
            // SAFETY: Nothing that was made with it is left.
            unsafe { instance.destroy_instance(None) };
            return None;
        };
        Some(Self {
            kind,
            card,
            device,
            family,
            instance,
            entry,
        })
    }

    /// Starts Skia on it.
    #[expect(unsafe_code, reason = "Vulkan is a library in C")]
    fn skia(&self) -> Option<DirectContext> {
        let find = |of: GetProcOf| -> *const c_void {
            // SAFETY: Skia asks for functions of what it was given below.
            let found = unsafe {
                match of {
                    GetProcOf::Instance(own, name) => self
                        .entry
                        .get_instance_proc_addr(vk::Instance::from_raw(own as _), name),
                    GetProcOf::Device(own, name) => self
                        .instance
                        .get_device_proc_addr(vk::Device::from_raw(own as _), name),
                }
            };
            found.map_or(ptr::null(), |own| own as _)
        };
        // SAFETY: The queue was asked for when the device was made, and only
        // whoever has this driver uses it.
        let queue = unsafe { self.device.get_device_queue(self.family, 0) };
        let backend = BackendContext::new_builder(
            self.instance.handle().as_raw() as _,
            self.card.as_raw() as _,
            self.device.handle().as_raw() as _,
            (queue.as_raw() as _, usize::try_from(self.family).ok()?),
            &find,
            Some(Version::new(1, 1, 0)),
        );
        // SAFETY: All of them are there until Zoba ends.
        let backend = unsafe { backend.build() };
        gpu::direct_contexts::make_vulkan(&backend, None)
    }
}

/// Opens a graphics card that can draw. The number is that of its queue.
#[expect(unsafe_code, reason = "Vulkan is a library in C")]
fn open(instance: &Instance, card: vk::PhysicalDevice) -> Option<(Device, u32)> {
    // SAFETY: The card comes from this instance.
    let families = unsafe { instance.get_physical_device_queue_family_properties(card) };
    let family = families
        .iter()
        .position(|own| own.queue_flags.contains(vk::QueueFlags::GRAPHICS))?;
    let family = u32::try_from(family).ok()?;
    let queues = [vk::DeviceQueueCreateInfo::default()
        .queue_family_index(family)
        .queue_priorities(&[1.0])];
    let wanted = vk::DeviceCreateInfo::default().queue_create_infos(&queues);
    // SAFETY: Everything `wanted` points at is alive.
    let device = unsafe { instance.create_device(card, &wanted, None) }.ok()?;
    Some((device, family))
}
