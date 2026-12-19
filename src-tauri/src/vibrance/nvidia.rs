use std::ffi::c_void;
use std::mem::transmute;
use std::ptr::null_mut;

use windows::core::{s, w};

use super::screen::{library, text};

type Handle = *mut c_void;

#[repr(C)]
#[derive(Default)]
struct Level {
    version: u32,
    current: i32,
    min: i32,
    max: i32,
    default: i32,
}

const LEVEL_VERSION: u32 = size_of::<Level>() as u32 | (1 << 16);
const MAX_DISPLAYS: u32 = 16;

const INITIALIZE: u32 = 0x0150E828;
const ENUM_DISPLAYS: u32 = 0x9ABDD40D;
const DISPLAY_NAME: u32 = 0x22A78B05;
const GET_LEVEL: u32 = 0x0E45002D;
const SET_LEVEL: u32 = 0x4A82C2B1;

type QueryFn = unsafe extern "C" fn(u32) -> *mut c_void;
type InitFn = unsafe extern "C" fn() -> i32;
type EnumFn = unsafe extern "C" fn(u32, *mut Handle) -> i32;
type NameFn = unsafe extern "C" fn(Handle, *mut u8) -> i32;
type LevelFn = unsafe extern "C" fn(Handle, u32, *mut Level) -> i32;

pub struct Nvidia {
    enum_displays: EnumFn,
    display_name: NameFn,
    get_level: LevelFn,
    set_level: LevelFn,
    displays: Vec<(String, Handle)>,
}

impl Nvidia {
    pub fn load() -> Option<Self> {
        let module = library(w!("nvapi64.dll"))?;
        unsafe {
            let query: QueryFn = transmute(module.function(s!("nvapi_QueryInterface"))?);
            let find = |id: u32| Some(query(id)).filter(|found| !found.is_null());
            let initialize: InitFn = transmute(find(INITIALIZE)?);
            if initialize() != 0 {
                return None;
            }
            let mut nvidia = Self {
                enum_displays: transmute::<Handle, EnumFn>(find(ENUM_DISPLAYS)?),
                display_name: transmute::<Handle, NameFn>(find(DISPLAY_NAME)?),
                get_level: transmute::<Handle, LevelFn>(find(GET_LEVEL)?),
                set_level: transmute::<Handle, LevelFn>(find(SET_LEVEL)?),
                displays: Vec::new(),
            };
            nvidia.refresh();
            Some(nvidia)
        }
    }

    pub fn refresh(&mut self) {
        self.displays.clear();
        for index in 0..MAX_DISPLAYS {
            let mut handle = null_mut();
            if unsafe { (self.enum_displays)(index, &mut handle) } != 0 {
                break;
            }
            let mut name = [0u8; 64];
            if unsafe { (self.display_name)(handle, name.as_mut_ptr()) } == 0 {
                self.displays.push((text(&name), handle));
            }
        }
    }

    fn handle(&self, monitor: &str) -> Option<Handle> {
        self.displays.iter().find(|(name, _)| name.eq_ignore_ascii_case(monitor)).map(|(_, handle)| *handle)
    }

    pub fn level(&self, monitor: &str) -> Option<i32> {
        let mut level = Level { version: LEVEL_VERSION, ..Default::default() };
        (unsafe { (self.get_level)(self.handle(monitor)?, 0, &mut level) } == 0).then_some(level.current)
    }

    pub fn set_level(&self, monitor: &str, percent: i32) -> bool {
        let mut level = Level { version: LEVEL_VERSION, current: percent, ..Default::default() };
        self.handle(monitor).is_some_and(|handle| unsafe { (self.set_level)(handle, 0, &mut level) } == 0)
    }
}
