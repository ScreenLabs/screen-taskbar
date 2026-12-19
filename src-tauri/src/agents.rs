use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ChipState {
    Waiting,
    Working,
    Done,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum AgentKind {
    Chat,
    Terminal,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Source {
    Orca,
    T3,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Agent {
    pub source: Source,
    pub id: String,
    pub title: String,
    pub state: ChipState,
    pub updated_at_ms: i64,
    pub kind: AgentKind,
    pub blocked: bool,
    pub repo: String,
    pub workspace: String,
    pub last_message: String,
    pub failed: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Chip {
    pub source: Source,
    pub id: String,
    pub title: String,
    pub state: ChipState,
    pub updated_at_ms: i64,
    pub kind: AgentKind,
    pub repo: String,
    pub workspace: String,
    pub last_message: String,
    pub can_reply: bool,
    pub failed: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoticeKind {
    Waiting,
    Done,
    Failed,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Notice {
    pub kind: NoticeKind,
    pub title: String,
    pub body: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ReplyError {
    Empty,
    OrcaInvalid,
    OrcaUnknownChat,
    OrcaRefused,
    OrcaUnreachable,
    T3UnknownThread,
    T3Closed,
    T3NeedsApp,
    T3Refused,
    T3Unreachable,
}

const NOTICE_BODY_CHARS: usize = 120;

fn rank(state: ChipState) -> u8 {
    match state {
        ChipState::Waiting => 0,
        ChipState::Working => 1,
        ChipState::Done => 2,
    }
}

pub fn visible_chips(
    agents: &[Agent],
    now_ms: i64,
    seen: &HashMap<String, i64>,
    done_window_ms: i64,
) -> Vec<Chip> {
    let mut chips: Vec<Chip> = agents
        .iter()
        .filter(|agent| {
            agent.state != ChipState::Done
                || (now_ms - agent.updated_at_ms <= done_window_ms
                    && seen.get(&agent.id).is_none_or(|&at| at < agent.updated_at_ms))
        })
        .map(|agent| Chip {
            source: agent.source,
            id: agent.id.clone(),
            title: agent.title.trim().to_string(),
            state: agent.state,
            updated_at_ms: agent.updated_at_ms,
            kind: agent.kind,
            repo: agent.repo.clone(),
            workspace: agent.workspace.clone(),
            last_message: agent.last_message.clone(),
            can_reply: agent.kind == AgentKind::Chat && agent.state == ChipState::Waiting && !agent.blocked,
            failed: agent.failed,
        })
        .collect();
    chips.sort_by(|a, b| rank(a.state).cmp(&rank(b.state)).then(b.updated_at_ms.cmp(&a.updated_at_ms)));
    chips
}

pub fn wanted_notices(notices: Vec<Notice>, waiting: bool, done: bool) -> Vec<Notice> {
    notices
        .into_iter()
        .filter(|notice| match notice.kind {
            NoticeKind::Waiting => waiting,
            NoticeKind::Done | NoticeKind::Failed => done,
        })
        .collect()
}

pub fn carry_missing_waiting(previous: Option<Vec<Agent>>, next: &[Agent]) -> Vec<Agent> {
    let mut carried = next.to_vec();
    for agent in previous.into_iter().flatten() {
        if agent.state == ChipState::Waiting && !next.iter().any(|n| n.id == agent.id) {
            carried.push(agent);
        }
    }
    carried
}

pub fn notice_body(message: &str) -> String {
    let message = message.trim();
    if message.chars().count() <= NOTICE_BODY_CHARS {
        return message.to_string();
    }
    let cut: String = message.chars().take(NOTICE_BODY_CHARS).collect();
    format!("{cut}…")
}

pub fn transitions(previous: Option<&[Agent]>, next: &[Agent]) -> Vec<Notice> {
    let Some(previous) = previous else {
        return Vec::new();
    };
    next.iter()
        .filter_map(|agent| {
            let before = previous.iter().find(|p| p.id == agent.id).map(|p| p.state);
            let title = agent.title.trim().to_string();
            match (before, agent.state) {
                (Some(ChipState::Waiting), ChipState::Waiting) => None,
                (_, ChipState::Waiting) => Some(Notice {
                    kind: NoticeKind::Waiting,
                    title,
                    body: notice_body(&agent.last_message),
                }),
                (Some(state), ChipState::Done) if state != ChipState::Done && agent.failed => Some(Notice {
                    kind: NoticeKind::Failed,
                    title,
                    body: String::new(),
                }),
                (Some(state), ChipState::Done) if state != ChipState::Done => Some(Notice {
                    kind: NoticeKind::Done,
                    title,
                    body: String::new(),
                }),
                _ => None,
            }
        })
        .collect()
}

pub fn next_previous(previous: Option<Vec<Agent>>, agents: Vec<Agent>) -> Option<Vec<Agent>> {
    match previous {
        Some(previous) if agents.is_empty() && !previous.is_empty() => Some(previous),
        _ => Some(agents),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn agent(state: ChipState, failed: bool) -> Agent {
        Agent {
            source: Source::T3,
            id: "a".into(),
            title: "Loja".into(),
            state,
            updated_at_ms: 1_000,
            kind: AgentKind::Chat,
            blocked: false,
            repo: String::new(),
            workspace: String::new(),
            last_message: String::new(),
            failed,
        }
    }

    #[test]
    fn failed_run_says_falhou() {
        let notices = transitions(Some(&[agent(ChipState::Working, false)]), &[agent(ChipState::Done, true)]);
        assert_eq!(notices, vec![Notice { kind: NoticeKind::Failed, title: "Loja".into(), body: String::new() }]);
    }

    #[test]
    fn reply_errors_are_codes() {
        assert_eq!(serde_json::to_value(ReplyError::OrcaUnknownChat).unwrap(), "orcaUnknownChat");
        assert_eq!(serde_json::to_value(ReplyError::T3UnknownThread).unwrap(), "t3UnknownThread");
        assert_eq!(serde_json::to_value(ReplyError::T3NeedsApp).unwrap(), "t3NeedsApp");
        assert_eq!(serde_json::to_value(ReplyError::Empty).unwrap(), "empty");
    }

    #[test]
    fn chip_keeps_source_and_failure() {
        let chip = visible_chips(&[agent(ChipState::Done, true)], 1_000, &HashMap::new(), 60_000).remove(0);
        assert_eq!((chip.source, chip.failed), (Source::T3, true));
        assert_eq!(serde_json::to_value(&chip).unwrap()["source"], "t3");
    }

    #[test]
    fn notices_filtered_by_type() {
        let notices = vec![
            Notice { kind: NoticeKind::Waiting, title: "a".into(), body: String::new() },
            Notice { kind: NoticeKind::Done, title: "b".into(), body: String::new() },
            Notice { kind: NoticeKind::Failed, title: "c".into(), body: String::new() },
        ];
        assert_eq!(wanted_notices(notices.clone(), true, false).len(), 1);
        let done = wanted_notices(notices.clone(), false, true);
        assert_eq!(done.iter().map(|n| n.title.as_str()).collect::<Vec<_>>(), vec!["b", "c"]);
        assert!(wanted_notices(notices, false, false).is_empty());
    }

    #[test]
    fn offline_blip_does_not_renotify_waiting() {
        let waiting = vec![agent(ChipState::Waiting, false)];
        let previous = carry_missing_waiting(Some(waiting.clone()), &[]);
        assert!(transitions(Some(&previous), &waiting).is_empty());
    }

    #[test]
    fn carried_waiting_is_replaced_by_real_state() {
        let previous = carry_missing_waiting(Some(vec![agent(ChipState::Waiting, false)]), &[agent(ChipState::Working, false)]);
        assert_eq!(previous.len(), 1);
        assert_eq!(previous[0].state, ChipState::Working);
    }
}
