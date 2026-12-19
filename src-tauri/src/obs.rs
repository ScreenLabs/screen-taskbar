use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::net::{SocketAddr, TcpStream};
use std::path::PathBuf;
use std::time::Duration;
use tungstenite::{Message, WebSocket};
use windows::Win32::Foundation::CloseHandle;
use windows::Win32::System::Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS};

const DEFAULT_PORT: u16 = 4455;
const OBS_EXES: [&str; 3] = ["obs64.exe", "obs32.exe", "obs.exe"];

#[derive(Debug, Clone, PartialEq)]
pub struct ObsSettings {
    pub port: u16,
    pub password: Option<String>,
    pub enabled: bool,
}

#[derive(Debug)]
pub enum ConnectError {
    WrongPassword,
    Unreachable,
}

const AUTH_FAILED: u16 = 4009;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ObsIssue {
    ServerOff,
    WrongPassword,
    Unreachable,
}

#[derive(Deserialize)]
struct RawSettings {
    #[serde(default)]
    auth_required: bool,
    server_password: Option<String>,
    server_port: Option<u16>,
    server_enabled: Option<bool>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ObsStatus {
    pub connected: bool,
    pub recording: bool,
    pub record_ms: u64,
    pub streaming: bool,
    pub stream_ms: u64,
    pub issue: Option<ObsIssue>,
}

impl ObsStatus {
    pub fn problem(issue: ObsIssue) -> Self {
        Self { issue: Some(issue), ..Self::default() }
    }
}

pub fn settings_path() -> PathBuf {
    let base = std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_default();
    base.join("obs-studio").join("plugin_config").join("obs-websocket").join("config.json")
}

pub fn read_settings(json: &str) -> Option<ObsSettings> {
    let raw: RawSettings = serde_json::from_str(json).ok()?;
    let password = if raw.auth_required { raw.server_password } else { None };
    Some(ObsSettings { port: raw.server_port.unwrap_or(DEFAULT_PORT), password, enabled: raw.server_enabled.unwrap_or(true) })
}

pub fn load_settings() -> ObsSettings {
    std::fs::read_to_string(settings_path())
        .ok()
        .and_then(|text| read_settings(&text))
        .unwrap_or(ObsSettings { port: DEFAULT_PORT, password: None, enabled: true })
}

fn sha_base64(text: &str) -> String {
    STANDARD.encode(Sha256::digest(text.as_bytes()))
}

pub fn auth(password: &str, salt: &str, challenge: &str) -> String {
    sha_base64(&format!("{}{}", sha_base64(&format!("{password}{salt}")), challenge))
}

pub fn output(data: &Value) -> (bool, u64) {
    let active = data.get("outputActive").and_then(Value::as_bool).unwrap_or(false);
    let duration = data.get("outputDuration").and_then(Value::as_u64).unwrap_or(0);
    (active, duration)
}

pub fn alive(connected: bool, scan: impl FnOnce() -> bool) -> bool {
    connected || scan()
}

pub fn poll_delay(open: bool) -> std::time::Duration {
    std::time::Duration::from_secs(if open { 1 } else { 3 })
}

pub fn running() -> Option<u32> {
    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0).ok()?;
        let mut entry = PROCESSENTRY32W { dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut found = None;
        let mut more = Process32FirstW(snapshot, &mut entry).is_ok();
        while more {
            let len = entry.szExeFile.iter().position(|&c| c == 0).unwrap_or(entry.szExeFile.len());
            let name = String::from_utf16_lossy(&entry.szExeFile[..len]).to_lowercase();
            if OBS_EXES.contains(&name.as_str()) {
                found = Some(entry.th32ProcessID);
                break;
            }
            more = Process32NextW(snapshot, &mut entry).is_ok();
        }
        let _ = CloseHandle(snapshot);
        found
    }
}

#[derive(Debug)]
struct Closed(Option<u16>);

impl std::fmt::Display for Closed {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "closed {:?}", self.0)
    }
}

impl std::error::Error for Closed {}

pub struct ObsClient {
    socket: WebSocket<TcpStream>,
    next_id: u64,
}

