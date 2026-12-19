use std::ffi::c_void;
use std::mem::transmute;
use std::ptr::null_mut;

use windows::Win32::System::Com::{CoTaskMemAlloc, CoTaskMemFree};
use windows::core::{s, w};

use super::screen::{library, text};

const SATURATION: i32 = 1 << 2;
const MAX_ADAPTERS: i32 = 64;
const MAX_OUTPUTS: i32 = 32;

#[repr(C)]
struct Adapter {
    size: i32,
    index: i32,
    udid: [u8; 256],
    bus: i32,
    device: i32,
    function: i32,
    vendor: i32,
    adapter_name: [u8; 256],
    display_name: [u8; 256],
    present: i32,
    exist: i32,
    driver_path: [u8; 256],
    driver_path_ext: [u8; 256],
    pnp: [u8; 256],
    os_display_index: i32,
}

#[repr(C)]
struct Output {
    logical: i32,
    physical: i32,
    logical_adapter: i32,
    physical_adapter: i32,
    controller: i32,
    name: [u8; 256],
    manufacturer: [u8; 256],
    display_type: i32,
    output_type: i32,
    connector: i32,
    mask: i32,
    value: i32,
}

type Found = unsafe extern "system" fn() -> isize;
type Alloc = unsafe extern "C" fn(i32) -> *mut c_void;
type CreateFn = unsafe extern "C" fn(Alloc, i32) -> i32;
type CountFn = unsafe extern "C" fn(*mut i32) -> i32;
type AdaptersFn = unsafe extern "C" fn(*mut Adapter, i32) -> i32;
type OutputsFn = unsafe extern "C" fn(i32, *mut i32, *mut *mut Output, i32) -> i32;
type GetFn = unsafe extern "C" fn(i32, i32, i32, *mut i32, *mut i32, *mut i32, *mut i32, *mut i32) -> i32;
type SetFn = unsafe extern "C" fn(i32, i32, i32, i32) -> i32;

