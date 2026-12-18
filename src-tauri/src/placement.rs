use std::ffi::c_void;
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx};
use std::cell::RefCell;
use windows::Win32::UI::Accessibility::{CUIAutomation, IUIAutomation, IUIAutomationElement, TreeScope_Descendants};
use windows::Win32::UI::Shell::{
    ABM_GETSTATE, ABM_GETTASKBARPOS, ABS_AUTOHIDE, APPBARDATA, QUNS_BUSY, QUNS_PRESENTATION_MODE, QUNS_RUNNING_D3D_FULL_SCREEN, SHAppBarMessage,
    SHQueryUserNotificationState,
};
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowW, GWL_EXSTYLE, GWLP_HWNDPARENT, GetWindowLongPtrW, HWND_TOPMOST, SW_HIDE, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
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

pub fn widget_rect(taskbar: Rect, start_left: Option<i32>, margin: i32) -> Option<Rect> {
    let width = taskbar.right - taskbar.left;
    let height = taskbar.bottom - taskbar.top;
    if taskbar.top <= 0 || width < height {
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

pub fn taskbar_rect() -> Option<Rect> {
    let mut data = APPBARDATA { cbSize: std::mem::size_of::<APPBARDATA>() as u32, ..Default::default() };
    let ok = unsafe { SHAppBarMessage(ABM_GETTASKBARPOS, &mut data) } != 0;
    let rc = data.rc;
    ok.then_some(Rect { left: rc.left, top: rc.top, right: rc.right, bottom: rc.bottom })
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
    element: RefCell<Option<IUIAutomationElement>>,
}

impl StartButton {
    pub fn new() -> Option<Self> {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let automation: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).ok()?;
            Some(Self { automation, element: RefCell::new(None) })
        }
    }

    fn find(&self) -> Option<IUIAutomationElement> {
        unsafe {
            let root = self.automation.ElementFromHandle(tray()?).ok()?;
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

    pub fn left(&self) -> Option<i32> {
        if let Some(left) = self.element.borrow().as_ref().and_then(Self::read) {
            return Some(left);
        }
        let element = self.find()?;
        let left = Self::read(&element);
        *self.element.borrow_mut() = Some(element);
        left
    }
}

pub fn own_by_taskbar(raw: isize) {
    if let Some(tray) = tray() {
        unsafe {
            SetWindowLongPtrW(hwnd(raw), GWLP_HWNDPARENT, tray.0 as isize);
        }
    }
}

pub fn fullscreen_busy() -> bool {
    matches!(
        unsafe { SHQueryUserNotificationState() },
        Ok(state) if state == QUNS_BUSY || state == QUNS_RUNNING_D3D_FULL_SCREEN || state == QUNS_PRESENTATION_MODE
    )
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

    #[test]
    fn height_scales_with_dpi() {
        assert_eq!(scaled_height(28, 1.0), 28);
        assert_eq!(scaled_height(28, 1.25), 35);
        assert_eq!(scaled_height(28, 1.5), 42);
    }

    #[test]
    fn fills_space_up_to_start_button() {
        assert_eq!(widget_rect(BOTTOM, Some(800), 12), Some(Rect { left: 12, top: 1032, right: 788, bottom: 1080 }));
    }

    #[test]
    fn unknown_start_uses_a_third() {
        assert_eq!(widget_rect(BOTTOM, None, 12).unwrap().right, 640);
    }

    #[test]
    fn taskbar_on_top_gives_none() {
        assert_eq!(widget_rect(Rect { left: 0, top: 0, right: 1920, bottom: 48 }, Some(800), 12), None);
    }

    #[test]
    fn vertical_taskbar_gives_none() {
        assert_eq!(widget_rect(Rect { left: 1872, top: 0, right: 1920, bottom: 1080 }, Some(800), 12), None);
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
        assert_eq!(widget_rect(BOTTOM, Some(40), 12), None);
    }
}
