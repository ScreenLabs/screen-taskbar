use std::collections::HashMap;
use std::time::Instant;

use windows::Wdk::System::SystemInformation::{NtQuerySystemInformation, SystemProcessInformation};
use windows::Win32::Foundation::STATUS_INFO_LENGTH_MISMATCH;

pub const IDLE_PROCESS: &str = "System Idle Process";
const SPARE_BYTES: u32 = 64 * 1024;
const ATTEMPTS: u32 = 5;

#[repr(C)]
#[derive(Clone, Copy)]
struct RawProcess {
    next: u32,
    threads: u32,
    private_working_set: i64,
    hard_faults: u32,
    threads_peak: u32,
    cycles: u64,
    created: i64,
    user: i64,
    kernel: i64,
    name_bytes: u16,
    name_capacity: u16,
    name: *const u16,
    priority: i32,
    pid: usize,
    parent: usize,
    handles: u32,
    session: u32,
    key: usize,
    virtual_peak: usize,
    virtual_size: usize,
    page_faults: u32,
    working_set_peak: usize,
    working_set: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Process {
    pub pid: u32,
    pub name: String,
    pub created: i64,
    pub cpu_time: u64,
    pub memory: u64,
}

fn read_table() -> Option<Vec<u64>> {
    let mut size = 0u32;
    for _ in 0..ATTEMPTS {
        let mut table = vec![0u64; size as usize / size_of::<u64>()];
        let mut needed = 0u32;
        let status = unsafe { NtQuerySystemInformation(SystemProcessInformation, table.as_mut_ptr().cast(), size, &mut needed) };
        if status.is_ok() {
            return Some(table);
        }
        if status != STATUS_INFO_LENGTH_MISMATCH {
            return None;
        }
        size = (needed + SPARE_BYTES).next_multiple_of(size_of::<u64>() as u32);
    }
    None
}

pub fn list() -> Vec<Process> {
    let Some(table) = read_table() else {
        return Vec::new();
    };
    let base = table.as_ptr().cast::<u8>();
    let mut found = Vec::new();
    let mut offset = 0;
    loop {
        let raw = unsafe { base.add(offset).cast::<RawProcess>().read_unaligned() };
        let name = if raw.name.is_null() {
            IDLE_PROCESS.to_string()
        } else {
            String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(raw.name, raw.name_bytes as usize / 2) })
        };
        found.push(Process { pid: raw.pid as u32, name, created: raw.created, cpu_time: (raw.user + raw.kernel) as u64, memory: raw.working_set as u64 });
        if raw.next == 0 {
            return found;
        }
        offset += raw.next as usize;
    }
}

pub fn names() -> HashMap<u32, String> {
    list().into_iter().map(|process| (process.pid, process.name.to_lowercase())).collect()
}

#[derive(Default)]
pub struct CpuMeter {
    last: HashMap<(u32, i64), u64>,
    at: Option<Instant>,
}

impl CpuMeter {
    pub fn usage(&mut self, processes: &[Process], now: Instant, cores: usize) -> Vec<f32> {
        let elapsed = self.at.map(|at| now.duration_since(at).as_nanos() as f64 / 100.0).unwrap_or_default();
        let usage = processes
            .iter()
            .map(|process| match self.last.get(&(process.pid, process.created)) {
                Some(before) if elapsed > 0.0 => (process.cpu_time.saturating_sub(*before) as f64 / elapsed / cores.max(1) as f64 * 100.0) as f32,
                _ => 0.0,
            })
            .collect();
        self.last = processes.iter().map(|process| ((process.pid, process.created), process.cpu_time)).collect();
        self.at = Some(now);
        usage
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn process(pid: u32, created: i64, cpu_time: u64) -> Process {
        Process { pid, name: "a.exe".into(), created, cpu_time, memory: 0 }
    }

    #[test]
    fn list_sees_this_process() {
        let own = std::env::current_exe().unwrap().file_name().unwrap().to_string_lossy().into_owned();
        let found = list().into_iter().find(|process| process.pid == std::process::id()).unwrap();
        assert_eq!(found.name, own);
        assert!(found.memory > 1024 * 1024);
        assert!(found.created > 0);
    }

    #[test]
    fn names_are_lowercase_and_cover_the_system() {
        let names = names();
        assert_eq!(names.get(&0).map(String::as_str), Some("system idle process"));
        assert_eq!(names.get(&4).map(String::as_str), Some("system"));
    }

    #[test]
    fn cpu_is_the_share_of_the_whole_machine() {
        let mut meter = CpuMeter::default();
        let start = Instant::now();
        assert_eq!(meter.usage(&[process(1, 1, 5_000_000)], start, 4), vec![0.0]);
        assert_eq!(meter.usage(&[process(1, 1, 15_000_000)], start + Duration::from_secs(1), 4), vec![25.0]);
    }

    #[test]
    fn cpu_ignores_a_reused_pid() {
        let mut meter = CpuMeter::default();
        let start = Instant::now();
        meter.usage(&[process(1, 1, 5_000_000)], start, 4);
        assert_eq!(meter.usage(&[process(1, 2, 90_000_000)], start + Duration::from_secs(1), 4), vec![0.0]);
    }

    #[test]
    fn only_the_guard_opens_a_process() {
        let banned = [concat!("Open", "Process("), concat!("refresh_", "processes")];
        let mut folders = vec![std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/src"))];
        while let Some(folder) = folders.pop() {
            for entry in std::fs::read_dir(folder).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    folders.push(path);
                } else if path.extension().is_some_and(|ext| ext == "rs") && !path.ends_with("guard.rs") {
                    let code = std::fs::read_to_string(&path).unwrap();
                    assert!(!banned.iter().any(|call| code.contains(call)), "{} opens a process", path.display());
                }
            }
        }
    }
}