unsafe extern "C" fn alloc(size: i32) -> *mut c_void {
    let size = size.max(0) as usize;
    unsafe {
        let memory = CoTaskMemAlloc(size);
        if !memory.is_null() {
            memory.cast::<u8>().write_bytes(0, size);
        }
        memory
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct Range {
    current: i32,
    default: i32,
    min: i32,
    max: i32,
}

impl Range {
    fn usable(&self) -> bool {
        self.max > self.min && (self.min..=self.max).contains(&self.default)
    }

    fn value_of(&self, percent: i32) -> i32 {
        let percent = percent.clamp(0, 100);
        if percent <= 50 { self.min + (self.default - self.min) * percent / 50 } else { self.default + (self.max - self.default) * (percent - 50) / 50 }
    }

    fn percent(&self) -> i32 {
        if self.current <= self.default {
            ((self.current - self.min) * 50 / (self.default - self.min).max(1)).clamp(0, 50)
        } else {
            (50 + (self.current - self.default) * 50 / (self.max - self.default).max(1)).clamp(50, 100)
        }
    }
}

struct Target {
    monitor: String,
    adapter: i32,
    output: i32,
}

pub struct Amd {
    count: CountFn,
    adapters: AdaptersFn,
    outputs: OutputsFn,
    get: GetFn,
    set: SetFn,
    targets: Vec<Target>,
}

impl Amd {
    pub fn load() -> Option<Self> {
        let module = library(w!("atiadlxx.dll"))?;
        unsafe {
            let create: CreateFn = transmute(module.function(s!("ADL_Main_Control_Create"))?);
            let mut amd = Self {
                count: transmute::<Found, CountFn>(module.function(s!("ADL_Adapter_NumberOfAdapters_Get"))?),
                adapters: transmute::<Found, AdaptersFn>(module.function(s!("ADL_Adapter_AdapterInfo_Get"))?),
                outputs: transmute::<Found, OutputsFn>(module.function(s!("ADL_Display_DisplayInfo_Get"))?),
                get: transmute::<Found, GetFn>(module.function(s!("ADL_Display_Color_Get"))?),
                set: transmute::<Found, SetFn>(module.function(s!("ADL_Display_Color_Set"))?),
                targets: Vec::new(),
            };
            if create(alloc, 1) != 0 {
                return None;
            }
            amd.refresh();
            Some(amd)
        }
    }

    pub fn refresh(&mut self) {
        self.targets.clear();
        let mut count = 0;
        if unsafe { (self.count)(&mut count) } != 0 || count <= 0 {
            return;
        }
        let mut adapters: Vec<Adapter> = (0..count.min(MAX_ADAPTERS)).map(|_| unsafe { std::mem::zeroed() }).collect();
        for adapter in &mut adapters {
            adapter.size = size_of::<Adapter>() as i32;
        }
        if unsafe { (self.adapters)(adapters.as_mut_ptr(), size_of_val(adapters.as_slice()) as i32) } != 0 {
            return;
        }
        for adapter in &adapters {
            let monitor = text(&adapter.display_name);
            if monitor.is_empty() || self.targets.iter().any(|target| target.monitor.eq_ignore_ascii_case(&monitor)) {
                continue;
            }
            for output in self.outputs_of(adapter.index) {
                if self.range(adapter.index, output).is_some() {
                    self.targets.push(Target { monitor: monitor.clone(), adapter: adapter.index, output });
                }
            }
        }
    }

    fn outputs_of(&self, adapter: i32) -> Vec<i32> {
        let (mut count, mut list) = (0, null_mut::<Output>());
        if unsafe { (self.outputs)(adapter, &mut count, &mut list, 1) } != 0 || list.is_null() {
            return Vec::new();
        }
        let outputs = unsafe { std::slice::from_raw_parts(list, count.clamp(0, MAX_OUTPUTS) as usize) };
        let found = outputs.iter().filter(|output| output.logical_adapter == adapter).map(|output| output.logical).collect();
        unsafe { CoTaskMemFree(Some(list.cast())) };
        found
    }

    fn range(&self, adapter: i32, output: i32) -> Option<Range> {
        let (mut range, mut step) = (Range::default(), 0);
        let status = unsafe { (self.get)(adapter, output, SATURATION, &mut range.current, &mut range.default, &mut range.min, &mut range.max, &mut step) };
        (status == 0 && range.usable()).then_some(range)
    }

    fn targets_of(&self, monitor: &str) -> impl Iterator<Item = &Target> {
        self.targets.iter().filter(move |target| target.monitor.eq_ignore_ascii_case(monitor))
    }

    pub fn level(&self, monitor: &str) -> Option<i32> {
        self.targets_of(monitor).find_map(|target| self.range(target.adapter, target.output)).map(|range| range.percent())
    }

    pub fn set_level(&self, monitor: &str, percent: i32) -> bool {
        let mut done = false;
        for target in self.targets_of(monitor) {
            if let Some(range) = self.range(target.adapter, target.output) {
                done |= unsafe { (self.set)(target.adapter, target.output, SATURATION, range.value_of(percent)) } == 0;
            }
        }
        done
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percent_goes_to_the_driver_range_and_back() {
        let range = Range { current: 0, default: 100, min: 0, max: 200 };
        assert_eq!([0, 25, 50, 75, 100].map(|percent| range.value_of(percent)), [0, 50, 100, 150, 200]);
        for percent in 0..=100 {
            assert_eq!(Range { current: range.value_of(percent), ..range }.percent(), percent);
        }
        let uneven = Range { current: 0, default: 20, min: -100, max: 100 };
        assert_eq!([0, 50, 100].map(|percent| uneven.value_of(percent)), [-100, 20, 100]);
    }

    #[test]
    fn a_range_that_makes_no_sense_is_not_used() {
        assert!(!Range::default().usable());
        assert!(!Range { current: 0, default: 300, min: 0, max: 200 }.usable());
    }
}
