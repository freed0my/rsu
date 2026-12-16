//! Win32 only. Never present an application-controlled chain without ownership.
use super::{Gfx, SurfaceHandle};
use ash::{ext::full_screen_exclusive as fse, khr::get_surface_capabilities2 as caps2, vk};
use std::ffi::c_char;
use windows_sys::Win32::{
    Foundation::HWND,
    Graphics::Gdi::{MonitorFromWindow, MONITOR_DEFAULTTONULL},
};

pub(super) unsafe fn instance_extensions(
    entry: &ash::Entry,
    surface: SurfaceHandle,
    base: [*const c_char; 2],
) -> (Vec<*const c_char>, Option<HWND>) {
    let mut names = base.to_vec();
    let SurfaceHandle::Win32 { hwnd, exclusive: true, .. } = surface else { return (names, None) };
    if entry
        .enumerate_instance_extension_properties(None)
        .unwrap_or_default()
        .iter()
        .any(|e| e.extension_name_as_c_str().ok() == Some(caps2::NAME))
    {
        names.push(caps2::NAME.as_ptr());
        (names, Some(hwnd))
    } else {
        eprintln!("fullscreen=borderless missing VK_KHR_get_surface_capabilities2");
        (names, None)
    }
}

pub(super) unsafe fn supported(instance: &ash::Instance, pd: vk::PhysicalDevice) -> bool {
    let found = instance
        .enumerate_device_extension_properties(pd)
        .unwrap_or_default()
        .iter()
        .any(|e| e.extension_name_as_c_str().ok() == Some(fse::NAME));
    if !found {
        eprintln!("fullscreen=borderless missing VK_EXT_full_screen_exclusive");
    }
    found
}

pub(super) struct Access {
    hwnd: HWND,
    caps: caps2::Instance,
    modes: fse::Instance,
    control: fse::Device,
    focused: bool,
    held: bool,
    blocked: bool,
}

impl Access {
    pub(super) fn new(hwnd: HWND, entry: &ash::Entry, instance: &ash::Instance, device: &ash::Device) -> Self {
        Self {
            hwnd,
            caps: caps2::Instance::new(entry, instance),
            modes: fse::Instance::new(entry, instance),
            control: fse::Device::new(instance, device),
            focused: true,
            held: false,
            blocked: false,
        }
    }

    pub(super) unsafe fn release(&mut self, chain: vk::SwapchainKHR) {
        if std::mem::take(&mut self.held) {
            if let Err(e) = self.control.release_full_screen_exclusive_mode(chain) {
                eprintln!("fullscreen release: {e:?}");
            }
        }
    }

    pub(super) unsafe fn create(
        &mut self,
        pd: vk::PhysicalDevice,
        loader: &ash::khr::swapchain::Device,
        info: vk::SwapchainCreateInfoKHR<'_>,
    ) -> Result<vk::SwapchainKHR, vk::Result> {
        debug_assert_eq!(info.old_swapchain, vk::SwapchainKHR::null());
        if self.focused && !self.blocked {
            match self.attempt(pd, loader, info) {
                Ok(chain) => {
                    self.held = true;
                    eprintln!("fullscreen=exclusive acquired");
                    return Ok(chain);
                }
                Err(e) => {
                    self.blocked = true;
                    eprintln!("fullscreen=borderless exclusive unavailable: {e:?}");
                }
            }
        }
        loader.create_swapchain(&info, None)
    }

