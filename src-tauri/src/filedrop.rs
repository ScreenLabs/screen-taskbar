use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use windows::Win32::Foundation::{HWND, LPARAM, POINTL};
use windows::Win32::System::Com::{DVASPECT_CONTENT, FORMATETC, IDataObject, TYMED_HGLOBAL};
use windows::Win32::System::Ole::{CF_HDROP, DROPEFFECT, DROPEFFECT_COPY, DROPEFFECT_NONE, IDropTarget, IDropTarget_Impl, RegisterDragDrop, ReleaseStgMedium};
use windows::Win32::System::SystemServices::MODIFIERKEYS_FLAGS;
use windows::Win32::UI::Shell::{DragQueryFileW, HDROP};
use windows::Win32::UI::WindowsAndMessaging::{EnumChildWindows, GetPropW};
use windows::core::{BOOL, Ref, implement, w};

pub type Hover = Arc<dyn Fn(bool) + Send + Sync>;
pub type Dropped = Arc<dyn Fn(Vec<String>) + Send + Sync>;

pub fn uncovered(children: &[(isize, bool)]) -> Vec<isize> {
    children.iter().filter(|(_, covered)| !covered).map(|(hwnd, _)| *hwnd).collect()
}

fn file_paths(data: Ref<'_, IDataObject>) -> Vec<String> {
    let Some(data) = data.as_ref() else {
        return Vec::new();
    };
    let format = FORMATETC { cfFormat: CF_HDROP.0, ptd: std::ptr::null_mut(), dwAspect: DVASPECT_CONTENT.0, lindex: -1, tymed: TYMED_HGLOBAL.0 as u32 };
    unsafe {
        let Ok(mut medium) = data.GetData(&format) else {
            return Vec::new();
        };
        let hdrop = HDROP(medium.u.hGlobal.0 as _);
        let count = DragQueryFileW(hdrop, u32::MAX, None);
        let mut paths = Vec::with_capacity(count as usize);
        for index in 0..count {
            let length = DragQueryFileW(hdrop, index, None) as usize;
            let mut buffer = vec![0u16; length + 1];
            DragQueryFileW(hdrop, index, Some(&mut buffer));
            paths.push(String::from_utf16_lossy(&buffer[..length]));
        }
        ReleaseStgMedium(&mut medium);
        paths
    }
}

#[implement(IDropTarget)]
struct BarDrop {
    hover: Hover,
    dropped: Dropped,
    accepted: AtomicBool,
}

impl BarDrop {
    fn effect(&self, out: *mut DROPEFFECT) {
        if !out.is_null() {
            unsafe { *out = if self.accepted.load(Ordering::SeqCst) { DROPEFFECT_COPY } else { DROPEFFECT_NONE } };
        }
    }
}

impl IDropTarget_Impl for BarDrop_Impl {
    fn DragEnter(&self, data: Ref<'_, IDataObject>, _keys: MODIFIERKEYS_FLAGS, _point: &POINTL, effect: *mut DROPEFFECT) -> windows::core::Result<()> {
        self.accepted.store(!file_paths(data).is_empty(), Ordering::SeqCst);
        if self.accepted.load(Ordering::SeqCst) {
            (self.hover)(true);
        }
        self.effect(effect);
        Ok(())
    }

    fn DragOver(&self, _keys: MODIFIERKEYS_FLAGS, _point: &POINTL, effect: *mut DROPEFFECT) -> windows::core::Result<()> {
        self.effect(effect);
        Ok(())
    }

    fn DragLeave(&self) -> windows::core::Result<()> {
        if self.accepted.swap(false, Ordering::SeqCst) {
            (self.hover)(false);
        }
        Ok(())
    }

    fn Drop(&self, data: Ref<'_, IDataObject>, _keys: MODIFIERKEYS_FLAGS, _point: &POINTL, effect: *mut DROPEFFECT) -> windows::core::Result<()> {
        let paths = file_paths(data);
        self.accepted.store(!paths.is_empty(), Ordering::SeqCst);
        self.effect(effect);
        (self.hover)(false);
        if !paths.is_empty() {
            (self.dropped)(paths);
        }
        self.accepted.store(false, Ordering::SeqCst);
        Ok(())
    }
}

fn children(top: HWND) -> Vec<(isize, bool)> {
    let mut found: Vec<(isize, bool)> = Vec::new();
    unsafe extern "system" fn collect(hwnd: HWND, lparam: LPARAM) -> BOOL {
        unsafe {
            let found = &mut *(lparam.0 as *mut Vec<(isize, bool)>);
            let covered = !GetPropW(hwnd, w!("OleDropTargetInterface")).is_invalid();
            found.push((hwnd.0 as isize, covered));
        }
        true.into()
    }
    unsafe {
        let _ = EnumChildWindows(Some(top), Some(collect), LPARAM(&mut found as *mut _ as isize));
    }
    found
}

pub fn cover(top: isize, hover: Hover, dropped: Dropped) {
    let missing = uncovered(&children(HWND(top as _)));
    if missing.is_empty() {
        return;
    }
    let target: IDropTarget = BarDrop { hover, dropped, accepted: AtomicBool::new(false) }.into();
    for hwnd in missing {
        unsafe {
            let _ = RegisterDragDrop(HWND(hwnd as _), &target);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picks_windows_without_a_drop_target() {
        assert_eq!(uncovered(&[(1, true), (2, false), (3, false), (4, true)]), vec![2, 3]);
        assert!(uncovered(&[(1, true)]).is_empty());
    }
}
