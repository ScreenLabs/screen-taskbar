use std::collections::HashMap;
use windows::Win32::System::Performance::{
    PDH_FMT_COUNTERVALUE_ITEM_W, PDH_FMT_DOUBLE, PDH_HCOUNTER, PDH_HQUERY, PDH_MORE_DATA, PdhAddEnglishCounterW, PdhCloseQuery, PdhCollectQueryData,
    PdhGetFormattedCounterArrayW, PdhOpenQueryW,
};
use windows::core::{PCWSTR, w};

const VALID_STATUS_MAX: u32 = 1;

pub fn engine_key(instance: &str) -> Option<&str> {
    let start = instance.find("luid_")?;
    let rest = &instance[start..];
    Some(rest.find("_engtype").map_or(rest, |end| &rest[..end]))
}

pub fn busiest_engine(samples: &[(String, f64)]) -> Option<u8> {
    let mut engines: HashMap<&str, f64> = HashMap::new();
    for (instance, value) in samples {
        if let Some(key) = engine_key(instance) {
            *engines.entry(key).or_default() += value;
        }
    }
    engines.values().copied().reduce(f64::max).map(|busiest| busiest.round().clamp(0.0, 100.0) as u8)
}

pub struct GpuSampler {
    query: PDH_HQUERY,
    counter: PDH_HCOUNTER,
}

unsafe impl Send for GpuSampler {}

impl GpuSampler {
    pub fn new() -> Option<Self> {
        unsafe {
            let mut query = PDH_HQUERY::default();
            if PdhOpenQueryW(PCWSTR::null(), 0, &mut query) != 0 {
                return None;
            }
            let mut counter = PDH_HCOUNTER::default();
            if PdhAddEnglishCounterW(query, w!("\\GPU Engine(*)\\Utilization Percentage"), 0, &mut counter) != 0 {
                PdhCloseQuery(query);
                return None;
            }
            PdhCollectQueryData(query);
            Some(Self { query, counter })
        }
    }

    pub fn sample(&mut self) -> Option<u8> {
        unsafe {
            if PdhCollectQueryData(self.query) != 0 {
                return None;
            }
            let mut size = 0u32;
            let mut count = 0u32;
            if PdhGetFormattedCounterArrayW(self.counter, PDH_FMT_DOUBLE, &mut size, &mut count, None) != PDH_MORE_DATA {
                return None;
            }
            let item_size = std::mem::size_of::<PDH_FMT_COUNTERVALUE_ITEM_W>();
            let mut buffer: Vec<PDH_FMT_COUNTERVALUE_ITEM_W> = Vec::with_capacity((size as usize).div_ceil(item_size));
            if PdhGetFormattedCounterArrayW(self.counter, PDH_FMT_DOUBLE, &mut size, &mut count, Some(buffer.as_mut_ptr())) != 0 {
                return None;
            }
            buffer.set_len(count as usize);
            let samples: Vec<(String, f64)> = buffer
                .iter()
                .filter(|item| item.FmtValue.CStatus <= VALID_STATUS_MAX)
                .filter_map(|item| Some((item.szName.to_string().ok()?, item.FmtValue.Anonymous.doubleValue)))
                .collect();
            busiest_engine(&samples)
        }
    }
}

impl Drop for GpuSampler {
    fn drop(&mut self) {
        unsafe {
            PdhCloseQuery(self.query);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: &str = "pid_10_luid_0x00000000_0x0000C3F1_phys_0_eng_0_engtype_3D";
    const B: &str = "pid_20_luid_0x00000000_0x0000C3F1_phys_0_eng_0_engtype_3D";
    const C: &str = "pid_20_luid_0x00000000_0x0000C3F1_phys_0_eng_3_engtype_VideoDecode";

    #[test]
    fn key_groups_processes_of_one_engine() {
        assert_eq!(engine_key(A), engine_key(B));
        assert_ne!(engine_key(A), engine_key(C));
        assert_eq!(engine_key("garbage"), None);
    }

    #[test]
    fn busiest_engine_sums_processes() {
        let samples = vec![(A.to_string(), 20.4), (B.to_string(), 14.0), (C.to_string(), 50.0)];
        assert_eq!(busiest_engine(&samples), Some(50));
        let samples = vec![(A.to_string(), 40.0), (B.to_string(), 30.2), (C.to_string(), 50.0)];
        assert_eq!(busiest_engine(&samples), Some(70));
    }

    #[test]
    fn clamps_and_handles_empty() {
        assert_eq!(busiest_engine(&[(A.to_string(), 80.0), (B.to_string(), 70.0)]), Some(100));
        assert_eq!(busiest_engine(&[]), None);
        assert_eq!(busiest_engine(&[("x".to_string(), 5.0)]), None);
    }

    #[test]
    #[ignore]
    fn live_gpu() {
        let mut sampler = GpuSampler::new().expect("pdh");
        std::thread::sleep(std::time::Duration::from_millis(1100));
        assert!(sampler.sample().is_some());
    }
}
