use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use windows::Win32::Foundation::{CloseHandle, WAIT_OBJECT_0};
use windows::Win32::System::Threading::{GetExitCodeProcess, INFINITE, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE, WaitForSingleObject};

pub const MIN_LIFE: Duration = Duration::from_secs(20);
const LOG_LIMIT: u64 = 256 * 1024;
const REOPEN_DELAY: Duration = Duration::from_secs(3);
pub const GUARD_ARG: &str = "--guard";
const BREAKAWAY_FROM_JOB: u32 = 0x0100_0000;

pub fn should_reopen(lived: Duration, quit_asked: bool) -> bool {
    !quit_asked && lived >= MIN_LIFE
}

pub fn exit_text(code: u32) -> String {
    format!("0x{code:08X}")
}

pub fn ended_line(code: u32, lived: Duration, quit_asked: bool, reopen: bool) -> String {
    format!("app ended code={} after {}s quit={quit_asked} reopen={reopen}", exit_text(code), lived.as_secs())
}

pub fn append(path: &Path, line: &str, limit: u64) {
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let size = std::fs::metadata(path).map(|meta| meta.len()).unwrap_or(0);
    if size + line.len() as u64 + 1 > limit {
        let old = std::fs::read_to_string(path).unwrap_or_default();
        let keep = (limit / 2) as usize;
        let mut start = old.len().saturating_sub(keep);
        while !old.is_char_boundary(start) {
            start += 1;
        }
        let tail = old[start..].split_once('\n').map(|(_, rest)| rest).unwrap_or("");
        let _ = std::fs::write(path, format!("{tail}{line}\n"));
        return;
    }
    if let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(file, "{line}");
    }
}

pub fn mark(path: &Path) {
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let _ = std::fs::write(path, b"");
}

pub fn take(path: &Path) -> bool {
    std::fs::remove_file(path).is_ok()
}

fn dir() -> PathBuf {
    crate::config::app_data().join("taskbar")
}

fn quit_path() -> PathBuf {
    dir().join("quit")
}

pub fn record(text: &str) {
    let secs = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or_default();
    append(&dir().join("crash.log"), &format!("{secs} v{} {text}", env!("CARGO_PKG_VERSION")), LOG_LIMIT);
}

pub fn quitting() {
    mark(&quit_path());
}

pub fn not_quitting() {
    take(&quit_path());
}

pub fn watch_panics() {
    std::panic::set_hook(Box::new(|info| {
        let thread = std::thread::current().name().unwrap_or("?").to_string();
        let place = info.location().map(|l| format!("{}:{}", l.file(), l.line())).unwrap_or_default();
        let message = info
            .payload()
            .downcast_ref::<&str>()
            .map(|s| s.to_string())
            .or_else(|| info.payload().downcast_ref::<String>().cloned())
            .unwrap_or_default();
        record(&format!("panic thread={thread} at {place}: {message}"));
    }));
}

pub fn spawn_detached(mut command: std::process::Command) -> std::io::Result<std::process::Child> {
    use std::os::windows::process::CommandExt;
    command.creation_flags(BREAKAWAY_FROM_JOB).spawn().or_else(|_| command.creation_flags(0).spawn())
}

pub fn spawn() {
    if let Ok(exe) = std::env::current_exe() {
        let mut command = std::process::Command::new(exe);
        command.arg(GUARD_ARG).arg(std::process::id().to_string());
        let _ = spawn_detached(command);
    }
}

pub fn run(pid: u32) {
    let started = Instant::now();
    let code = unsafe {
        let Ok(process) = OpenProcess(PROCESS_SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
            return;
        };
        let waited = WaitForSingleObject(process, INFINITE) == WAIT_OBJECT_0;
        let mut code = 0u32;
        let read = GetExitCodeProcess(process, &mut code).is_ok();
        let _ = CloseHandle(process);
        if !waited || !read {
            return;
        }
        code
    };
    let lived = started.elapsed();
    let quit_asked = take(&quit_path());
    let reopen = should_reopen(lived, quit_asked);
    record(&ended_line(code, lived, quit_asked, reopen));
    if !reopen {
        return;
    }
    std::thread::sleep(REOPEN_DELAY);
    if let Ok(exe) = std::env::current_exe() {
        let _ = spawn_detached(std::process::Command::new(exe));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reopens_only_when_the_app_died_on_its_own_after_running_a_while() {
        assert!(should_reopen(Duration::from_secs(600), false));
        assert!(!should_reopen(Duration::from_secs(600), true));
        assert!(!should_reopen(Duration::from_secs(5), false));
    }

    #[test]
    fn every_exit_is_written_even_a_quit() {
        assert_eq!(ended_line(1, Duration::from_secs(90), true, false), "app ended code=0x00000001 after 90s quit=true reopen=false");
        assert_eq!(ended_line(0, Duration::from_secs(3), false, false), "app ended code=0x00000000 after 3s quit=false reopen=false");
    }

    #[test]
    fn a_detached_child_starts_even_when_it_cannot_leave_the_job() {
        let mut command = std::process::Command::new("cmd");
        command.args(["/c", "exit", "0"]);
        let mut child = spawn_detached(command).unwrap();
        assert!(child.wait().unwrap().success());
    }

    #[test]
    fn exit_codes_are_written_in_hex() {
        assert_eq!(exit_text(0), "0x00000000");
        assert_eq!(exit_text(0xC0000409), "0xC0000409");
    }

    #[test]
    fn the_log_keeps_lines_and_stays_small() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("taskbar").join("crash.log");
        append(&path, "primeira", 64);
        append(&path, "segunda", 64);
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("primeira") && text.contains("segunda"));
        for _ in 0..20 {
            append(&path, "uma linha comprida o bastante", 64);
        }
        assert!(std::fs::metadata(&path).unwrap().len() <= 64 + 64);
        assert!(std::fs::read_to_string(&path).unwrap().contains("uma linha comprida"));
    }

    #[test]
    fn a_quit_mark_is_read_once() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("taskbar").join("quit");
        assert!(!take(&path));
        mark(&path);
        assert!(take(&path));
        assert!(!take(&path));
    }
}
