use std::collections::HashMap;

use windows::Win32::Foundation::{CloseHandle, GlobalFree, HANDLE, HGLOBAL, HWND, LPARAM};
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize};
use windows::Win32::System::DataExchange::{CloseClipboard, EmptyClipboard, GetClipboardData, OpenClipboard, SetClipboardData};
use windows::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock};
use windows::Win32::System::Ole::CF_UNICODETEXT;
use windows::Win32::System::Threading::{OpenMutexW, SYNCHRONIZATION_SYNCHRONIZE};
use windows::Win32::UI::Controls::Dialogs::{GetOpenFileNameW, OFN_FILEMUSTEXIST, OFN_HIDEREADONLY, OFN_NOCHANGEDIR, OFN_PATHMUSTEXIST, OPENFILENAMEW};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GW_OWNER, GWL_EXSTYLE, GetClassNameW, GetForegroundWindow, GetWindow, GetWindowLongPtrW, GetWindowTextW, GetWindowThreadProcessId, IsIconic, IsWindowVisible,
    WS_EX_TOOLWINDOW,
};
use windows::core::{BOOL, HSTRING, PCWSTR, PWSTR, w};

use crate::processes;

const VIBRANCE_APP: PCWSTR = w!("Local\\VibranceTrayAppSingleInstance");
const PASSING_CLASSES: [&str; 8] = [
    "Shell_TrayWnd",
    "Shell_SecondaryTrayWnd",
    "NotifyIconOverflowWindow",
    "TopLevelWindowForOverflowXamlIsland",
    "XamlExplorerHostIslandWindow",
    "MultitaskingViewFrame",
    "ForegroundStaging",
    "#32768",
];
const NOT_GAMES: [&str; 4] = ["explorer.exe", "applicationframehost.exe", "textinputhost.exe", "systemsettings.exe"];
const CLIPBOARD_LIMIT: usize = 4096;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Front {
    pub window: isize,
    pub own: bool,
    pub passing: bool,
    pub exe: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenWindow {
    pub window: isize,
    pub title: String,
    pub exe: String,
}

fn hwnd(window: isize) -> HWND {
    HWND(window as *mut _)
}

fn pid_of(window: HWND) -> u32 {
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(window, Some(&mut pid)) };
    pid
}

fn class_of(window: HWND) -> String {
    let mut buffer = [0u16; 64];
    let length = unsafe { GetClassNameW(window, &mut buffer) }.max(0) as usize;
    String::from_utf16_lossy(&buffer[..length])
}

fn title_of(window: HWND) -> String {
    let mut buffer = [0u16; 128];
    let length = unsafe { GetWindowTextW(window, &mut buffer) }.max(0) as usize;
    String::from_utf16_lossy(&buffer[..length]).trim().to_string()
}

pub fn foreground() -> isize {
    unsafe { GetForegroundWindow() }.0 as isize
}

pub fn describe(window: isize) -> Front {
    let pid = pid_of(hwnd(window));
    let own = pid == std::process::id();
    let passing = window == 0 || PASSING_CLASSES.contains(&class_of(hwnd(window)).as_str());
    let exe = if own || passing { String::new() } else { processes::names().remove(&pid).unwrap_or_default() };
    Front { window, own, passing, exe }
}

pub fn on_screen(window: isize) -> bool {
    unsafe { IsWindowVisible(hwnd(window)).as_bool() && !IsIconic(hwnd(window)).as_bool() }
}

pub fn app_open() -> bool {
    match unsafe { OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, false, VIBRANCE_APP) } {
        Ok(mutex) => {
            let _ = unsafe { CloseHandle(mutex) };
            true
        }
        Err(_) => false,
    }
}

struct Listing {
    names: HashMap<u32, String>,
    found: Vec<OpenWindow>,
}

