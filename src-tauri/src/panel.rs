use crate::placement::Rect;
use serde::{Deserialize, Serialize};

pub const WIDTH: f64 = 380.0;
pub const GAP: u32 = 8;
const MAX_HEIGHT_PERCENT: i32 = 60;
const REOPEN_GUARD_MS: i64 = 300;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PanelKind {
    Orca,
    System,
    Media,
    Settings,
    Tray,
    Vibrance,
}

#[derive(Debug, Default)]
pub struct PanelRuntime {
    pub kind: Option<PanelKind>,
    pub anchor_x: i32,
    pub anchor_bar: String,
    pub pending_show: bool,
    pub last_hidden: Option<(PanelKind, String, i64)>,
}

pub fn reopen_blocked(last_hidden: Option<&(PanelKind, String, i64)>, kind: PanelKind, bar: &str, now_ms: i64) -> bool {
    last_hidden.is_some_and(|(hidden, hidden_bar, at)| *hidden == kind && hidden_bar == bar && now_ms - at < REOPEN_GUARD_MS)
}

pub fn panel_rect(bar: Rect, anchor_x: i32, width: i32, height: i32, work_top: i32, work_right: i32, gap: i32) -> Rect {
    let height = height.min((bar.top - work_top) * MAX_HEIGHT_PERCENT / 100);
    let left = (bar.left + anchor_x).min(work_right - width);
    let bottom = bar.top - gap;
    Rect { left, top: bottom - height, right: left + width, bottom }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BAR: Rect = Rect { left: 12, top: 1032, right: 700, bottom: 1080 };

    #[test]
    fn panel_rect_sits_above_bar() {
        assert_eq!(panel_rect(BAR, 0, 380, 300, 0, 1920, 8), Rect { left: 12, top: 724, right: 392, bottom: 1024 });
    }

    #[test]
    fn panel_rect_caps_height() {
        let rect = panel_rect(BAR, 0, 380, 2000, 0, 1920, 8);
        assert_eq!(rect.bottom - rect.top, 619);
    }

    fn hidden(kind: PanelKind, bar: &str, at: i64) -> Option<(PanelKind, String, i64)> {
        Some((kind, bar.to_string(), at))
    }

    #[test]
    fn reopen_blocked_right_after_hide() {
        assert!(reopen_blocked(hidden(PanelKind::Orca, "bar-1", 1000).as_ref(), PanelKind::Orca, "bar-1", 1200));
        assert!(!reopen_blocked(hidden(PanelKind::Orca, "bar-1", 1000).as_ref(), PanelKind::Orca, "bar-1", 1400));
        assert!(!reopen_blocked(hidden(PanelKind::System, "bar-1", 1000).as_ref(), PanelKind::Orca, "bar-1", 1200));
        assert!(!reopen_blocked(None, PanelKind::Orca, "bar-1", 1200));
    }

    #[test]
    fn settings_kind_serializes() {
        assert_eq!(serde_json::to_string(&PanelKind::Settings).unwrap(), "\"settings\"");
    }

    #[test]
    fn other_bar_reopens_at_once() {
        assert!(!reopen_blocked(hidden(PanelKind::Orca, "bar-1", 1000).as_ref(), PanelKind::Orca, "bar-2", 1100));
    }

    #[test]
    fn panel_rect_clamps_right() {
        let rect = panel_rect(BAR, 1700, 380, 300, 0, 1920, 8);
        assert_eq!((rect.left, rect.right), (1540, 1920));
    }
}
