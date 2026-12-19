use std::ffi::c_void;
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx};
use crate::config::Monitors;
use std::cell::RefCell;
use std::collections::HashMap;
use windows::Win32::UI::Accessibility::{CUIAutomation, IUIAutomation, IUIAutomationElement, TreeScope_Descendants};
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow};
use windows::Win32::UI::Shell::{ABM_GETSTATE, ABS_AUTOHIDE, APPBARDATA, SHAppBarMessage};
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowExW, FindWindowW, GWL_EXSTYLE, GetClassNameW, GetForegroundWindow, GetWindowRect, IsWindowVisible, GWLP_HWNDPARENT, GetWindowLongPtrW, HWND_TOPMOST, SW_HIDE, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
    SWP_SHOWWINDOW, SetWindowLongPtrW, SetWindowPos, ShowWindow, WS_EX_APPWINDOW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
};
use windows::core::w;

const MIN_WIDTH: i32 = 40;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

pub fn scaled_height(logical: u32, scale: f64) -> i32 {
    (logical as f64 * scale).round() as i32
}

pub fn widget_rect(taskbar: Rect, monitor: Rect, start_left: Option<i32>, margin: i32) -> Option<Rect> {
    let width = taskbar.right - taskbar.left;
    let height = taskbar.bottom - taskbar.top;
    if taskbar.top <= monitor.top || width < height {
        return None;
    }
    let left = taskbar.left + margin;
    let right = start_left.map(|start| start - margin).unwrap_or(taskbar.left + width / 3);
    (right - left >= MIN_WIDTH).then_some(Rect { left, top: taskbar.top, right, bottom: taskbar.bottom })
}

pub fn should_show(fullscreen: bool, autohide: bool) -> bool {
    !fullscreen && !autohide
}

pub fn keep_last_good(previous: Option<i32>, read: Option<i32>) -> Option<i32> {
    read.or(previous)
}

fn hwnd(raw: isize) -> HWND {
    HWND(raw as *mut c_void)
}

pub fn covers(window: Rect, monitor: Rect) -> bool {
    window.left <= monitor.left && window.top <= monitor.top && window.right >= monitor.right && window.bottom >= monitor.bottom
}

pub fn bar_label(tray: isize) -> String {
    format!("bar-{tray}")
}