unsafe extern "system" fn collect(window: HWND, data: LPARAM) -> BOOL {
    let listing = unsafe { &mut *(data.0 as *mut Listing) };
    let (main, pid) = unsafe {
        let owned = GetWindow(window, GW_OWNER).is_ok_and(|owner| !owner.is_invalid());
        let tool = GetWindowLongPtrW(window, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW.0 != 0;
        (IsWindowVisible(window).as_bool() && !owned && !tool, pid_of(window))
    };
    if !main || pid == std::process::id() {
        return BOOL(1);
    }
    let title = title_of(window);
    if let Some(exe) = listing.names.get(&pid).filter(|_| !title.is_empty()) {
        let lower = exe.to_lowercase();
        if lower.ends_with(".exe") && !NOT_GAMES.contains(&lower.as_str()) && !listing.found.iter().any(|other| other.exe == *exe) {
            listing.found.push(OpenWindow { window: window.0 as isize, title, exe: exe.clone() });
        }
    }
    BOOL(1)
}

pub fn open_windows() -> Vec<OpenWindow> {
    let names = processes::list().into_iter().map(|process| (process.pid, process.name)).collect();
    let mut listing = Listing { names, found: Vec::new() };
    let _ = unsafe { EnumWindows(Some(collect), LPARAM(&raw mut listing as isize)) };
    listing.found
}

pub fn pick_exe(owner: isize, title: &'static str) -> Option<std::path::PathBuf> {
    let dialog = move || {
        let mut file = [0u16; 1024];
        let filter: Vec<u16> = "*.exe\0*.exe\0\0".encode_utf16().collect();
        let title = HSTRING::from(title);
        let mut options = OPENFILENAMEW {
            lStructSize: size_of::<OPENFILENAMEW>() as u32,
            hwndOwner: hwnd(owner),
            lpstrFilter: PCWSTR(filter.as_ptr()),
            lpstrFile: PWSTR(file.as_mut_ptr()),
            nMaxFile: file.len() as u32,
            lpstrTitle: PCWSTR(title.as_ptr()),
            Flags: OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR | OFN_HIDEREADONLY,
            ..Default::default()
        };
        let picked = unsafe {
            let ready = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
            let picked = GetOpenFileNameW(&mut options).as_bool();
            if ready {
                CoUninitialize();
            }
            picked
        };
        let length = file.iter().position(|unit| *unit == 0).unwrap_or(file.len());
        picked.then(|| std::path::PathBuf::from(String::from_utf16_lossy(&file[..length])))
    };
    std::thread::spawn(dialog).join().ok().flatten()
}

fn with_clipboard<T>(owner: isize, work: impl FnOnce() -> Option<T>) -> Option<T> {
    unsafe { OpenClipboard(Some(hwnd(owner))) }.ok()?;
    let result = work();
    let _ = unsafe { CloseClipboard() };
    result
}

pub fn clipboard_text(owner: isize) -> Option<String> {
    with_clipboard(owner, || unsafe {
        let memory = HGLOBAL(GetClipboardData(CF_UNICODETEXT.0.into()).ok()?.0);
        let units = GlobalLock(memory).cast::<u16>();
        if units.is_null() {
            return None;
        }
        let units = std::slice::from_raw_parts(units, (GlobalSize(memory) / size_of::<u16>()).min(CLIPBOARD_LIMIT));
        let length = units.iter().position(|unit| *unit == 0).unwrap_or(units.len());
        let text = String::from_utf16_lossy(&units[..length]);
        let _ = GlobalUnlock(memory);
        Some(text)
    })
}

pub fn copy_text(owner: isize, text: &str) -> bool {
    let units: Vec<u16> = text.encode_utf16().chain([0]).collect();
    with_clipboard(owner, || unsafe {
        EmptyClipboard().ok()?;
        let memory = GlobalAlloc(GMEM_MOVEABLE, size_of_val(units.as_slice())).ok()?;
        let target = GlobalLock(memory).cast::<u16>();
        if !target.is_null() {
            target.copy_from_nonoverlapping(units.as_ptr(), units.len());
            let _ = GlobalUnlock(memory);
            if SetClipboardData(CF_UNICODETEXT.0.into(), Some(HANDLE(memory.0))).is_ok() {
                return Some(());
            }
        }
        let _ = GlobalFree(Some(memory));
        None
    })
    .is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_window_is_a_passing_moment() {
        assert_eq!(describe(0), Front { window: 0, own: false, passing: true, exe: String::new() });
        assert!(!on_screen(0));
    }

    #[test]
    #[ignore]
    fn live_desktop() {
        println!("vibrance app open: {}", app_open());
        println!("front: {:?}", describe(foreground()));
        for open in open_windows() {
            println!("{:?} icon={}", open, super::super::icon::of_window(open.window).map(|icon| icon.len()).unwrap_or_default());
        }
    }
}
