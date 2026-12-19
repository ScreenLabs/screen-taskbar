use crate::agents::{Notice, NoticeKind};
use crate::i18n::{self, Lang};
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

pub fn from_notice(lang: Lang, notice: &Notice) -> Island {
    let kind = match notice.kind {
        NoticeKind::Waiting => IslandKind::Waiting,
        NoticeKind::Done => IslandKind::Done,
        NoticeKind::Failed => IslandKind::Failed,
    };
    Island::new(kind, &i18n::notice_title(lang, notice.kind, &notice.title), &notice.body)
}

pub fn obs_islands(lang: Lang, previous: Option<&ObsStatus>, next: Option<&ObsStatus>) -> Vec<Island> {
    let (Some(previous), Some(next)) = (previous, next) else {
        return Vec::new();
    };
    if !previous.connected || !next.connected {
        return Vec::new();
    }
    let mut islands = Vec::new();
    if next.streaming && !previous.streaming {
        islands.push(match lang {
            Lang::Pt => Island::new(IslandKind::Live, "Você está ao vivo", "A live começou no OBS."),
            Lang::En => Island::new(IslandKind::Live, "You're live", "OBS started streaming."),
        });
    }
    if next.recording && !previous.recording {
        islands.push(match lang {
            Lang::Pt => Island::new(IslandKind::Rec, "Gravando", "O OBS começou a gravar."),
            Lang::En => Island::new(IslandKind::Rec, "Recording", "OBS started recording."),
        });
    }
    islands
}

pub fn update_island(lang: Lang, version: &str) -> Island {
    match lang {
        Lang::Pt => Island::new(IslandKind::Update, &format!("Versão {version} disponível"), "Clique em ↑ Atualizar quando quiser."),
        Lang::En => Island::new(IslandKind::Update, &format!("Version {version} is available"), "Click ↑ Update whenever you like."),
    }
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
        let kinds: Vec<IslandKind> = obs_islands(Lang::Pt, Some(&idle), Some(&both)).into_iter().map(|i| i.kind).collect();
        assert_eq!(kinds, vec![IslandKind::Live, IslandKind::Rec]);
        assert_eq!(obs_islands(Lang::Pt, Some(&idle), Some(&both))[0].title, "Você está ao vivo");
        assert_eq!(obs_islands(Lang::En, Some(&idle), Some(&both))[0].title, "You're live");
        assert_eq!(obs_islands(Lang::En, Some(&idle), Some(&both))[1].title, "Recording");
    }

    #[test]
    fn no_island_when_obs_was_unknown() {
        let live = ObsStatus { connected: true, streaming: true, ..ObsStatus::default() };
        assert!(obs_islands(Lang::Pt, None, Some(&live)).is_empty());
        let off = ObsStatus { connected: false, ..ObsStatus::default() };
        assert!(obs_islands(Lang::Pt, Some(&off), Some(&live)).is_empty());
    }

    #[test]
    fn staying_live_makes_no_island() {
        let live = ObsStatus { connected: true, streaming: true, ..ObsStatus::default() };
        assert!(obs_islands(Lang::Pt, Some(&live), Some(&live)).is_empty());
    }

    #[test]
    fn notice_names_the_chat_in_the_language() {
        let notice = Notice { kind: NoticeKind::Done, title: "Loja".into(), body: "Ajustar login".into() };
        assert_eq!(from_notice(Lang::Pt, &notice), Island { kind: IslandKind::Done, title: "Loja terminou".into(), body: "Ajustar login".into() });
        assert_eq!(from_notice(Lang::En, &notice).title, "Loja finished");
        let failed = Notice { kind: NoticeKind::Failed, title: "Loja".into(), body: String::new() };
        assert_eq!(from_notice(Lang::Pt, &failed).kind, IslandKind::Failed);
    }

    #[test]
    fn update_island_names_the_version() {
        assert_eq!(update_island(Lang::Pt, "0.7.0").title, "Versão 0.7.0 disponível");
        assert_eq!(update_island(Lang::En, "0.7.0").title, "Version 0.7.0 is available");
    }

    #[test]
    fn toast_only_without_a_bar() {
        assert!(use_island(true));
        assert!(!use_island(false));
    }
}