pub fn reconcile(existing: &[String], wanted: &[String]) -> (Vec<String>, Vec<String>) {
    let mut create: Vec<String> = wanted.iter().filter(|label| !existing.contains(label)).cloned().collect();
    let mut destroy: Vec<String> = existing.iter().filter(|label| !wanted.contains(label)).cloned().collect();
    create.sort();
    destroy.sort();
    (create, destroy)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Taskbar {
    pub hwnd: isize,
    pub rect: Rect,
    pub monitor: Rect,
}

fn to_rect(rc: RECT) -> Rect {
    Rect { left: rc.left, top: rc.top, right: rc.right, bottom: rc.bottom }
}

fn window_rect(window: HWND) -> Option<Rect> {
    let mut rc = RECT::default();
    unsafe { GetWindowRect(window, &mut rc).ok()? };
    Some(to_rect(rc))
}

fn monitor_rect(window: HWND) -> Option<Rect> {
    unsafe {
        let monitor = MonitorFromWindow(window, MONITOR_DEFAULTTONEAREST);
        let mut info = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        GetMonitorInfoW(monitor, &mut info).as_bool().then(|| to_rect(info.rcMonitor))
    }
}

fn describe(window: HWND) -> Option<Taskbar> {
    if !unsafe { IsWindowVisible(window) }.as_bool() {
        return None;
    }
    Some(Taskbar { hwnd: window.0 as isize, rect: window_rect(window)?, monitor: monitor_rect(window)? })
}

pub fn taskbars(monitors: Monitors) -> Vec<Taskbar> {
    let mut found: Vec<Taskbar> = tray().and_then(describe).into_iter().collect();
    if monitors == Monitors::All {
        let mut previous: Option<HWND> = None;
        while let Ok(next) = unsafe { FindWindowExW(None, previous, w!("Shell_SecondaryTrayWnd"), None) } {
            found.extend(describe(next));
            previous = Some(next);
        }
    }
    found
}

fn class_name(window: HWND) -> String {
    let mut buffer = [0u16; 64];
    let length = unsafe { GetClassNameW(window, &mut buffer) } as usize;
    String::from_utf16_lossy(&buffer[..length])
}

const SHELL_CLASSES: [&str; 4] = ["Progman", "WorkerW", "Shell_TrayWnd", "Shell_SecondaryTrayWnd"];

pub fn fullscreen_on(monitor: Rect) -> bool {
    let foreground = unsafe { GetForegroundWindow() };
    if foreground.is_invalid() || SHELL_CLASSES.contains(&class_name(foreground).as_str()) {
        return false;
    }
    window_rect(foreground).is_some_and(|rect| covers(rect, monitor))
}

pub fn taskbar_autohide() -> bool {
    let mut data = APPBARDATA { cbSize: std::mem::size_of::<APPBARDATA>() as u32, ..Default::default() };
    let state = unsafe { SHAppBarMessage(ABM_GETSTATE, &mut data) } as u32;
    state & ABS_AUTOHIDE != 0
}

fn tray() -> Option<HWND> {
    unsafe { FindWindowW(w!("Shell_TrayWnd"), None).ok() }
}

pub struct StartButton {
    automation: IUIAutomation,
    elements: RefCell<HashMap<isize, IUIAutomationElement>>,
}

impl StartButton {
    pub fn new() -> Option<Self> {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let automation: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).ok()?;
            Some(Self { automation, elements: RefCell::new(HashMap::new()) })
        }
    }

    fn find(&self, tray: isize) -> Option<IUIAutomationElement> {
        unsafe {
            let root = self.automation.ElementFromHandle(hwnd(tray)).ok()?;
            let condition = self.automation.CreateTrueCondition().ok()?;
            let all = root.FindAll(TreeScope_Descendants, &condition).ok()?;
            for index in 0..all.Length().ok()? {
                let element = all.GetElement(index).ok()?;
                if String::from_utf16_lossy(&element.CurrentAutomationId().ok()?) == "StartButton" {
                    return Some(element);
                }
            }
            None
        }
    }

    fn read(element: &IUIAutomationElement) -> Option<i32> {
        let rect: RECT = unsafe { element.CurrentBoundingRectangle().ok()? };
        (rect.right > rect.left).then_some(rect.left)
    }

    pub fn left(&self, tray: isize) -> Option<i32> {
        if let Some(left) = self.elements.borrow().get(&tray).and_then(Self::read) {
            return Some(left);
        }
        let element = self.find(tray)?;
        let left = Self::read(&element);
        self.elements.borrow_mut().insert(tray, element);
        left
    }

    pub fn forget(&self, keep: &[isize]) {
        self.elements.borrow_mut().retain(|tray, _| keep.contains(tray));
    }
}

pub fn own_by_taskbar(raw: isize, tray: isize) {
    unsafe {
        SetWindowLongPtrW(hwnd(raw), GWLP_HWNDPARENT, tray);
    }
}

pub fn place(raw: isize, rect: Rect) {
    unsafe {
        let _ = SetWindowPos(
            hwnd(raw),
            Some(HWND_TOPMOST),
            rect.left,
            rect.top,
            rect.right - rect.left,
            rect.bottom - rect.top,
            SWP_NOACTIVATE | SWP_SHOWWINDOW,
        );
    }
}

