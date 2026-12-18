use serde::Serialize;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

const PROTOCOL_VERSION: i32 = 767;
const DEFAULT_PORT: u16 = 25565;
const MAX_RESPONSE: usize = 1 << 20;

pub fn encode_varint(value: i32) -> Vec<u8> {
    let mut remaining = value as u32;
    let mut out = Vec::with_capacity(5);
    loop {
        let byte = (remaining & 0x7F) as u8;
        remaining >>= 7;
        if remaining == 0 {
            out.push(byte);
            return out;
        }
        out.push(byte | 0x80);
    }
}

pub fn handshake_packet(host: &str, port: u16) -> Vec<u8> {
    let mut body = encode_varint(0);
    body.extend(encode_varint(PROTOCOL_VERSION));
    body.extend(encode_varint(host.len() as i32));
    body.extend(host.as_bytes());
    body.extend(port.to_be_bytes());
    body.extend(encode_varint(1));
    let mut packet = encode_varint(body.len() as i32);
    packet.extend(body);
    packet
}

pub fn parse_online(json: &str) -> Option<u32> {
    let value: serde_json::Value = serde_json::from_str(json).ok()?;
    value.get("players")?.get("online")?.as_u64().map(|n| n as u32)
}

pub fn parse_favicon(json: &str) -> Option<String> {
    let value: serde_json::Value = serde_json::from_str(json).ok()?;
    let favicon = value.get("favicon")?.as_str()?;
    favicon.starts_with("data:image/png;base64,").then(|| favicon.to_string())
}

pub async fn resolve(host: &str) -> (String, u16) {
    let fallback = (host.to_string(), DEFAULT_PORT);
    let Ok(builder) = hickory_resolver::TokioResolver::builder_tokio() else {
        return fallback;
    };
    let Ok(resolver) = builder.build() else {
        return fallback;
    };
    let Ok(lookup) = resolver.srv_lookup(format!("_minecraft._tcp.{host}.")).await else {
        return fallback;
    };
    lookup
        .answers()
        .iter()
        .filter_map(|record| match &record.data {
            hickory_resolver::proto::rr::RData::SRV(srv) => Some(srv),
            _ => None,
        })
        .min_by_key(|srv| srv.priority)
        .map(|srv| (srv.target.to_utf8().trim_end_matches('.').to_string(), srv.port))
        .unwrap_or(fallback)
}

async fn read_varint(stream: &mut TcpStream) -> anyhow::Result<i32> {
    let mut result: u32 = 0;
    for shift in 0..5 {
        let byte = stream.read_u8().await?;
        result |= ((byte & 0x7F) as u32) << (7 * shift);
        if byte & 0x80 == 0 {
            return Ok(result as i32);
        }
    }
    anyhow::bail!("varint too long")
}

async fn exchange(host: &str, port: u16) -> anyhow::Result<String> {
    let mut stream = TcpStream::connect((host, port)).await?;
    stream.write_all(&handshake_packet(host, port)).await?;
    stream.write_all(&[0x01, 0x00]).await?;
    read_varint(&mut stream).await?;
    if read_varint(&mut stream).await? != 0 {
        anyhow::bail!("unexpected packet id");
    }
    let length = read_varint(&mut stream).await? as usize;
    if length > MAX_RESPONSE {
        anyhow::bail!("response too large");
    }
    let mut buffer = vec![0; length];
    stream.read_exact(&mut buffer).await?;
    Ok(String::from_utf8(buffer)?)
}

pub async fn ping_status(host: &str, timeout: Duration) -> anyhow::Result<(u32, Option<String>)> {
    let json = tokio::time::timeout(timeout, async {
        let (target, port) = resolve(host).await;
        exchange(&target, port).await
    })
    .await??;
    let online = parse_online(&json).ok_or_else(|| anyhow::anyhow!("no player count"))?;
    Ok((online, parse_favicon(&json)))
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct ScreenStatus {
    pub online: Option<u32>,
    pub stale: bool,
    pub favicon: Option<String>,
}

impl ScreenStatus {
    pub fn after_success(&self, n: u32, favicon: Option<String>) -> Self {
        Self { online: Some(n), stale: false, favicon: favicon.or_else(|| self.favicon.clone()) }
    }

    pub fn after_failure(&self) -> Self {
        Self { online: self.online, stale: true, favicon: self.favicon.clone() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn varint_known_values() {
        assert_eq!(encode_varint(0), vec![0x00]);
        assert_eq!(encode_varint(300), vec![0xAC, 0x02]);
        assert_eq!(encode_varint(25565), vec![0xDD, 0xC7, 0x01]);
        assert_eq!(encode_varint(-1), vec![0xFF, 0xFF, 0xFF, 0xFF, 0x0F]);
    }

    #[test]
    fn handshake_starts_with_length_and_id() {
        let packet = handshake_packet("a", 25565);
        assert_eq!(packet[0] as usize, packet.len() - 1);
        assert_eq!(packet[1], 0x00);
        assert_eq!(*packet.last().unwrap(), 0x01);
    }

    #[test]
    fn parse_online_reads_players() {
        assert_eq!(parse_online(r#"{"players":{"online":334,"max":2026}}"#), Some(334));
        assert_eq!(parse_online(r#"{"version":{}}"#), None);
        assert_eq!(parse_online("x"), None);
    }

    #[test]
    fn parse_favicon_reads_data_url() {
        assert_eq!(
            parse_favicon(r#"{"favicon":"data:image/png;base64,AAAA"}"#),
            Some("data:image/png;base64,AAAA".to_string())
        );
        assert_eq!(parse_favicon(r#"{"favicon":"http://x"}"#), None);
        assert_eq!(parse_favicon("{}"), None);
    }

    #[test]
    fn failure_keeps_last_value() {
        let f = "data:image/png;base64,AAAA".to_string();
        let status = ScreenStatus::default().after_success(334, Some(f.clone())).after_failure();
        assert_eq!(status, ScreenStatus { online: Some(334), stale: true, favicon: Some(f) });
        assert_eq!(ScreenStatus::default().after_failure().online, None);
        assert!(ScreenStatus::default().after_failure().stale);
    }

    #[test]
    fn success_without_favicon_keeps_previous() {
        let f = "data:image/png;base64,AAAA".to_string();
        let status = ScreenStatus::default().after_success(1, Some(f.clone())).after_success(2, None);
        assert_eq!(status.favicon, Some(f));
        assert_eq!(status.online, Some(2));
        assert!(!status.stale);
    }

    #[tokio::test]
    #[ignore]
    async fn live_ping_redescreen() {
        let (online, favicon) = ping_status("redescreen.com", Duration::from_secs(5)).await.unwrap();
        println!("online={online}");
        assert!(online > 0);
        assert!(favicon.is_some());
    }
}
