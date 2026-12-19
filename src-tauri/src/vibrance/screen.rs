use windows::Win32::Foundation::{FARPROC, HMODULE, HWND};
use windows::Win32::Graphics::Gdi::{
    CreateDCW, DISPLAY_DEVICEW, DeleteDC, EnumDisplayDevicesW, GetMonitorInfoW, HDC, MONITOR_DEFAULTTONEAREST, MONITORINFOEXW, MonitorFromWindow,
};
use windows::Win32::System::LibraryLoader::{GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW};
use windows::Win32::UI::ColorSystem::{GetDeviceGammaRamp, SetDeviceGammaRamp};
use windows::core::{HSTRING, PCSTR, PCWSTR, w};

use super::amd::Amd;
use super::nvidia::Nvidia;
use super::painter::{RAMP_SIZE, Ramp, Screen};

const MAX_ADAPTERS: u32 = 16;

pub struct Library(HMODULE);

impl Library {
    pub fn function(&self, name: PCSTR) -> FARPROC {
        unsafe { GetProcAddress(self.0, name) }
    }
}

pub fn library(name: PCWSTR) -> Option<Library> {
    unsafe { LoadLibraryExW(name, None, LOAD_LIBRARY_SEARCH_SYSTEM32) }.ok().map(Library)
}

pub fn text(bytes: &[u8]) -> String {
    let length = bytes.iter().position(|byte| *byte == 0).unwrap_or(bytes.len());
    String::from_utf8_lossy(&bytes[..length]).into_owned()
}

fn wide_text(units: &[u16]) -> String {
    let length = units.iter().position(|unit| *unit == 0).unwrap_or(units.len());
    String::from_utf16_lossy(&units[..length])
}

pub fn monitor_of(window: isize) -> Option<String> {
    let mut info = MONITORINFOEXW::default();
    info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
    unsafe {
        let monitor = MonitorFromWindow(HWND(window as *mut _), MONITOR_DEFAULTTONEAREST);
        GetMonitorInfoW(monitor, (&raw mut info).cast()).as_bool().then(|| wide_text(&info.szDevice))
    }
}

fn short_gpu(name: &str) -> String {
    let name = name.replace("(TM)", "").replace("(R)", "");
    let mut short = name.trim();
    for maker in ["NVIDIA ", "GeForce ", "AMD ", "Radeon "] {
        short = short.strip_prefix(maker).unwrap_or(short).trim();
    }
    short.to_string()
}

pub fn gpu_name() -> String {
    let mut names = Vec::new();
    for index in 0..MAX_ADAPTERS {
        let mut device = DISPLAY_DEVICEW { cb: size_of::<DISPLAY_DEVICEW>() as u32, ..Default::default() };
        if !unsafe { EnumDisplayDevicesW(None, index, &mut device, 0) }.as_bool() {
            break;
        }
        names.push(wide_text(&device.DeviceString));
    }
    let dedicated = names.iter().find(|name| ["NVIDIA", "AMD", "Radeon"].iter().any(|maker| name.contains(maker)));
    dedicated.or(names.first()).map(|name| short_gpu(name)).unwrap_or_default()
}

fn with_monitor<T>(monitor: &str, work: impl FnOnce(HDC) -> T) -> Option<T> {
    unsafe {
        let dc = CreateDCW(w!("DISPLAY"), &HSTRING::from(monitor), None, None);
        if dc.is_invalid() {
            return None;
        }
        let result = work(dc);
        let _ = DeleteDC(dc);
        Some(result)
    }
}

struct Drivers {
    nvidia: Option<Nvidia>,
    amd: Option<Amd>,
}

#[derive(Default)]
pub struct Displays {
    drivers: Option<Drivers>,
}

impl Displays {
    fn drivers(&mut self) -> &mut Drivers {
        self.drivers.get_or_insert_with(|| Drivers { nvidia: Nvidia::load(), amd: Amd::load() })
    }
}

impl Screen for Displays {
    fn level(&mut self, monitor: &str) -> Option<i32> {
        let Drivers { nvidia, amd } = self.drivers();
        if let Some(nvidia) = nvidia {
            nvidia.refresh();
            if let Some(level) = nvidia.level(monitor) {
                return Some(level);
            }
        }
        let amd = amd.as_mut()?;
        amd.refresh();
        amd.level(monitor)
    }

    fn set_level(&mut self, monitor: &str, level: i32) -> bool {
        let Drivers { nvidia, amd } = self.drivers();
        nvidia.as_ref().is_some_and(|nvidia| nvidia.set_level(monitor, level)) || amd.as_ref().is_some_and(|amd| amd.set_level(monitor, level))
    }

    fn ramp(&mut self, monitor: &str) -> Option<Ramp> {
        let mut ramp = [0u16; RAMP_SIZE];
        with_monitor(monitor, |dc| unsafe { GetDeviceGammaRamp(dc, ramp.as_mut_ptr().cast()) }.as_bool()).filter(|read| *read).map(|_| ramp)
    }

    fn set_ramp(&mut self, monitor: &str, ramp: &Ramp) -> bool {
        with_monitor(monitor, |dc| unsafe { SetDeviceGammaRamp(dc, ramp.as_ptr().cast()) }.as_bool()).unwrap_or(false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gpu_names_lose_the_maker() {
        assert_eq!(short_gpu("NVIDIA GeForce RTX 4060"), "RTX 4060");
        assert_eq!(short_gpu("AMD Radeon(TM) RX 7600"), "RX 7600");
        assert_eq!(short_gpu("Intel(R) UHD Graphics 770"), "Intel UHD Graphics 770");
    }

    #[test]
    #[ignore]
    fn live_writes_back_what_it_read() {
        let monitor = monitor_of(0).unwrap();
        let mut displays = Displays::default();
        let started = std::time::Instant::now();
        let (level, ramp) = (displays.level(&monitor), displays.ramp(&monitor));
        println!("{} {monitor} level={level:?} middle={:?} read in {:?}", gpu_name(), ramp.map(|ramp| ramp[128]), started.elapsed());
        let started = std::time::Instant::now();
        assert!(displays.level(&monitor).is_some() && displays.ramp(&monitor).is_some());
        println!("read again in {:?}", started.elapsed());
        let (level, ramp) = (level.unwrap(), ramp.unwrap());
        assert!(displays.set_level(&monitor, level + 1));
        let moved = displays.level(&monitor);
        assert!(displays.set_level(&monitor, level));
        assert_eq!((moved, displays.level(&monitor)), (Some(level + 1), Some(level)));
        assert!(displays.set_ramp(&monitor, &ramp));
        assert_eq!(displays.ramp(&monitor), Some(ramp));
    }
}
