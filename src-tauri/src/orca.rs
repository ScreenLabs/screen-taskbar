use serde::Serialize;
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

#[derive(Debug, Clone, PartialEq)]
pub struct Agent {
    pub id: String,
    pub title: String,
    pub state: ChipState,
    pub updated_at_ms: i64,
    pub kind: AgentKind,
    pub blocked: bool,
    pub repo: String,
    pub workspace: String,
    pub last_message: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Chip {
    pub id: String,
    pub title: String,
    pub state: ChipState,
    pub updated_at_ms: i64,
    pub kind: AgentKind,
    pub repo: String,
    pub workspace: String,
    pub last_message: String,
    pub can_reply: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoticeKind {
    Waiting,
    Done,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Notice {
    pub kind: NoticeKind,
    pub title: String,
    pub body: String,
}

pub fn wanted_notices(notices: Vec<Notice>, waiting: bool, done: bool) -> Vec<Notice> {
    notices
        .into_iter()
        .filter(|notice| match notice.kind {
            NoticeKind::Waiting => waiting,
            NoticeKind::Done => done,
        })
        .collect()
}

const NO_TITLE: &str = "Sem título";
const NOTICE_BODY_CHARS: usize = 120;
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const FETCH_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(30);

fn map_state(state: &str) -> Option<ChipState> {
    match state {
        "working" => Some(ChipState::Working),
        "waiting" | "blocked" => Some(ChipState::Waiting),
        "done" => Some(ChipState::Done),
        _ => None,
    }
}

pub fn parse_agents(json: &str) -> Vec<Agent> {
    let Ok(value) = serde_json::from_str::<serde_json::Value>(json) else {
        return Vec::new();
    };
    let Some(agents) = value.pointer("/result/agents").and_then(|a| a.as_array()) else {
        return Vec::new();
    };
    agents
        .iter()
        .filter_map(|agent| {
            let text = |key: &str| agent.get(key).and_then(|v| v.as_str()).unwrap_or_default().to_string();
            let raw_state = agent.get("state")?.as_str()?;
            Some(Agent {
                id: agent.get("orcaSessionId")?.as_str()?.to_string(),
                title: text("title"),
                state: map_state(raw_state)?,
                updated_at_ms: agent.get("updatedAt").and_then(|u| u.as_i64()).unwrap_or_default(),
                kind: if text("kind") == "terminal" { AgentKind::Terminal } else { AgentKind::Chat },
                blocked: raw_state == "blocked",
                repo: text("repo"),
                workspace: text("workspace"),
                last_message: text("lastAssistantMessage"),
            })
        })
        .collect()
}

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
            id: agent.id.clone(),
            title: display_title(&agent.title),
            state: agent.state,
            updated_at_ms: agent.updated_at_ms,
            kind: agent.kind,
            repo: agent.repo.clone(),
            workspace: agent.workspace.clone(),
            last_message: agent.last_message.clone(),
            can_reply: agent.kind == AgentKind::Chat && agent.state == ChipState::Waiting && !agent.blocked,
        })
        .collect();
    chips.sort_by(|a, b| rank(a.state).cmp(&rank(b.state)).then(b.updated_at_ms.cmp(&a.updated_at_ms)));
    chips
}

fn display_title(title: &str) -> String {
    let title = title.trim();
    if title.is_empty() { NO_TITLE.into() } else { title.into() }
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
            let title = display_title(&agent.title);
            match (before, agent.state) {
                (Some(ChipState::Waiting), ChipState::Waiting) => None,
                (_, ChipState::Waiting) => Some(Notice {
                    kind: NoticeKind::Waiting,
                    title: format!("{title} precisa de você"),
                    body: notice_body(&agent.last_message),
                }),
                (Some(state), ChipState::Done) if state != ChipState::Done => Some(Notice {
                    kind: NoticeKind::Done,
                    title: format!("{title} terminou"),
                    body: String::new(),
                }),
                _ => None,
            }
        })
        .collect()
}

pub fn resolve_cli(config_override: Option<&str>) -> String {
    config_override
        .map(str::to_string)
        .or_else(|| std::env::var("ORCA_CLI_COMMAND").ok().filter(|v| !v.is_empty()))
        .unwrap_or_else(|| "orca".into())
}

static CALLS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

pub fn temp_path(tag: &str) -> std::path::PathBuf {
    let call = CALLS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    std::env::temp_dir().join(format!("screen-taskbar-{tag}-{}-{call}.json", std::process::id()))
}

pub fn next_previous(previous: Option<Vec<Agent>>, agents: Vec<Agent>) -> Option<Vec<Agent>> {
    match previous {
        Some(previous) if agents.is_empty() && !previous.is_empty() => Some(previous),
        _ => Some(agents),
    }
}

