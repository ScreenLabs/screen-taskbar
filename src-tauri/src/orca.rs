use serde::Serialize;
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ChipState {
    Waiting,
    Working,
    Done,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Agent {
    pub id: String,
    pub title: String,
    pub state: ChipState,
    pub updated_at_ms: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Chip {
    pub id: String,
    pub title: String,
    pub state: ChipState,
    pub updated_at_ms: i64,
}

const NO_TITLE: &str = "Sem título";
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
            Some(Agent {
                id: agent.get("orcaSessionId")?.as_str()?.to_string(),
                title: agent.get("title").and_then(|t| t.as_str()).unwrap_or_default().to_string(),
                state: map_state(agent.get("state")?.as_str()?)?,
                updated_at_ms: agent.get("updatedAt").and_then(|u| u.as_i64()).unwrap_or_default(),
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
            title: if agent.title.trim().is_empty() { NO_TITLE.into() } else { agent.title.trim().into() },
            state: agent.state,
            updated_at_ms: agent.updated_at_ms,
        })
        .collect();
    chips.sort_by(|a, b| rank(a.state).cmp(&rank(b.state)).then(b.updated_at_ms.cmp(&a.updated_at_ms)));
    chips
}

pub fn resolve_cli(config_override: Option<&str>) -> String {
    config_override
        .map(str::to_string)
        .or_else(|| std::env::var("ORCA_CLI_COMMAND").ok().filter(|v| !v.is_empty()))
        .unwrap_or_else(|| "orca".into())
}

pub async fn fetch_agents_json(cli: &str) -> anyhow::Result<String> {
    let path = std::env::temp_dir().join(format!("screen-taskbar-orca-{}.json", std::process::id()));
    let out = std::fs::File::create(&path)?;
    let mut command = tokio::process::Command::new(cli);
    command
        .args(["agent", "list", "--json"])
        .stdin(std::process::Stdio::null())
        .stdout(out)
        .stderr(std::process::Stdio::null())
        .kill_on_drop(true);
    #[cfg(windows)]
    command.creation_flags(CREATE_NO_WINDOW);
    let status = tokio::time::timeout(FETCH_TIMEOUT, command.status()).await??;
    if !status.success() {
        anyhow::bail!("orca exited with {status}");
    }
    Ok(std::fs::read_to_string(&path)?)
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
        Agent { id: id.into(), title: title.into(), state, updated_at_ms }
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
    fn resolve_cli_prefers_override() {
        assert_eq!(resolve_cli(Some("C:/x/orca.exe")), "C:/x/orca.exe");
    }
}