pub fn keep_on_top(raw: isize) {
    unsafe {
        let _ = SetWindowPos(hwnd(raw), Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
    }
}

pub fn hide(raw: isize) {
    unsafe {
        let _ = ShowWindow(hwnd(raw), SW_HIDE);
    }
}

pub fn prepare_window(raw: isize) {
    unsafe {
        let style = GetWindowLongPtrW(hwnd(raw), GWL_EXSTYLE);
        let style = (style | WS_EX_TOOLWINDOW.0 as isize | WS_EX_NOACTIVATE.0 as isize) & !(WS_EX_APPWINDOW.0 as isize);
        SetWindowLongPtrW(hwnd(raw), GWL_EXSTYLE, style);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BOTTOM: Rect = Rect { left: 0, top: 1032, right: 1920, bottom: 1080 };
    const PRIMARY: Rect = Rect { left: 0, top: 0, right: 1920, bottom: 1080 };
    const ABOVE: Rect = Rect { left: 0, top: -1080, right: 1920, bottom: 0 };

    #[test]
    fn monitor_above_primary_still_places() {
        let taskbar = Rect { left: 0, top: -48, right: 1920, bottom: 0 };
        assert_eq!(widget_rect(taskbar, ABOVE, Some(800), 12), Some(Rect { left: 12, top: -48, right: 788, bottom: 0 }));
    }

    #[test]
    fn secondary_left_monitor_places() {
        let monitor = Rect { left: -1920, top: 0, right: 0, bottom: 1080 };
        let taskbar = Rect { left: -1920, top: 1032, right: 0, bottom: 1080 };
        assert_eq!(widget_rect(taskbar, monitor, Some(-1312), 12), Some(Rect { left: -1908, top: 1032, right: -1324, bottom: 1080 }));
    }

    #[test]
    fn covers_needs_whole_monitor() {
        assert!(covers(PRIMARY, PRIMARY));
        assert!(covers(Rect { left: -8, top: -8, right: 1928, bottom: 1088 }, PRIMARY));
        assert!(!covers(Rect { left: 0, top: 0, right: 1920, bottom: 1032 }, PRIMARY));
    }

    #[test]
    fn reconcile_creates_and_destroys() {
        let existing = vec!["bar-1".to_string(), "bar-2".to_string()];
        let wanted = vec!["bar-2".to_string(), "bar-3".to_string()];
        assert_eq!(reconcile(&existing, &wanted), (vec!["bar-3".to_string()], vec!["bar-1".to_string()]));
    }

    #[test]
    fn height_scales_with_dpi() {
        assert_eq!(scaled_height(28, 1.0), 28);
        assert_eq!(scaled_height(28, 1.25), 35);
        assert_eq!(scaled_height(28, 1.5), 42);
    }

    #[test]
    fn fills_space_up_to_start_button() {
        assert_eq!(widget_rect(BOTTOM, PRIMARY, Some(800), 12), Some(Rect { left: 12, top: 1032, right: 788, bottom: 1080 }));
    }

    #[test]
    fn unknown_start_uses_a_third() {
        assert_eq!(widget_rect(BOTTOM, PRIMARY, None, 12).unwrap().right, 640);
    }

    #[test]
    fn taskbar_on_top_gives_none() {
        assert_eq!(widget_rect(Rect { left: 0, top: 0, right: 1920, bottom: 48 }, PRIMARY, Some(800), 12), None);
    }

    #[test]
    fn vertical_taskbar_gives_none() {
        assert_eq!(widget_rect(Rect { left: 1872, top: 0, right: 1920, bottom: 1080 }, PRIMARY, Some(800), 12), None);
    }

    #[test]
    fn hidden_on_fullscreen_or_autohide() {
        assert!(should_show(false, false));
        assert!(!should_show(true, false));
        assert!(!should_show(false, true));
    }

    #[test]
    fn failed_start_read_keeps_last_good() {
        assert_eq!(keep_last_good(Some(800), None), Some(800));
        assert_eq!(keep_last_good(Some(800), Some(760)), Some(760));
        assert_eq!(keep_last_good(None, None), None);
    }

    #[test]
    fn too_narrow_gives_none() {
        assert_eq!(widget_rect(BOTTOM, PRIMARY, Some(40), 12), None);
    }
}
