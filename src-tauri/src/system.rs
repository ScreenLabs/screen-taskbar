use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemStats {
    pub cpu_percent: u8,
    pub ram_used_gb: u32,
    pub ram_percent: u8,
    pub gpu_percent: Option<u8>,
    pub net: Option<crate::network::NetRate>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProcRow {
    pub name: String,
    pub count: u32,
    pub cpu_percent: f32,
    pub memory_mb: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TopProcesses {
    pub cpu: Vec<ProcRow>,
    pub memory: Vec<ProcRow>,
}

const MIB: u64 = 1024 * 1024;

fn ram_percent(used: u64, total: u64) -> u8 {
    if total == 0 {
        return 0;
    }
    ((used as f64 / total as f64) * 100.0).round().clamp(0.0, 100.0) as u8
}
const IDLE_PROCESS: &str = "System Idle Process";

fn display_name(key: &str) -> String {
    let base = key.strip_suffix(".exe").unwrap_or(key);
    let mut chars = base.chars();
    chars.next().map(|first| first.to_uppercase().chain(chars).collect()).unwrap_or_default()
}

pub fn top_processes(samples: &[(String, f32, u64)], limit: usize) -> TopProcesses {
    let mut groups: std::collections::HashMap<String, (u32, f32, u64)> = std::collections::HashMap::new();
    for (name, cpu, bytes) in samples.iter().filter(|(name, _, _)| name != IDLE_PROCESS) {
        let entry = groups.entry(name.to_lowercase()).or_default();
        entry.0 += 1;
        entry.1 += cpu;
        entry.2 += bytes;
    }
    let rows: Vec<ProcRow> = groups
        .into_iter()
        .map(|(key, (count, cpu, bytes))| ProcRow { name: display_name(&key), count, cpu_percent: cpu, memory_mb: bytes / MIB })
        .collect();
    let mut cpu = rows.clone();
    cpu.sort_by(|a, b| b.cpu_percent.total_cmp(&a.cpu_percent).then_with(|| a.name.cmp(&b.name)));
    cpu.truncate(limit);
    let mut memory = rows;
    memory.sort_by(|a, b| b.memory_mb.cmp(&a.memory_mb).then_with(|| a.name.cmp(&b.name)));
    memory.truncate(limit);
    TopProcesses { cpu, memory }
}

const GIB: f64 = 1024.0 * 1024.0 * 1024.0;

pub fn bytes_to_gb(bytes: u64) -> u32 {
    (bytes as f64 / GIB).round() as u32
}

pub fn cpu_to_percent(usage: f32) -> u8 {
    usage.round().clamp(0.0, 100.0) as u8
}

pub struct SystemSampler {
    system: sysinfo::System,
}

impl SystemSampler {
    pub fn new() -> anyhow::Result<Self> {
        let mut system = sysinfo::System::new().map_err(|e| anyhow::anyhow!("{e:?}"))?;
        system.refresh_cpu_usage();
        Ok(Self { system })
    }

    pub fn processes(&mut self) -> Vec<(String, f32, u64)> {
        self.system.refresh_processes_specifics(
            sysinfo::ProcessesToUpdate::All,
            true,
            sysinfo::ProcessRefreshKind::nothing().with_memory().with_cpu(),
        );
        let cores = self.system.cpus().len().max(1) as f32;
        self.system
            .processes()
            .values()
            .map(|p| (p.name().to_string_lossy().into_owned(), p.cpu_usage() / cores, p.memory()))
            .collect()
    }

    pub fn sample(&mut self) -> SystemStats {
        self.system.refresh_cpu_usage();
        self.system.refresh_memory();
        SystemStats {
            cpu_percent: cpu_to_percent(self.system.global_cpu_usage()),
            ram_used_gb: bytes_to_gb(self.system.used_memory()),
            ram_percent: ram_percent(self.system.used_memory(), self.system.total_memory()),
            gpu_percent: None,
            net: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ram_percent_rounds_and_survives_zero_total() {
        assert_eq!(ram_percent(8, 16), 50);
        assert_eq!(ram_percent(2, 3), 67);
        assert_eq!(ram_percent(5, 0), 0);
    }

    #[test]
    fn bytes_convert_to_rounded_gb() {
        assert_eq!(bytes_to_gb(32_212_254_720), 30);
        assert_eq!(bytes_to_gb(0), 0);
        assert_eq!(bytes_to_gb(1_610_612_736), 2);
    }

    fn sample(name: &str, cpu: f32, mb: u64) -> (String, f32, u64) {
        (name.to_string(), cpu, mb * 1024 * 1024)
    }

    #[test]
    fn top_groups_by_exe() {
        let top = top_processes(
            &[sample("chrome.exe", 2.0, 100), sample("chrome.exe", 3.0, 200), sample("Chrome.exe", 1.0, 50), sample("Code.exe", 1.0, 10)],
            5,
        );
        assert_eq!(top.cpu[0], ProcRow { name: "Chrome".into(), count: 3, cpu_percent: 6.0, memory_mb: 350 });
        assert_eq!(top.memory[1].name, "Code");
    }

    #[test]
    fn top_skips_idle() {
        let top = top_processes(&[sample("System Idle Process", 90.0, 0), sample("Code.exe", 1.0, 10)], 5);
        assert_eq!(top.cpu.len(), 1);
        assert_eq!(top.cpu[0].name, "Code");
    }

    #[test]
    fn top_sorts_and_limits() {
        let samples: Vec<_> = (1..=7u64).map(|i| sample(&format!("p{i}.exe"), i as f32, 100 - i)).collect();
        let top = top_processes(&samples, 5);
        assert_eq!(top.cpu.iter().map(|r| r.name.as_str()).collect::<Vec<_>>(), vec!["P7", "P6", "P5", "P4", "P3"]);
        assert_eq!(top.memory.iter().map(|r| r.name.as_str()).collect::<Vec<_>>(), vec!["P1", "P2", "P3", "P4", "P5"]);
    }

    #[test]
    fn cpu_rounds_and_clamps() {
        assert_eq!(cpu_to_percent(19.4), 19);
        assert_eq!(cpu_to_percent(100.7), 100);
        assert_eq!(cpu_to_percent(-1.0), 0);
    }
}