impl ObsClient {
    pub fn connect(settings: &ObsSettings) -> Result<Self, ConnectError> {
        let address = SocketAddr::from(([127, 0, 0, 1], settings.port));
        let stream = TcpStream::connect_timeout(&address, Duration::from_millis(500)).map_err(|_| ConnectError::Unreachable)?;
        let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
        let _ = stream.set_write_timeout(Some(Duration::from_secs(2)));
        let (socket, _) = tungstenite::client(format!("ws://127.0.0.1:{}", settings.port), stream).map_err(|_| ConnectError::Unreachable)?;
        let mut client = Self { socket, next_id: 0 };
        let hello = client.read_op(0).map_err(|_| ConnectError::Unreachable)?;
        let mut identify = json!({"rpcVersion": 1, "eventSubscriptions": 0});
        if let Some(challenge) = hello.get("authentication") {
            let password = settings.password.as_deref().ok_or(ConnectError::WrongPassword)?;
            let salt = challenge.get("salt").and_then(Value::as_str).unwrap_or_default();
            let token = challenge.get("challenge").and_then(Value::as_str).unwrap_or_default();
            identify["authentication"] = json!(auth(password, salt, token));
        }
        client.send(json!({"op": 1, "d": identify})).map_err(|_| ConnectError::Unreachable)?;
        match client.read_op(2) {
            Ok(_) => Ok(client),
            Err(error) if error.downcast_ref::<Closed>().is_some_and(|closed| closed.0 == Some(AUTH_FAILED)) => Err(ConnectError::WrongPassword),
            Err(_) => Err(ConnectError::Unreachable),
        }
    }

    fn send(&mut self, value: Value) -> anyhow::Result<()> {
        self.socket.send(Message::text(value.to_string()))?;
        Ok(())
    }

    fn read_op(&mut self, op: u64) -> anyhow::Result<Value> {
        loop {
            match self.socket.read()? {
                Message::Text(text) => {
                    let value: Value = serde_json::from_str(text.as_str())?;
                    if value.get("op").and_then(Value::as_u64) == Some(op) {
                        return Ok(value.get("d").cloned().unwrap_or(Value::Null));
                    }
                }
                Message::Close(frame) => return Err(Closed(frame.map(|frame| u16::from(frame.code))).into()),
                _ => {}
            }
        }
    }

    fn request(&mut self, kind: &str) -> anyhow::Result<Value> {
        self.next_id += 1;
        let id = self.next_id.to_string();
        self.send(json!({"op": 6, "d": {"requestType": kind, "requestId": id}}))?;
        loop {
            let response = self.read_op(7)?;
            if response.get("requestId").and_then(Value::as_str) == Some(id.as_str()) {
                return Ok(response.get("responseData").cloned().unwrap_or(Value::Null));
            }
        }
    }

