use crate::agents::{Agent, AgentKind, ChipState, Source};
use rusqlite::{Connection, OpenFlags, Row};
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;
use tokio::io::AsyncWriteExt;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const CONNECT_TIMEOUT: Duration = Duration::from_millis(500);
const BUSY_TIMEOUT: Duration = Duration::from_secs(1);
const SEND_TIMEOUT: Duration = Duration::from_secs(30);

const THREADS_SQL: &str = r#"
SELECT
    t.thread_id AS id,
    t.title AS title,
    coalesce(p.title, '') AS project,
    coalesce(json_extract(t.payload_json, '$.branch'), '') AS branch,
    r.status AS status,
    CAST(round((julianday(r.requested_at) - 2440587.5) * 86400000) AS INTEGER) AS started_ms,
    CAST(round((julianday(r.completed_at) - 2440587.5) * 86400000) AS INTEGER) AS completed_ms,
    r.completed_at IS NOT NULL AND max(
        coalesce(json_extract(t.payload_json, '$.lastVisitedAt'), ''),
        coalesce(json_extract(t.payload_json, '$.settledAt'), '')
    ) >= r.completed_at AS seen,
    coalesce((
        SELECT substr(trim(json_extract(m.payload_json, '$.text')), 1, 600)
        FROM orchestration_v2_projection_messages m
        WHERE m.thread_id = t.thread_id AND m.role = 'assistant' AND trim(json_extract(m.payload_json, '$.text')) <> ''
        ORDER BY m.created_at DESC, m.message_id DESC LIMIT 1
    ), '') AS last_message,
    (
        SELECT json_group_array(json_object(
            'kind', q.kind,
            'at', CAST(round((julianday(q.created_at) - 2440587.5) * 86400000) AS INTEGER),
            'questions', (
                SELECT '' || json_extract(i.payload_json, '$.questions')
                FROM orchestration_v2_projection_turn_items i
                WHERE i.run_id = r.run_id AND i.type = 'user_input_request'
                    AND json_extract(i.payload_json, '$.requestId') = q.runtime_request_id
                LIMIT 1
            )
        ))
        FROM orchestration_v2_projection_runtime_requests q
        WHERE q.thread_id = t.thread_id AND q.status = 'pending' AND q.kind <> 'auth_refresh'
    ) AS requests,
    (
        SELECT CAST(round((julianday(max(i.updated_at)) - 2440587.5) * 86400000) AS INTEGER)
        FROM orchestration_v2_projection_turn_items i
        WHERE i.run_id = r.run_id AND i.type IN ('secret_request', 'link_request')
            AND coalesce(json_extract(i.payload_json, '$.secretStatus'), json_extract(i.payload_json, '$.linkStatus')) = 'pending'
    ) AS card_ms
FROM orchestration_v2_projection_threads t
JOIN orchestration_v2_projection_runs r ON r.run_id = (
    SELECT x.run_id FROM orchestration_v2_projection_runs x
    WHERE x.thread_id = t.thread_id AND x.status <> 'queued'
    ORDER BY x.completed_at IS NULL DESC, x.completed_at DESC, x.ordinal DESC LIMIT 1
)
LEFT JOIN projection_projects p ON p.project_id = t.project_id
WHERE t.deleted_at IS NULL AND t.archived_at IS NULL
    AND coalesce(json_extract(t.payload_json, '$.lineage.relationshipToParent'), '') <> 'subagent'
    AND (
        r.completed_at IS NULL
        OR r.completed_at >= strftime('%Y-%m-%dT%H:%M:%fZ', ?1 / 1000.0, 'unixepoch')
        OR EXISTS (
            SELECT 1 FROM orchestration_v2_projection_runtime_requests q
            WHERE q.thread_id = t.thread_id AND q.status = 'pending' AND q.kind <> 'auth_refresh'
        )
    )
"#;

struct Waiting {
    since_ms: i64,
    question: Option<String>,
    can_answer: bool,
}

fn waiting(requests: &str, card_ms: Option<i64>) -> Option<Waiting> {
    let requests: Vec<Value> = serde_json::from_str(requests).unwrap_or_default();
    let since_ms = requests.iter().filter_map(|r| r["at"].as_i64()).chain(card_ms).min()?;
    let questions: Vec<Value> = requests
        .iter()
        .filter_map(|r| serde_json::from_str::<Vec<Value>>(r["questions"].as_str()?).ok())
        .flatten()
        .collect();
    let single = requests.len() == 1 && requests[0]["kind"] == "user_input" && questions.len() == 1;
    Some(Waiting {
        since_ms,
        question: questions.first().and_then(|q| q["question"].as_str()).map(str::to_string),
        can_answer: single && card_ms.is_none(),
    })
}

