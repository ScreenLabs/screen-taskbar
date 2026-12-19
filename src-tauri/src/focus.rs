use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM};
use windows::Win32::System::Threading::{OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW};
use windows::Win32::UI::Input::KeyboardAndMouse::{INPUT, INPUT_MOUSE, SendInput};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::{
    BringWindowToTop, EnumWindows, GetWindowTextLengthW, GetWindowThreadProcessId, IsIconic, IsWindowVisible, SW_RESTORE, SW_SHOWNORMAL,
    SetForegroundWindow, ShowWindow,
};
use windows::core::{BOOL, HSTRING, PCWSTR, PWSTR, w};

fn process_image(hwnd: HWND) -> Option<String> {
    let mut pid = 0u32;
    unsafe {
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
    }
    process_path(pid)
}

pub fn process_path(pid: u32) -> Option<String> {
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buffer = [0u16; 1024];
        let mut size = buffer.len() as u32;
        let result = QueryFullProcessImageNameW(handle, PROCESS_NAME_WIN32, PWSTR(buffer.as_mut_ptr()), &mut size);
        let _ = CloseHandle(handle);
        result.ok()?;
        Some(String::from_utf16_lossy(&buffer[..size as usize]))
    }
}

struct Search {
    matches: fn(&str) -> bool,
    found: HWND,
}

fn is_orca(exe: &str) -> bool {
    exe == "orca.exe"
}

fn is_obs(exe: &str) -> bool {
    matches!(exe, "obs64.exe" | "obs32.exe" | "obs.exe")
}

fn is_t3(exe: &str) -> bool {
    exe.starts_with("t3 code") && exe.ends_with(".exe")
}

unsafe extern "system" fn find_window(hwnd: HWND, lparam: LPARAM) -> BOOL {
    unsafe {
        if !IsWindowVisible(hwnd).as_bool() || GetWindowTextLengthW(hwnd) == 0 {
            return BOOL(1);
        }
        let search = &mut *(lparam.0 as *mut Search);
        let image = process_image(hwnd).unwrap_or_default().to_lowercase();
        if (search.matches)(image.rsplit('\\').next().unwrap_or_default()) {
            search.found = hwnd;
            return BOOL(0);
        }
        BOOL(1)
    }
}

fn force_foreground(hwnd: HWND) -> bool {
    unsafe {
        if IsIconic(hwnd).as_bool() {
            let _ = ShowWindow(hwnd, SW_RESTORE);
        }
        // O Windows só deixa vir pra frente quem mandou o último input. Não use um ALT falso aqui: ele fecha o
        // menu de contexto e congela o WebView2 por segundos.
        SendInput(&[INPUT { r#type: INPUT_MOUSE, ..Default::default() }], std::mem::size_of::<INPUT>() as i32);
        let ok = SetForegroundWindow(hwnd).as_bool();
        let _ = BringWindowToTop(hwnd);
        ok
    }
}

pub fn focus_window(raw: isize) -> bool {
    force_foreground(HWND(raw as *mut std::ffi::c_void))
}

fn bring_to_front(matches: fn(&str) -> bool) -> bool {
    let mut search = Search { matches, found: HWND::default() };
    unsafe {
        let _ = EnumWindows(Some(find_window), LPARAM(&mut search as *mut Search as isize));
    }
    !search.found.is_invalid() && force_foreground(search.found)
}

pub fn bring_orca_to_front() -> bool {
    bring_to_front(is_orca)
}

pub fn bring_t3_to_front() -> bool {
    bring_to_front(is_t3)
}

pub fn bring_obs_to_front() -> bool {
    bring_to_front(is_obs)
}

pub fn open_link(link: &str) {
    unsafe {
        ShellExecuteW(None, w!("open"), &HSTRING::from(link), PCWSTR::null(), PCWSTR::null(), SW_SHOWNORMAL);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognises_t3_channels() {
        assert!(is_t3("t3 code.exe"));
        assert!(is_t3("t3 code (beta).exe"));
        assert!(!is_t3("orca.exe"));
        assert!(is_orca("orca.exe"));
        assert!(is_obs("obs64.exe"));
        assert!(!is_obs("obs-browser-page.exe"));
    }
}
