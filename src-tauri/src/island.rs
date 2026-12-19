use crate::agents::{Notice, NoticeKind};
use crate::obs::ObsStatus;
use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum IslandKind {
    Waiting,
    Done,
    Failed,
    Live,
    Rec,
    Update,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Island {
    pub kind: IslandKind,
    pub title: String,
    pub body: String,
}

impl Island {
    fn new(kind: IslandKind, title: &str, body: &str) -> Self {
        Self { kind, title: title.into(), body: body.into() }
    }
}

pub fn from_notice(notice: &Notice) -> Island {
    let kind = match notice.kind {
        NoticeKind::Waiting => IslandKind::Waiting,
        NoticeKind::Done => IslandKind::Done,
        NoticeKind::Failed => IslandKind::Failed,
    };
    Island::new(kind, &notice.title, &notice.body)
}

pub fn obs_islands(previous: Option<&ObsStatus>, next: Option<&ObsStatus>) -> Vec<Island> {
    let (Some(previous), Some(next)) = (previous, next) else {
        return Vec::new();
    };
    if !previous.connected || !next.connected {
        return Vec::new();
    }
    let mut islands = Vec::new();
    if next.streaming && !previous.streaming {
        islands.push(Island::new(IslandKind::Live, "Você está ao vivo", "A live começou no OBS."));
    }
    if next.recording && !previous.recording {
        islands.push(Island::new(IslandKind::Rec, "Gravando", "O OBS começou a gravar."));
    }
    islands
}

pub fn update_island(version: &str) -> Island {
    Island::new(IslandKind::Update, &format!("Versão {version} disponível"), "Clique em ↑ Atualizar quando quiser.")
}

pub fn use_island(bars_visible: bool) -> bool {
    bars_visible
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn live_and_rec_start_make_islands() {
        let idle = ObsStatus { connected: true, ..ObsStatus::default() };
        let both = ObsStatus { connected: true, streaming: true, recording: true, ..ObsStatus::default() };
        let kinds: Vec<IslandKind> = obs_islands(Some(&idle), Some(&both)).into_iter().map(|i| i.kind).collect();
        assert_eq!(kinds, vec![IslandKind::Live, IslandKind::Rec]);
        assert_eq!(obs_islands(Some(&idle), Some(&both))[0].title, "Você está ao vivo");
    }

    #[test]
    fn no_island_when_obs_was_unknown() {
        let live = ObsStatus { connected: true, streaming: true, ..ObsStatus::default() };
        assert!(obs_islands(None, Some(&live)).is_empty());
        let off = ObsStatus { connected: false, ..ObsStatus::default() };
        assert!(obs_islands(Some(&off), Some(&live)).is_empty());
    }

    #[test]
    fn staying_live_makes_no_island() {
        let live = ObsStatus { connected: true, streaming: true, ..ObsStatus::default() };
        assert!(obs_islands(Some(&live), Some(&live)).is_empty());
    }

    #[test]
    fn notice_keeps_its_text() {
        let notice = Notice { kind: NoticeKind::Done, title: "Orca terminou".into(), body: "Ajustar login".into() };
        assert_eq!(from_notice(&notice), Island { kind: IslandKind::Done, title: "Orca terminou".into(), body: "Ajustar login".into() });
        let failed = Notice { kind: NoticeKind::Failed, title: "Falhou".into(), body: String::new() };
        assert_eq!(from_notice(&failed).kind, IslandKind::Failed);
    }

    #[test]
    fn update_island_names_the_version() {
        assert_eq!(update_island("0.6.0").title, "Versão 0.6.0 disponível");
    }

    #[test]
    fn toast_only_without_a_bar() {
        assert!(use_island(true));
        assert!(!use_island(false));
    }
}