    pub fn status(&mut self) -> anyhow::Result<ObsStatus> {
        let (recording, record_ms) = output(&self.request("GetRecordStatus")?);
        let (streaming, stream_ms) = output(&self.request("GetStreamStatus")?);
        Ok(ObsStatus { connected: true, recording, record_ms, streaming, stream_ms, issue: None })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn connected_obs_skips_the_process_scan() {
        let mut scans = 0;
        assert!(alive(true, || {
            scans += 1;
            false
        }));
        assert_eq!(scans, 0);
        assert!(alive(false, || true));
        assert!(!alive(false, || false));
    }

    #[test]
    fn checks_slower_while_obs_is_closed() {
        assert_eq!(poll_delay(true), std::time::Duration::from_secs(1));
        assert_eq!(poll_delay(false), std::time::Duration::from_secs(3));
    }

    #[test]
    fn auth_matches_reference() {
        let auth = auth("supersecretpassword", "lM1GncleQOaCu9lT1yeUZhFYnqhsLLP1G5lAGo3ixaI=", "+IxH4CnCiqpX1rM9scsNynZzbOe4KhDeYcTNS3PDaeY=");
        assert_eq!(auth, "1Ct943GAT+6YQUUX47Ia/ncufilbe6+oD6lY+5kaCu4=");
    }

    #[test]
    fn reads_password_when_auth_required() {
        let json = r#"{"auth_required": true, "server_enabled": true, "server_password": "abc", "server_port": 4456}"#;
        assert_eq!(read_settings(json), Some(ObsSettings { port: 4456, password: Some("abc".into()), enabled: true }));
    }

    #[test]
    fn no_password_without_auth() {
        let json = r#"{"auth_required": false, "server_password": "abc", "server_enabled": false}"#;
        assert_eq!(read_settings(json), Some(ObsSettings { port: 4455, password: None, enabled: false }));
    }

    #[test]
    fn bad_json_is_none() {
        assert_eq!(read_settings("{nope"), None);
    }

    #[test]
    fn output_reads_active_and_duration() {
        let data = serde_json::json!({"outputActive": true, "outputDuration": 754000});
        assert_eq!(output(&data), (true, 754_000));
        assert_eq!(output(&serde_json::json!({})), (false, 0));
    }

    fn fake_obs(listener: std::net::TcpListener, password: &'static str) {
        let (stream, _) = listener.accept().unwrap();
        let mut socket = tungstenite::accept(stream).unwrap();
        let salt = "c2FsdA==";
        let challenge = "Y2hhbGxlbmdl";
        socket.send(Message::text(json!({"op": 0, "d": {"rpcVersion": 1, "authentication": {"salt": salt, "challenge": challenge}}}).to_string())).unwrap();
        let identify: Value = serde_json::from_str(socket.read().unwrap().to_text().unwrap()).unwrap();
        assert_eq!(identify["op"], 1);
        if identify["d"]["authentication"] != json!(auth(password, salt, challenge)) {
            socket.close(Some(tungstenite::protocol::CloseFrame { code: 4009.into(), reason: "Authentication failed.".into() })).unwrap();
            let _ = socket.flush();
            return;
        }
        socket.send(Message::text(json!({"op": 2, "d": {"negotiatedRpcVersion": 1}}).to_string())).unwrap();
        loop {
            let Ok(message) = socket.read() else { return };
            let Ok(text) = message.to_text() else { return };
            let request: Value = serde_json::from_str(text).unwrap();
            let id = request["d"]["requestId"].clone();
            let data = match request["d"]["requestType"].as_str().unwrap() {
                "GetRecordStatus" => json!({"outputActive": true, "outputDuration": 754000}),
                _ => json!({"outputActive": false, "outputDuration": 0}),
            };
            socket.send(Message::text(json!({"op": 5, "d": {"eventType": "Noise"}}).to_string())).unwrap();
            socket.send(Message::text(json!({"op": 7, "d": {"requestType": request["d"]["requestType"], "requestId": id, "requestStatus": {"result": true, "code": 100}, "responseData": data}}).to_string())).unwrap();
        }
    }

    fn fake_server(password: &'static str) -> u16 {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        std::thread::spawn(move || fake_obs(listener, password));
        port
    }

    #[test]
    fn talks_to_obs_websocket() {
        let port = fake_server("segredo");
        let mut client = ObsClient::connect(&ObsSettings { port, password: Some("segredo".into()), enabled: true }).unwrap();
        let status = client.status().unwrap();
        assert_eq!(status, ObsStatus { connected: true, recording: true, record_ms: 754_000, streaming: false, stream_ms: 0, issue: None });
    }

    #[test]
    fn wrong_password_fails() {
        let port = fake_server("segredo");
        assert!(matches!(ObsClient::connect(&ObsSettings { port, password: Some("errada".into()), enabled: true }), Err(ConnectError::WrongPassword)));
    }

    #[test]
    fn nobody_listening_is_unreachable() {
        let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        assert!(matches!(ObsClient::connect(&ObsSettings { port, password: None, enabled: true }), Err(ConnectError::Unreachable)));
    }

    #[test]
    fn issue_status_is_disconnected() {
        let status = ObsStatus::problem(ObsIssue::ServerOff);
        assert!(!status.connected);
        assert_eq!(serde_json::to_value(status).unwrap()["issue"], "serverOff");
    }

    #[test]
    #[ignore]
    fn live_obs() {
        assert!(running().is_some());
        let settings = read_settings(&std::fs::read_to_string(settings_path()).unwrap()).unwrap();
        let mut client = ObsClient::connect(&settings).unwrap();
        let status = client.status().unwrap();
        assert!(status.connected);
    }
}
