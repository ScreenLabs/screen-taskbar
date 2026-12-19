use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM};
use windows::Win32::System::Threading::{OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW};
use windows::Win32::UI::Input::KeyboardAndMouse::{INPUT, INPUT_MOUSE, SendInput};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::{
    BringWindowToTop, EnumWindows, GW_OWNER, GetWindow, GetWindowTextLengthW, GetWindowTextW, GetWindowThreadProcessId, IsIconic, IsWindowVisible, SW_RESTORE,
    SW_SHOW, SW_SHOWNORMAL, SetForegroundWindow, ShowWindow,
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

fn is_obs_main(title: &str) -> bool {
    title.starts_with("OBS ")
}

pub fn pick_obs(windows: &[(String, bool)]) -> Option<usize> {
    let main = |visible: bool| windows.iter().position(|(title, shown)| *shown == visible && is_obs_main(title));
    main(true).or_else(|| main(false)).or_else(|| windows.iter().position(|(_, shown)| *shown))
}

unsafe extern "system" fn collect_obs(hwnd: HWND, lparam: LPARAM) -> BOOL {
    unsafe {
        let length = GetWindowTextLengthW(hwnd);
        if length == 0 || GetWindow(hwnd, GW_OWNER).is_ok_and(|owner| !owner.is_invalid()) {
            return BOOL(1);
        }
        let image = process_image(hwnd).unwrap_or_default().to_lowercase();
        if !is_obs(image.rsplit('\\').next().unwrap_or_default()) {
            return BOOL(1);
        }
        let mut buffer = vec![0u16; length as usize + 1];
        let copied = GetWindowTextW(hwnd, &mut buffer);
        let title = String::from_utf16_lossy(&buffer[..copied.max(0) as usize]);
        let found = &mut *(lparam.0 as *mut Vec<(HWND, String, bool)>);
        found.push((hwnd, title, IsWindowVisible(hwnd).as_bool()));
        BOOL(1)
    }
}

fn obs_windows() -> Vec<(HWND, String, bool)> {
    let mut found: Vec<(HWND, String, bool)> = Vec::new();
    unsafe {
        let _ = EnumWindows(Some(collect_obs), LPARAM(&mut found as *mut Vec<(HWND, String, bool)> as isize));
    }
    found
}

pub fn bring_obs_to_front() -> bool {
    let found = obs_windows();
    let candidates: Vec<(String, bool)> = found.iter().map(|(_, title, visible)| (title.clone(), *visible)).collect();
    let Some(index) = pick_obs(&candidates) else {
        return false;
    };
    let (hwnd, _, visible) = &found[index];
    if !visible {
        unsafe {
            let _ = ShowWindow(*hwnd, SW_SHOW);
        }
    }
    force_foreground(*hwnd)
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
    }

    #[test]
    fn picks_obs_main_window() {
        let windows = [("Projetor em tela cheia (Cena)", true), ("OBS 31.0.2 - Perfil: Live - Cenas: Main", false), ("Mixer", true)];
        assert_eq!(pick_obs(&windows.map(|(title, visible)| (title.to_string(), visible))), Some(1));
        let visible_main = [("OBS 31.0.2 - Perfil: Live", true), ("OBS 31.0.2 - Perfil: Live", false)];
        assert_eq!(pick_obs(&visible_main.map(|(title, visible)| (title.to_string(), visible))), Some(0));
        let only_dock = [("Mixer", true)];
        assert_eq!(pick_obs(&only_dock.map(|(title, visible)| (title.to_string(), visible))), Some(0));
        assert_eq!(pick_obs(&[]), None);
        assert!(!is_obs("obs-browser-page.exe"));
    }

    #[test]
    #[ignore]
    fn live_obs_windows() {
        let found = obs_windows();
        let candidates: Vec<(String, bool)> = found.iter().map(|(_, title, visible)| (title.clone(), *visible)).collect();
        println!("{candidates:?} -> {:?}", pick_obs(&candidates));
        assert!(pick_obs(&candidates).is_some_and(|index| is_obs_main(&candidates[index].0)));
    }
}