fn to_agent(row: &Row, online: bool) -> rusqlite::Result<Option<Agent>> {
    let status: String = row.get("status")?;
    let started_ms: i64 = row.get("started_ms")?;
    let completed_ms: Option<i64> = row.get("completed_ms")?;
    let seen: bool = row.get("seen")?;
    let last_message: String = row.get("last_message")?;
    let waiting = waiting(&row.get::<_, String>("requests")?, row.get("card_ms")?);
    let blocked = waiting.as_ref().is_some_and(|w| !w.can_answer);
    let (state, updated_at_ms, last_message) = match (waiting, status.as_str(), completed_ms) {
        (Some(_), _, _) if !online => return Ok(None),
        (Some(waiting), _, _) => (ChipState::Waiting, waiting.since_ms, waiting.question.unwrap_or(last_message)),
        (None, "preparing" | "starting" | "running" | "waiting", None) if online => (ChipState::Working, started_ms, last_message),
        (None, "completed" | "failed", Some(at)) if !seen => (ChipState::Done, at, last_message),
        _ => return Ok(None),
    };
    Ok(Some(Agent {
        source: Source::T3,
        id: row.get("id")?,
        title: row.get("title")?,
        state,
        updated_at_ms,
        kind: AgentKind::Chat,
        blocked,
        repo: row.get("project")?,
        workspace: row.get("branch")?,
        last_message,
        failed: state == ChipState::Done && status == "failed",
    }))
}

pub fn read_threads(connection: &Connection, since_ms: i64, online: bool) -> rusqlite::Result<Vec<Agent>> {
    let mut statement = connection.prepare(THREADS_SQL)?;
    let rows = statement.query_map([since_ms], |row| to_agent(row, online))?;
    rows.filter_map(Result::transpose).collect()
}

fn home() -> PathBuf {
    std::env::var_os("T3CODE_HOME")
        .filter(|home| !home.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(std::env::var_os("USERPROFILE").unwrap_or_default()).join(".t3"))
}

fn server_address(runtime: &str) -> Option<String> {
    let runtime: Value = serde_json::from_str(runtime).ok()?;
    let host = match runtime["host"].as_str() {
        None | Some("" | "0.0.0.0" | "::") => "127.0.0.1",
        Some(host) => host,
    };
    let port = runtime["port"].as_u64()?;
    Some(if host.contains(':') { format!("[{host}]:{port}") } else { format!("{host}:{port}") })
}

async fn server_online(userdata: &Path) -> bool {
    let Some(address) = std::fs::read_to_string(userdata.join("server-runtime.json")).ok().and_then(|text| server_address(&text)) else {
        return false;
    };
    matches!(tokio::time::timeout(CONNECT_TIMEOUT, tokio::net::TcpStream::connect(address)).await, Ok(Ok(_)))
}

pub async fn fetch(since_ms: i64) -> anyhow::Result<Vec<Agent>> {
    let userdata = home().join("userdata");
    let database = userdata.join("statev2.sqlite");
    if !database.exists() {
        return Ok(Vec::new());
    }
    let online = server_online(&userdata).await;
    let agents = tauri::async_runtime::spawn_blocking(move || {
        let connection = Connection::open_with_flags(database, OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX)?;
        connection.busy_timeout(BUSY_TIMEOUT)?;
        read_threads(&connection, since_ms, online)
    })
    .await??;
    Ok(agents)
}

fn send_error(stderr: &str) -> String {
    if stderr.contains("not found") {
        "Thread não encontrada no T3".into()
    } else if stderr.contains("No running T3 Code server") {
        "Abra o T3 Code para responder".into()
    } else if stderr.contains("is waiting on") {
        "Responda no T3".into()
    } else {
        "O T3 recusou a resposta".into()
    }
}