    unsafe fn attempt(
        &self,
        pd: vk::PhysicalDevice,
        loader: &ash::khr::swapchain::Device,
        info: vk::SwapchainCreateInfoKHR<'_>,
    ) -> Result<vk::SwapchainKHR, vk::Result> {
        let monitor = MonitorFromWindow(self.hwnd, MONITOR_DEFAULTTONULL);
        if monitor.is_null() {
            return Err(vk::Result::ERROR_INITIALIZATION_FAILED);
        }
        let win = vk::SurfaceFullScreenExclusiveWin32InfoEXT::default().hmonitor(monitor as isize);
        let policy = vk::SurfaceFullScreenExclusiveInfoEXT::default()
            .full_screen_exclusive(vk::FullScreenExclusiveEXT::APPLICATION_CONTROLLED);
        let (mut w, mut p) = (win, policy);
        let query =
            vk::PhysicalDeviceSurfaceInfo2KHR::default().surface(info.surface).push_next(&mut w).push_next(&mut p);
        let mut support = vk::SurfaceCapabilitiesFullScreenExclusiveEXT::default();
        let mut result = vk::SurfaceCapabilities2KHR::default().push_next(&mut support);
        self.caps.get_physical_device_surface_capabilities2(pd, &query, &mut result)?;
        let caps = result.surface_capabilities;
        if support.full_screen_exclusive_supported == 0
            || !compatible(&caps, &info)
            || !self.modes.get_physical_device_surface_present_modes2(pd, &query)?.contains(&info.present_mode)
        {
            return Err(vk::Result::ERROR_FEATURE_NOT_PRESENT);
        }
        let n = self.caps.get_physical_device_surface_formats2_len(pd, &query)?;
        let mut formats = vec![vk::SurfaceFormat2KHR::default(); n];
        self.caps.get_physical_device_surface_formats2(pd, &query, &mut formats)?;
        if !formats.iter().any(|f| {
            f.surface_format.format == info.image_format && f.surface_format.color_space == info.image_color_space
        }) {
            return Err(vk::Result::ERROR_FORMAT_NOT_SUPPORTED);
        }
        let (mut w, mut p) = (win, policy);
        let chain = loader.create_swapchain(&info.push_next(&mut w).push_next(&mut p), None)?;
        if let Err(e) = self.control.acquire_full_screen_exclusive_mode(chain) {
            loader.destroy_swapchain(chain, None);
            return Err(e);
        }
        Ok(chain)
    }
}

fn compatible(c: &vk::SurfaceCapabilitiesKHR, i: &vk::SwapchainCreateInfoKHR<'_>) -> bool {
    let e = i.image_extent;
    (c.current_extent.width == u32::MAX || c.current_extent == e)
        && (c.min_image_extent.width..=c.max_image_extent.width).contains(&e.width)
        && (c.min_image_extent.height..=c.max_image_extent.height).contains(&e.height)
        && i.min_image_count >= c.min_image_count
        && (c.max_image_count == 0 || i.min_image_count <= c.max_image_count)
        && c.supported_usage_flags.contains(i.image_usage)
        && c.supported_transforms.contains(i.pre_transform)
        && c.supported_composite_alpha.contains(i.composite_alpha)
}

impl Gfx {
    pub fn fullscreen_focus(&mut self, focused: bool) {
        if let Some(a) = &mut self.exclusive {
            if a.focused != focused {
                a.focused = focused;
                a.blocked = false;
                self.needs_recreate = true;
            }
        }
    }
    pub(super) fn exclusive_lost(&mut self) {
        if let Some(a) = &mut self.exclusive {
            a.held = false;
            a.blocked = true;
        }
        self.needs_recreate = true;
        eprintln!("fullscreen=borderless exclusive lost");
    }
}

#[test]
fn exclusive_limits() {
    let size = vk::Extent2D { width: 1920, height: 1080 };
    let mut caps = vk::SurfaceCapabilitiesKHR::default().current_extent(size).max_image_extent(size).min_image_count(2);
    let info = vk::SwapchainCreateInfoKHR::default().image_extent(size).min_image_count(3);
    assert!(compatible(&caps, &info));
    caps.max_image_count = 2;
    assert!(!compatible(&caps, &info));
    caps.max_image_count = 3;
    caps.current_extent.width = 1280;
    assert!(!compatible(&caps, &info));
}