async fn run_cli(cli: &str, args: &[String], tag: &str) -> anyhow::Result<(std::process::ExitStatus, String)> {
    let path = temp_path(tag);
    let out = std::fs::File::create(&path)?;
    let mut command = tokio::process::Command::new(cli);
    command
        .args(args)
        .stdin(std::process::Stdio::null())
        .stdout(out)
        .stderr(std::process::Stdio::null())
        .kill_on_drop(true);
    #[cfg(windows)]
    command.creation_flags(CREATE_NO_WINDOW);
    let status = tokio::time::timeout(FETCH_TIMEOUT, command.status()).await;
    let text = std::fs::read_to_string(&path).unwrap_or_default();
    let _ = std::fs::remove_file(&path);
    Ok((status??, text))
}

pub async fn fetch_agents_json(cli: &str) -> anyhow::Result<String> {
    let args = ["agent", "list", "--json"].map(String::from);
    let (status, text) = run_cli(cli, &args, "orca").await?;
    if !status.success() {
        anyhow::bail!("orca exited with {status}");
    }
    Ok(text)
}

pub fn send_args(id: &str, text: &str) -> Vec<String> {
    vec!["agent".into(), "send".into(), "--id".into(), id.into(), format!("--text={text}"), "--json".into()]
}

const INVALID_SEND: &str = "Resposta inválida do Orca";

pub fn parse_send_result(json: &str) -> Result<(), String> {
    let value: serde_json::Value = serde_json::from_str(json).map_err(|_| INVALID_SEND.to_string())?;
    match value.get("ok").and_then(|ok| ok.as_bool()) {
        Some(true) => Ok(()),
        Some(false) => Err(match value.pointer("/error/code").and_then(|c| c.as_str()) {
            Some("agent_unknown") => "Chat não encontrado no Orca".into(),
            _ => "O Orca recusou a resposta".into(),
        }),
        None => Err(INVALID_SEND.into()),
    }
}