async fn run_send(id: &str, text: &str) -> anyhow::Result<std::process::Output> {
    let mut command = tokio::process::Command::new(home().join("bin").join("t3.cmd"));
    command
        .args(["thread", "send", "--json", id, "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    #[cfg(windows)]
    command.creation_flags(CREATE_NO_WINDOW);
    let mut child = command.spawn()?;
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(text.as_bytes()).await;
    }
    Ok(tokio::time::timeout(SEND_TIMEOUT, child.wait_with_output()).await??)
}

pub async fn send_reply(id: &str, text: &str) -> Result<(), String> {
    match run_send(id, text).await {
        Ok(output) if output.status.success() => Ok(()),
        Ok(output) => Err(send_error(&String::from_utf8_lossy(&output.stderr))),
        Err(_) => Err("Não consegui falar com o T3".into()),
    }
}

fn thread_link(environment: &str, id: &str) -> Option<String> {
    let safe = |part: &str| !part.is_empty() && part.chars().all(|c| c.is_ascii_alphanumeric() || "-_.:".contains(c));
    let environment = environment.trim();
    (safe(environment) && safe(id)).then(|| format!("t3code://threads/{environment}/{id}"))
}

pub fn link(id: &str) -> Option<String> {
    let environment = std::fs::read_to_string(home().join("userdata").join("environment-id")).ok()?;
    thread_link(&environment, id)
}

#[cfg(test)]
mod tests {
    use super::*;

    const DAY: i64 = 1_797_552_000_000;
    const ONE_QUESTION: &str = r#"[{"id":"q1","question":"Apago a tabela?"}]"#;

    fn database() -> Connection {
        let connection = Connection::open_in_memory().unwrap();
        connection
            .execute_batch(
                "CREATE TABLE projection_projects (project_id TEXT, title TEXT);
                CREATE TABLE orchestration_v2_projection_threads (thread_id TEXT, project_id TEXT, title TEXT, archived_at TEXT, deleted_at TEXT, payload_json TEXT);
                CREATE TABLE orchestration_v2_projection_runs (run_id TEXT, thread_id TEXT, ordinal INTEGER, status TEXT, requested_at TEXT, completed_at TEXT);
                CREATE TABLE orchestration_v2_projection_messages (message_id TEXT, thread_id TEXT, role TEXT, created_at TEXT, payload_json TEXT);
                CREATE TABLE orchestration_v2_projection_runtime_requests (runtime_request_id TEXT, thread_id TEXT, kind TEXT, status TEXT, created_at TEXT);
                CREATE TABLE orchestration_v2_projection_turn_items (run_id TEXT, type TEXT, updated_at TEXT, payload_json TEXT);
                INSERT INTO projection_projects VALUES ('p', 'site-escola');",
            )
            .unwrap();
        connection
    }

    fn thread(connection: &Connection, payload: &str) {
        connection
            .execute("INSERT INTO orchestration_v2_projection_threads VALUES ('t', 'p', 'Login', NULL, NULL, ?1)", [payload])
            .unwrap();
        connection
            .execute_batch(
                r#"INSERT INTO orchestration_v2_projection_messages VALUES ('m1', 't', 'assistant', '2026-12-18T10:00:00.000Z', '{"text":"Antiga"}');
                INSERT INTO orchestration_v2_projection_messages VALUES ('m2', 't', 'assistant', '2026-12-18T10:01:00.000Z', '{"text":"Mexendo no login"}');
                INSERT INTO orchestration_v2_projection_messages VALUES ('m3', 't', 'assistant', '2026-12-18T10:02:00.000Z', '{"text":"  "}');"#,
            )
            .unwrap();
    }

    fn run(connection: &Connection, ordinal: i64, status: &str, completed_at: Option<&str>) {
        connection
            .execute(
                "INSERT INTO orchestration_v2_projection_runs VALUES ('r' || ?1, 't', ?1, ?2, '2026-12-18T10:00:00.000Z', ?3)",
                (ordinal, status, completed_at),
            )
            .unwrap();
    }

    fn request(connection: &Connection, id: &str, kind: &str, questions: Option<&str>) {
        connection
            .execute(
                "INSERT INTO orchestration_v2_projection_runtime_requests VALUES (?1, 't', ?2, 'pending', '2026-12-18T10:05:00.000Z')",
                (id, kind),
            )
            .unwrap();
        if let Some(questions) = questions {
            connection
                .execute(
                    "INSERT INTO orchestration_v2_projection_turn_items VALUES ('r1', 'user_input_request', '2026-12-18T10:05:00.000Z', ?1)",
                    [format!(r#"{{"requestId":"{id}","questions":{questions}}}"#)],
                )
                .unwrap();
        }
    }

    fn read(connection: &Connection) -> Vec<Agent> {
        read_threads(connection, DAY, true).unwrap()
    }

    #[test]
    fn running_thread_is_working() {
        let connection = database();
        thread(&connection, r#"{"branch":"main"}"#);
        run(&connection, 1, "running", None);
        let agents = read(&connection);
        assert_eq!(agents.len(), 1);
        let agent = &agents[0];
        assert_eq!((agent.source, agent.state, agent.blocked, agent.failed), (Source::T3, ChipState::Working, false, false));
        assert_eq!((agent.repo.as_str(), agent.workspace.as_str()), ("site-escola", "main"));
        assert_eq!(agent.last_message, "Mexendo no login");
        assert_eq!(agent.updated_at_ms, DAY + 10 * 3_600_000);
    }

    #[test]
    fn closed_t3_drops_active_threads_and_keeps_finished() {
        let active = database();
        thread(&active, "{}");
        run(&active, 1, "running", None);
        assert!(read_threads(&active, DAY, false).unwrap().is_empty());
        request(&active, "q", "user_input", Some(ONE_QUESTION));
        assert!(read_threads(&active, DAY, false).unwrap().is_empty());

        let finished = database();
        thread(&finished, "{}");
        run(&finished, 1, "completed", Some("2026-12-18T11:00:00.500Z"));
        let agents = read_threads(&finished, DAY, false).unwrap();
        assert_eq!((agents[0].state, agents[0].updated_at_ms), (ChipState::Done, DAY + 11 * 3_600_000 + 500));
    }

    #[test]
    fn one_question_can_be_answered() {
        let connection = database();
        thread(&connection, "{}");
        run(&connection, 1, "running", None);
        request(&connection, "q", "user_input", Some(ONE_QUESTION));
        let agent = read(&connection).remove(0);
        assert_eq!((agent.state, agent.blocked), (ChipState::Waiting, false));
        assert_eq!(agent.last_message, "Apago a tabela?");
        assert_eq!(agent.updated_at_ms, DAY + 10 * 3_600_000 + 300_000);
    }

    #[test]
    fn two_questions_are_answered_in_t3() {
        let connection = database();
        thread(&connection, "{}");
        run(&connection, 1, "running", None);
        request(&connection, "q", "user_input", Some(r#"[{"question":"A?"},{"question":"B?"}]"#));
        let agent = read(&connection).remove(0);
        assert_eq!((agent.state, agent.blocked, agent.last_message.as_str()), (ChipState::Waiting, true, "A?"));
    }

    #[test]
    fn two_requests_are_answered_in_t3() {
        let connection = database();
        thread(&connection, "{}");
        run(&connection, 1, "running", None);
        request(&connection, "q1", "user_input", Some(ONE_QUESTION));
        request(&connection, "q2", "user_input", Some(ONE_QUESTION));
        assert!(read(&connection)[0].blocked);
    }

    #[test]
    fn approval_is_answered_in_t3() {
        let connection = database();
        thread(&connection, "{}");
        run(&connection, 1, "running", None);
        request(&connection, "q", "command_execution", None);
        let agent = read(&connection).remove(0);
        assert_eq!((agent.state, agent.blocked, agent.last_message.as_str()), (ChipState::Waiting, true, "Mexendo no login"));
    }

    #[test]
    fn secret_card_waits_until_saved() {
        let connection = database();
        thread(&connection, "{}");
        run(&connection, 1, "running", None);
        let insert = "INSERT INTO orchestration_v2_projection_turn_items VALUES ('r1', 'secret_request', '2026-12-18T10:06:00.000Z', ?1)";
        connection.execute(insert, [r#"{"secretStatus":"saved"}"#]).unwrap();
        assert_eq!(read(&connection)[0].state, ChipState::Working);
        connection.execute(insert, [r#"{"secretStatus":"pending"}"#]).unwrap();
        assert_eq!((read(&connection)[0].state, read(&connection)[0].blocked), (ChipState::Waiting, true));
    }

    #[test]
    fn auth_refresh_is_not_a_question() {
        let connection = database();
        thread(&connection, "{}");
        run(&connection, 1, "running", None);
        request(&connection, "q", "auth_refresh", None);
        assert_eq!(read(&connection)[0].state, ChipState::Working);
    }

    #[test]
    fn failed_run_is_marked() {
        let connection = database();
        thread(&connection, "{}");
        run(&connection, 1, "failed", Some("2026-12-18T11:00:00.000Z"));
        let agent = read(&connection).remove(0);
        assert_eq!((agent.state, agent.failed), (ChipState::Done, true));
    }

    #[test]
    fn finished_and_visited_is_hidden() {
        for (visited, shown) in [("2026-12-18T10:59:59.000Z", 1), ("2026-12-18T11:00:01.000Z", 0)] {
            let connection = database();
            thread(&connection, &format!(r#"{{"lastVisitedAt":"{visited}"}}"#));
            run(&connection, 1, "completed", Some("2026-12-18T11:00:00.000Z"));
            assert_eq!(read(&connection).len(), shown);
        }
    }

    #[test]
    fn hides_interrupted_old_and_subagent_threads() {
        let interrupted = database();
        thread(&interrupted, "{}");
        run(&interrupted, 1, "interrupted", Some("2026-12-18T11:00:00.000Z"));
        assert!(read(&interrupted).is_empty());

        let old = database();
        thread(&old, "{}");
        run(&old, 1, "completed", Some("2026-12-17T11:00:00.000Z"));
        assert!(read(&old).is_empty());

        let subagent = database();
        thread(&subagent, r#"{"lineage":{"relationshipToParent":"subagent"}}"#);
        run(&subagent, 1, "running", None);
        assert!(read(&subagent).is_empty());
    }

    #[test]
    fn hides_archived_and_deleted_threads() {
        for column in ["archived_at", "deleted_at"] {
            let connection = database();
            thread(&connection, "{}");
            run(&connection, 1, "running", None);
            connection
                .execute(&format!("UPDATE orchestration_v2_projection_threads SET {column} = '2026-12-18T10:00:00.000Z'"), [])
                .unwrap();
            assert!(read(&connection).is_empty());
        }
    }

    #[test]
    fn queued_message_does_not_hide_the_active_run() {
        let connection = database();
        thread(&connection, "{}");
        run(&connection, 1, "running", None);
        run(&connection, 2, "queued", None);
        assert_eq!(read(&connection)[0].state, ChipState::Working);
    }

    #[test]
    fn changed_schema_is_an_error() {
        let connection = database();
        connection.execute_batch("DROP TABLE orchestration_v2_projection_runs").unwrap();
        assert!(read_threads(&connection, DAY, true).is_err());
    }

    #[test]
    fn server_address_from_runtime_file() {
        assert_eq!(server_address(r#"{"host":"127.0.0.1","port":3773}"#).as_deref(), Some("127.0.0.1:3773"));
        assert_eq!(server_address(r#"{"host":"0.0.0.0","port":1}"#).as_deref(), Some("127.0.0.1:1"));
        assert_eq!(server_address(r#"{"host":"::1","port":1}"#).as_deref(), Some("[::1]:1"));
        assert_eq!(server_address("{}"), None);
        assert_eq!(server_address("nope"), None);
    }

    #[test]
    fn send_errors_in_portuguese() {
        assert_eq!(send_error("The thread was not found. Thread ids"), "Thread não encontrada no T3");
        assert_eq!(send_error("No running T3 Code server uses C:\\x"), "Abra o T3 Code para responder");
        assert_eq!(send_error("Thread x is waiting on 2 questions."), "Responda no T3");
        assert_eq!(send_error("boom"), "O T3 recusou a resposta");
    }

    #[test]
    fn thread_link_refuses_unsafe_ids() {
        assert_eq!(thread_link("env-1\n", "ab-2").as_deref(), Some("t3code://threads/env-1/ab-2"));
        assert_eq!(thread_link("env", "a/b"), None);
        assert_eq!(thread_link("env", "a&b"), None);
        assert_eq!(thread_link("", "a"), None);
    }

    #[tokio::test]
    #[ignore]
    async fn live_fetch_threads() {
        let agents = fetch(0).await.unwrap();
        for agent in &agents {
            println!("{:?} {} | {} | {}", agent.state, agent.title, agent.repo, agent.workspace);
        }
        assert!(!agents.is_empty());
    }

    #[tokio::test]
    #[ignore]
    async fn live_send_to_unknown_thread() {
        let sent = send_reply("00000000-0000-0000-0000-000000000000", "a \"b\" & c %PATH%\nd").await;
        assert_eq!(sent, Err("Thread não encontrada no T3".into()));
    }
}
