use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemStats {
    pub cpu_percent: u8,
    pub ram_used_gb: u32,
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

    pub fn sample(&mut self) -> SystemStats {
        self.system.refresh_cpu_usage();
        self.system.refresh_memory();
        SystemStats {
            cpu_percent: cpu_to_percent(self.system.global_cpu_usage()),
            ram_used_gb: bytes_to_gb(self.system.used_memory()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bytes_convert_to_rounded_gb() {
        assert_eq!(bytes_to_gb(32_212_254_720), 30);
        assert_eq!(bytes_to_gb(0), 0);
        assert_eq!(bytes_to_gb(1_610_612_736), 2);
    }

    #[test]
    fn cpu_rounds_and_clamps() {
        assert_eq!(cpu_to_percent(19.4), 19);
        assert_eq!(cpu_to_percent(100.7), 100);
        assert_eq!(cpu_to_percent(-1.0), 0);
    }
}
