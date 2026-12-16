//! Optional Windows pacing. Never run on input or audio threads.
use super::Gfx;
use ash::{nv::low_latency2, vk};
use vk::LatencyMarkerNV as Marker;

fn parse(mode: &str) -> Option<bool> {
    match mode {
        "on" | "1" => Some(false),
        "boost" => Some(true),
        _ => None,
    }
}

#[test]
fn reflex_requires_opt_in() {
    for value in ["", "0", "off", "bad"] {
        assert_eq!(parse(value), None);
    }
    assert_eq!(parse("on"), Some(false));
    assert_eq!(parse("boost"), Some(true));
}

pub(super) unsafe fn request(instance: &ash::Instance, pd: vk::PhysicalDevice) -> Option<bool> {
    let boost = parse(&std::env::var("RSU_REFLEX").ok()?)?;
    let extensions = instance.enumerate_device_extension_properties(pd).unwrap_or_default();
    if ![low_latency2::NAME, ash::khr::present_id::NAME]
        .iter()
        .all(|n| extensions.iter().any(|e| e.extension_name_as_c_str().ok() == Some(*n)))
    {
        eprintln!("reflex=off missing low_latency2 or present_id");
        return None;
    }
    let mut id = vk::PhysicalDevicePresentIdFeaturesKHR::default();
    let mut sem = vk::PhysicalDeviceTimelineSemaphoreFeatures::default();
    instance.get_physical_device_features2(
        pd,
        &mut vk::PhysicalDeviceFeatures2::default().push_next(&mut id).push_next(&mut sem),
    );
    if id.present_id == 0 || sem.timeline_semaphore == 0 {
        eprintln!("reflex=off missing timeline or present ID feature");
        return None;
    }
    Some(boost)
}

pub(super) struct Reflex {
    api: low_latency2::Device,
    boost: bool,
    semaphore: vk::Semaphore,
    value: u64,
    completed: u64,
    pub enabled: bool,
    pub started: bool,
}
impl Reflex {
    pub unsafe fn new(instance: &ash::Instance, device: &ash::Device, boost: bool) -> Option<Self> {
        for name in [c"vkLatencySleepNV", c"vkSetLatencySleepModeNV", c"vkSetLatencyMarkerNV"] {
            if instance.get_device_proc_addr(device.handle(), name.as_ptr()).is_none() {
                eprintln!("reflex=off missing {name:?}");
                return None;
            }
        }
        let mut ty = vk::SemaphoreTypeCreateInfo::default().semaphore_type(vk::SemaphoreType::TIMELINE);
        let semaphore = match device.create_semaphore(&vk::SemaphoreCreateInfo::default().push_next(&mut ty), None) {
            Ok(s) => s,
            Err(e) => {
                eprintln!("reflex=off semaphore: {e:?}");
                return None;
            }
        };
        Some(Self {
            api: low_latency2::Device::new(instance, device),
            boost,
            semaphore,
            value: 0,
            completed: 0,
            enabled: true,
            started: false,
        })
    }
    pub unsafe fn configure(&mut self, chain: vk::SwapchainKHR) {
        self.started = false;
        if !self.enabled {
            return;
        }
        let mode = vk::LatencySleepModeInfoNV::default().low_latency_mode(true).low_latency_boost(self.boost);
        let result = (self.api.fp().set_latency_sleep_mode_nv)(self.api.device(), chain, &mode);
        self.enabled = result == vk::Result::SUCCESS;
        if self.enabled {
            eprintln!("reflex={} configured", if self.boost { "boost" } else { "on" });
        } else {
            eprintln!("reflex=off configure: {result:?}");
        }
    }
    unsafe fn sleep(&mut self, device: &ash::Device, chain: vk::SwapchainKHR) -> Result<(), vk::Result> {
        self.value += 1;
        let info = vk::LatencySleepInfoNV::default().signal_semaphore(self.semaphore).value(self.value);
        (self.api.fp().latency_sleep_nv)(device.handle(), chain, &info).result()?;
        device.wait_semaphores(
            &vk::SemaphoreWaitInfo::default().semaphores(&[self.semaphore]).values(&[self.value]),
            8_000_000,
        )?;
        self.completed += 1;
        Ok(())
    }
    pub unsafe fn destroy(&self, device: &ash::Device) {
        eprintln!("reflex sleeps={} completed={}", self.value, self.completed);
        device.destroy_semaphore(self.semaphore, None);
    }
}
impl Gfx {
    pub fn reflex_begin(&mut self) {
        if self.needs_recreate || self.images.is_empty() {
            return;
        }
        let Some(r) = self.reflex.as_mut().filter(|r| r.enabled && !r.started) else {
            return;
        };
        // SAFETY: active swapchain, dedicated monotonic timeline, same render thread.
        unsafe {
            if let Err(e) = r.sleep(&self.device, self.swapchain) {
                r.enabled = false;
                let reset =
                    (r.api.fp().set_latency_sleep_mode_nv)(self.device.handle(), self.swapchain, std::ptr::null());
                if reset != vk::Result::SUCCESS {
                    self.needs_recreate = true;
                }
                eprintln!("reflex=off sleep: {e:?}");
                return;
            }
        }
        r.started = true;
        self.mark(Marker::SIMULATION_START);
        self.mark(Marker::INPUT_SAMPLE);
    }
    pub fn reflex_render(&self) {
        self.mark(Marker::SIMULATION_END);
        self.mark(Marker::RENDERSUBMIT_START);
    }
    pub(super) fn reflex_id(&self) -> Option<u64> {
        self.reflex.as_ref().filter(|r| r.started).map(|r| r.value.max(self.present_id + 1))
    }
    pub(super) fn mark(&self, marker: Marker) {
        if let Some(r) = self.reflex.as_ref().filter(|r| r.started) {
            let info =
                vk::SetLatencyMarkerInfoNV::default().present_id(r.value.max(self.present_id + 1)).marker(marker);
            // SAFETY: markers are only emitted between begin and present on this chain.
            unsafe {
                (r.api.fp().set_latency_marker_nv)(self.device.handle(), self.swapchain, &info);
            }
        }
    }
}
