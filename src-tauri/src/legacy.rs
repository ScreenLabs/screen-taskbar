use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RegDeleteKeyValueW};
use windows::core::w;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

fn old_install_dir() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA").map(|base| PathBuf::from(base).join("Screen Taskbar"))
}

pub fn should_remove(old_dir: &Path, current_exe: &Path) -> bool {
    old_dir.join("uninstall.exe").is_file() && !current_exe.starts_with(old_dir)
}

pub fn remove_old_install() {
    unsafe {
        let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run"), w!("Screen Taskbar"));
    }
    let (Some(old_dir), Ok(current)) = (old_install_dir(), std::env::current_exe()) else {
        return;
    };
    if should_remove(&old_dir, &current) {
        let _ = std::process::Command::new(old_dir.join("uninstall.exe")).arg("/S").creation_flags(CREATE_NO_WINDOW).spawn();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn removes_old_install_when_running_from_elsewhere() {
        let root = tempfile::tempdir().unwrap();
        let old = root.path().join("Screen Taskbar");
        fs::create_dir_all(&old).unwrap();
        fs::write(old.join("uninstall.exe"), b"").unwrap();
        let current = root.path().join("Taskbar").join("taskbar.exe");
        assert!(should_remove(&old, &current));
    }

    #[test]
    fn keeps_install_we_run_from() {
        let root = tempfile::tempdir().unwrap();
        let old = root.path().join("Screen Taskbar");
        fs::create_dir_all(&old).unwrap();
        fs::write(old.join("uninstall.exe"), b"").unwrap();
        assert!(!should_remove(&old, &old.join("screen-taskbar.exe")));
    }

    #[test]
    fn nothing_to_remove_without_uninstaller() {
        let root = tempfile::tempdir().unwrap();
        assert!(!should_remove(&root.path().join("Screen Taskbar"), &root.path().join("taskbar.exe")));
    }
}
