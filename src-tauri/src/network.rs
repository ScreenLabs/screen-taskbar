use serde::Serialize;
use std::time::Instant;
use windows::Win32::NetworkManagement::IpHelper::{FreeMibTable, GetIfTable2, IF_TYPE_SOFTWARE_LOOPBACK, MIB_IF_ROW2, MIB_IF_TABLE2};
use windows::Win32::NetworkManagement::Ndis::IfOperStatusUp;

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NetRate {
    pub down_bps: u64,
    pub up_bps: u64,
}

const HARDWARE: u8 = 1;
const FILTER: u8 = 2;
const CONNECTOR: u8 = 4;

pub fn rate(previous: (u64, u64), next: (u64, u64), elapsed_ms: u64) -> NetRate {
    let per_second = |before: u64, after: u64| if elapsed_ms == 0 { 0 } else { after.saturating_sub(before) * 1000 / elapsed_ms };
    NetRate { down_bps: per_second(previous.0, next.0), up_bps: per_second(previous.1, next.1) }
}

fn counts(row: &MIB_IF_ROW2) -> bool {
    let flags = row.InterfaceAndOperStatusFlags._bitfield;
    flags & HARDWARE != 0 && flags & CONNECTOR != 0 && flags & FILTER == 0 && row.OperStatus == IfOperStatusUp && row.Type != IF_TYPE_SOFTWARE_LOOPBACK
}

pub fn totals() -> Option<(u64, u64)> {
    let mut table: *mut MIB_IF_TABLE2 = std::ptr::null_mut();
    unsafe {
        if GetIfTable2(&mut table).is_err() || table.is_null() {
            return None;
        }
        let count = (*table).NumEntries as usize;
        let rows = std::slice::from_raw_parts((*table).Table.as_ptr(), count);
        let sum = rows.iter().filter(|row| counts(row)).fold((0u64, 0u64), |(down, up), row| (down + row.InOctets, up + row.OutOctets));
        FreeMibTable(table as *const core::ffi::c_void);
        Some(sum)
    }
}

pub struct NetSampler {
    last: Option<((u64, u64), Instant)>,
}

impl NetSampler {
    pub fn new() -> Self {
        Self { last: None }
    }

    pub fn sample(&mut self) -> Option<NetRate> {
        let now = Instant::now();
        let next = totals()?;
        let previous = self.last.replace((next, now));
        previous.map(|(before, at)| rate(before, next, now.duration_since(at).as_millis() as u64))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rate_per_second() {
        assert_eq!(rate((1_000, 500), (3_000, 1_500), 1_000), NetRate { down_bps: 2_000, up_bps: 1_000 });
        assert_eq!(rate((0, 0), (1_000, 0), 500), NetRate { down_bps: 2_000, up_bps: 0 });
    }

    #[test]
    fn counter_reset_gives_zero() {
        assert_eq!(rate((5_000, 5_000), (10, 10), 1_000), NetRate { down_bps: 0, up_bps: 0 });
    }

    #[test]
    fn zero_elapsed_gives_zero() {
        assert_eq!(rate((0, 0), (1_000, 1_000), 0), NetRate { down_bps: 0, up_bps: 0 });
    }

    #[test]
    #[ignore]
    fn live_totals() {
        let (down, up) = totals().expect("GetIfTable2");
        assert!(down > 0 && up > 0);
    }
}