pub async fn send_reply(cli: &str, id: &str, text: &str) -> Result<(), String> {
    match run_cli(cli, &send_args(id, text), "send").await {
        Ok((_, json)) => parse_send_result(&json),
        Err(_) => Err("Não consegui falar com o Orca".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: i64 = 1_797_600_000_000;
    const WINDOW: i64 = 30 * 60_000;

    fn fixture() -> String {
        format!(
            r#"{{"id":"x","ok":true,"result":{{"agents":[
            {{"orcaSessionId":"a","kind":"chat","agent":"claude","state":"working","title":"Bosses","updatedAt":{w}}},
            {{"orcaSessionId":"b","kind":"terminal","agent":"claude","state":"blocked","title":"Fazenda","updatedAt":{b}}},
            {{"orcaSessionId":"c","kind":"chat","agent":"claude","state":"done","title":"Picareta","updatedAt":{d1}}},
            {{"orcaSessionId":"d","kind":"chat","agent":"claude","state":"done","title":"Antigo","updatedAt":{d2}}},
            {{"orcaSessionId":"e","kind":"chat","agent":"claude","state":"idle","title":"Parado","updatedAt":{w}}},
            {{"kind":"terminal","agent":"codex","state":"working","title":"Sem id","updatedAt":{w}}}
            ]}}}}"#,
            w = NOW - 60_000,
            b = NOW - 30_000,
            d1 = NOW - 10 * 60_000,
            d2 = NOW - 2 * 60 * 60_000,
        )
    }

    fn agent(id: &str, title: &str, state: ChipState, updated_at_ms: i64) -> Agent {
        Agent {
            id: id.into(),
            title: title.into(),
            state,
            updated_at_ms,
            kind: AgentKind::Chat,
            blocked: false,
            repo: String::new(),
            workspace: String::new(),
            last_message: String::new(),
        }
    }

    fn one(json_agent: &str) -> Agent {
        parse_agents(&format!(r#"{{"result":{{"agents":[{json_agent}]}}}}"#)).remove(0)
    }

    fn chip_of(agent: Agent) -> Chip {
        visible_chips(&[agent], NOW, &HashMap::new(), WINDOW).remove(0)
    }

    #[test]
    fn parse_reads_details() {
        let full = one(
            r#"{"orcaSessionId":"a","kind":"chat","state":"working","title":"T","repo":"r","workspace":"w","lastAssistantMessage":"m","updatedAt":1}"#,
        );
        assert_eq!((full.kind, full.repo.as_str(), full.workspace.as_str(), full.last_message.as_str()), (AgentKind::Chat, "r", "w", "m"));
        let bare = one(r#"{"orcaSessionId":"a","state":"working"}"#);
        assert_eq!((bare.kind, bare.repo.as_str(), bare.workspace.as_str(), bare.last_message.as_str()), (AgentKind::Chat, "", "", ""));
        assert_eq!(one(r#"{"orcaSessionId":"a","kind":"terminal","state":"working"}"#).kind, AgentKind::Terminal);
    }

    #[test]
    fn can_reply_only_for_waiting_chat() {
        assert!(chip_of(one(r#"{"orcaSessionId":"a","kind":"chat","state":"waiting","updatedAt":1}"#)).can_reply);
        assert!(!chip_of(one(r#"{"orcaSessionId":"a","kind":"chat","state":"blocked","updatedAt":1}"#)).can_reply);
        assert!(!chip_of(one(r#"{"orcaSessionId":"a","kind":"terminal","state":"waiting","updatedAt":1}"#)).can_reply);
        assert!(!chip_of(one(r#"{"orcaSessionId":"a","kind":"chat","state":"working","updatedAt":1}"#)).can_reply);
    }

    #[test]
    fn transitions_none_without_previous() {
        assert!(transitions(None, &[agent("a", "Loja", ChipState::Waiting, NOW)]).is_empty());
    }

    #[test]
    fn transitions_working_to_waiting() {
        let before = [agent("a", "Loja", ChipState::Working, NOW)];
        let mut now = agent("a", "Loja", ChipState::Waiting, NOW);
        now.last_message = "A ou B?".into();
        let notices = transitions(Some(&before), &[now]);
        assert_eq!(notices, vec![Notice { kind: NoticeKind::Waiting, title: "Loja precisa de você".into(), body: "A ou B?".into() }]);
    }

    #[test]
    fn transitions_new_agent_waiting() {
        let notices = transitions(Some(&[]), &[agent("a", "Loja", ChipState::Waiting, NOW)]);
        assert_eq!(notices.len(), 1);
        assert_eq!(notices[0].kind, NoticeKind::Waiting);
    }

    #[test]
    fn transitions_waiting_stays_quiet() {
        let before = [agent("a", "Loja", ChipState::Waiting, NOW)];
        assert!(transitions(Some(&before), &[agent("a", "Loja", ChipState::Waiting, NOW + 1)]).is_empty());
    }

    #[test]
    fn transitions_working_to_done() {
        let before = [agent("a", "Loja", ChipState::Working, NOW)];
        let notices = transitions(Some(&before), &[agent("a", "Loja", ChipState::Done, NOW)]);
        assert_eq!(notices, vec![Notice { kind: NoticeKind::Done, title: "Loja terminou".into(), body: String::new() }]);
        assert!(transitions(Some(&[]), &[agent("b", "Nova", ChipState::Done, NOW)]).is_empty());
    }

    #[test]
    fn transitions_empty_title_is_sem_titulo() {
        let notices = transitions(Some(&[]), &[agent("a", " ", ChipState::Waiting, NOW)]);
        assert_eq!(notices[0].title, "Sem título precisa de você");
    }

    #[test]
    fn notice_body_cut_on_char_boundary() {
        let long = "é".repeat(130);
        assert_eq!(notice_body(&long), format!("{}…", "é".repeat(120)));
        assert_eq!(notice_body("curto"), "curto");
    }

    #[test]
    fn parses_and_maps_states() {
        let agents = parse_agents(&fixture());
        assert_eq!(agents.len(), 4);
        let fazenda = agents.iter().find(|a| a.id == "b").unwrap();
        assert_eq!(fazenda.state, ChipState::Waiting);
        assert_eq!(fazenda.title, "Fazenda");
        assert_eq!(fazenda.updated_at_ms, NOW - 30_000);
        assert_eq!(agents.iter().find(|a| a.id == "a").unwrap().state, ChipState::Working);
        assert!(agents.iter().all(|a| a.id != "e"));
    }

    #[test]
    fn waiting_state_maps_to_waiting() {
        let json = r#"{"result":{"agents":[{"orcaSessionId":"w","state":"waiting","title":"T","updatedAt":1}]}}"#;
        assert_eq!(parse_agents(json)[0].state, ChipState::Waiting);
    }

    #[test]
    fn garbage_gives_empty() {
        assert!(parse_agents("not json").is_empty());
        assert!(parse_agents("{}").is_empty());
    }

    #[test]
    fn old_done_hidden() {
        let chips = visible_chips(&parse_agents(&fixture()), NOW, &HashMap::new(), WINDOW);
        assert!(chips.iter().all(|c| c.id != "d"));
        assert!(chips.iter().any(|c| c.id == "c"));
    }

    #[test]
    fn seen_done_hidden() {
        let seen = HashMap::from([("c".to_string(), NOW - 10 * 60_000)]);
        let chips = visible_chips(&parse_agents(&fixture()), NOW, &seen, WINDOW);
        assert!(chips.iter().all(|c| c.id != "c"));
    }

    #[test]
    fn seen_older_than_update_shows_again() {
        let seen = HashMap::from([("c".to_string(), NOW - 10 * 60_000 - 1)]);
        let chips = visible_chips(&parse_agents(&fixture()), NOW, &seen, WINDOW);
        assert!(chips.iter().any(|c| c.id == "c"));
    }

    #[test]
    fn seen_does_not_hide_working_or_waiting() {
        let seen = HashMap::from([("a".to_string(), NOW), ("b".to_string(), NOW)]);
        let chips = visible_chips(&parse_agents(&fixture()), NOW, &seen, WINDOW);
        assert!(chips.iter().any(|c| c.id == "a"));
        assert!(chips.iter().any(|c| c.id == "b"));
    }

    #[test]
    fn waiting_first_then_working_then_done() {
        let agents = vec![
            agent("d1", "D", ChipState::Done, NOW - 1_000),
            agent("w1", "W old", ChipState::Working, NOW - 5_000),
            agent("q1", "Q", ChipState::Waiting, NOW - 9_000),
            agent("w2", "W new", ChipState::Working, NOW - 1_000),
        ];
        let ids: Vec<String> = visible_chips(&agents, NOW, &HashMap::new(), WINDOW)
            .into_iter()
            .map(|c| c.id)
            .collect();
        assert_eq!(ids, vec!["q1", "w2", "w1", "d1"]);
    }

    #[test]
    fn empty_title_becomes_sem_titulo() {
        let agents = vec![agent("x", "  ", ChipState::Working, NOW)];
        let chips = visible_chips(&agents, NOW, &HashMap::new(), WINDOW);
        assert_eq!(chips[0].title, "Sem título");
    }

    #[tokio::test]
    #[ignore]
    async fn live_fetch_agents() {
        let json = fetch_agents_json(&resolve_cli(None)).await.unwrap();
        assert!(!parse_agents(&json).is_empty());
    }

    #[test]
    fn send_args_keep_text_verbatim() {
        let text = "a \"b\" & c\n<d>|^";
        assert_eq!(send_args("orca_session_id:x", text), vec!["agent", "send", "--id", "orca_session_id:x", &format!("--text={text}"), "--json"]);
        assert_eq!(send_args("x", "--now")[4], "--text=--now");
    }

    #[test]
    fn parse_send_ok() {
        assert_eq!(parse_send_result(r#"{"ok":true,"result":{}}"#), Ok(()));
    }

    #[test]
    fn parse_send_error() {
        let json = r#"{"ok":false,"error":{"code":"agent_unknown","message":"No agent x"}}"#;
        assert_eq!(parse_send_result(json), Err("Chat não encontrado no Orca".to_string()));
        let other = r#"{"ok":false,"error":{"code":"something_else","message":"English text"}}"#;
        assert_eq!(parse_send_result(other), Err("O Orca recusou a resposta".to_string()));
    }

    #[test]
    fn temp_paths_are_unique_per_call() {
        assert_ne!(temp_path("send"), temp_path("send"));
    }

    #[test]
    fn empty_poll_keeps_previous() {
        let before = vec![agent("a", "Loja", ChipState::Waiting, NOW)];
        assert_eq!(next_previous(Some(before.clone()), Vec::new()), Some(before.clone()));
        let after = vec![agent("a", "Loja", ChipState::Working, NOW)];
        assert_eq!(next_previous(Some(before), after.clone()), Some(after));
        assert_eq!(next_previous(None, Vec::new()), Some(Vec::new()));
    }

    #[test]
    fn parse_send_garbage() {
        assert_eq!(parse_send_result("nope"), Err("Resposta inválida do Orca".to_string()));
    }

    #[test]
    fn resolve_cli_prefers_override() {
        assert_eq!(resolve_cli(Some("C:/x/orca.exe")), "C:/x/orca.exe");
    }

    #[test]
    fn notices_filtered_by_type() {
        let notices = vec![
            Notice { kind: NoticeKind::Waiting, title: "a precisa de você".into(), body: String::new() },
            Notice { kind: NoticeKind::Done, title: "b terminou".into(), body: String::new() },
        ];
        assert_eq!(wanted_notices(notices.clone(), true, false).len(), 1);
        assert_eq!(wanted_notices(notices.clone(), false, true)[0].title, "b terminou");
        assert!(wanted_notices(notices, false, false).is_empty());
    }
}
