//! Live source: Solana JSON-RPC WebSocket `logsSubscribe` filtered to
//! transactions that mention the Pump program. Works with Helius or any
//! standard Solana RPC WebSocket endpoint. Read-only: never signs or sends.

use std::time::{Duration, Instant};

use futures_util::{SinkExt, StreamExt};
use serde_json::{Value, json};
use tokio::sync::mpsc;
use tokio_tungstenite::tungstenite::Message;

use super::backoff::Backoff;
use super::{IngestMsg, LogNotification};
use crate::domain::{ConnectionState, EventSource};
use crate::protocol::constants::PUMP_PROGRAM_ID;

pub struct LiveSource {
    pub url: String,
    pub commitment: String,
    pub backoff: Backoff,
    /// Reconnect if no frame (data or pong) arrives for this long.
    pub stale_after: Duration,
    pub ping_every: Duration,
}

impl LiveSource {
    pub fn new(url: String, commitment: String) -> Self {
        Self {
            url,
            commitment,
            backoff: Backoff::new(Duration::from_millis(500), Duration::from_secs(30)),
            stale_after: Duration::from_secs(60),
            ping_every: Duration::from_secs(20),
        }
    }
}

enum SessionEnd {
    /// Pipeline receiver dropped: shut down for good.
    Shutdown,
    Disconnected(String),
}

/// Remove anything that looks like a credential from an error message.
pub fn redact(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find("api-key=") {
        out.push_str(&rest[..i + 8]);
        out.push_str("***");
        rest = &rest[i + 8..];
        let end = rest.find(|c: char| c == '&' || c == ' ' || c == '"' || c == ')').unwrap_or(rest.len());
        rest = &rest[end..];
    }
    out.push_str(rest);
    out
}

pub fn subscribe_request(commitment: &str) -> String {
    json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "logsSubscribe",
        "params": [{ "mentions": [PUMP_PROGRAM_ID.to_string()] }, { "commitment": commitment }]
    })
    .to_string()
}

#[derive(Debug, PartialEq)]
pub enum Frame {
    Subscribed(u64),
    Notification(LogNotification),
    RpcError(String),
    Other,
}

/// Parse one JSON-RPC text frame from the Solana pubsub endpoint.
pub fn parse_frame(text: &str) -> Result<Frame, String> {
    let v: Value = serde_json::from_str(text).map_err(|e| format!("invalid JSON frame: {e}"))?;
    if let Some(err) = v.get("error") {
        return Ok(Frame::RpcError(err.to_string()));
    }
    if v.get("id").is_some() {
        if let Some(id) = v.get("result").and_then(Value::as_u64) {
            return Ok(Frame::Subscribed(id));
        }
    }
    if v.get("method").and_then(Value::as_str) != Some("logsNotification") {
        return Ok(Frame::Other);
    }
    let result = &v["params"]["result"];
    let slot = result["context"]["slot"].as_u64().ok_or("logsNotification without slot")?;
    let value = &result["value"];
    let signature = value["signature"].as_str().ok_or("logsNotification without signature")?.to_string();
    let logs = value["logs"]
        .as_array()
        .ok_or("logsNotification without logs")?
        .iter()
        .map(|l| l.as_str().map(str::to_owned).ok_or("non-string log line"))
        .collect::<Result<Vec<_>, _>>()?;
    let failed = !value["err"].is_null();
    Ok(Frame::Notification(LogNotification { signature, slot, logs, failed, source: EventSource::Live }))
}

async fn status(tx: &mpsc::Sender<IngestMsg>, state: ConnectionState, detail: String) -> bool {
    tx.send(IngestMsg::Connection { state, detail }).await.is_ok()
}

pub async fn run(mut src: LiveSource, tx: mpsc::Sender<IngestMsg>) {
    loop {
        if !status(&tx, ConnectionState::Connecting, format!("connecting (attempt {})", src.backoff.attempt() + 1)).await {
            return;
        }
        let started = Instant::now();
        let (end, received) = session(&src, &tx).await;
        let reason = match end {
            SessionEnd::Shutdown => return,
            SessionEnd::Disconnected(r) => redact(&r),
        };
        // A session that delivered data or stayed up a while counts as healthy.
        if received > 0 || started.elapsed() > Duration::from_secs(30) {
            src.backoff.reset();
        }
        let delay = src.backoff.next_delay_jittered();
        tracing::warn!(%reason, ?delay, "live source disconnected; reconnecting");
        if !status(&tx, ConnectionState::Disconnected, format!("{reason}; retrying in {}ms", delay.as_millis())).await {
            return;
        }
        tokio::time::sleep(delay).await;
    }
}

/// One connection lifetime. Returns why it ended and how many notifications it forwarded.
async fn session(src: &LiveSource, tx: &mpsc::Sender<IngestMsg>) -> (SessionEnd, u64) {
    let mut received = 0u64;
    let ws = match tokio::time::timeout(Duration::from_secs(10), tokio_tungstenite::connect_async(src.url.as_str())).await {
        Err(_) => return (SessionEnd::Disconnected("connect timeout".into()), 0),
        Ok(Err(e)) => return (SessionEnd::Disconnected(format!("connect failed: {e}")), 0),
        Ok(Ok((ws, _))) => ws,
    };
    let (mut write, mut read) = ws.split();
    if let Err(e) = write.send(Message::text(subscribe_request(&src.commitment))).await {
        return (SessionEnd::Disconnected(format!("subscribe send failed: {e}")), 0);
    }
    let mut ping = tokio::time::interval(src.ping_every);
    ping.tick().await; // first tick is immediate

    loop {
        tokio::select! {
            frame = tokio::time::timeout(src.stale_after, read.next()) => {
                let msg = match frame {
                    Err(_) => return (SessionEnd::Disconnected(format!("no frames for {}s (stale)", src.stale_after.as_secs())), received),
                    Ok(None) => return (SessionEnd::Disconnected("stream ended".into()), received),
                    Ok(Some(Err(e))) => return (SessionEnd::Disconnected(format!("read error: {e}")), received),
                    Ok(Some(Ok(m))) => m,
                };
                match msg {
                    Message::Text(t) => match parse_frame(t.as_str()) {
                        Ok(Frame::Subscribed(id)) => {
                            if !status(tx, ConnectionState::Connected, format!("logsSubscribe active (subscription {id})")).await {
                                return (SessionEnd::Shutdown, received);
                            }
                        }
                        Ok(Frame::Notification(n)) => {
                            received += 1;
                            if tx.send(IngestMsg::Notification(n)).await.is_err() {
                                return (SessionEnd::Shutdown, received);
                            }
                        }
                        Ok(Frame::RpcError(e)) => return (SessionEnd::Disconnected(format!("RPC error: {e}")), received),
                        Ok(Frame::Other) => {}
                        Err(e) => tracing::warn!(error = %e, "unparseable frame skipped"),
                    },
                    Message::Ping(p) => {
                        if let Err(e) = write.send(Message::Pong(p)).await {
                            return (SessionEnd::Disconnected(format!("pong failed: {e}")), received);
                        }
                    }
                    Message::Close(c) => return (SessionEnd::Disconnected(format!("closed by server: {c:?}")), received),
                    _ => {}
                }
            }
            _ = ping.tick() => {
                if let Err(e) = write.send(Message::Ping(Default::default())).await {
                    return (SessionEnd::Disconnected(format!("ping failed: {e}")), received);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redacts_api_keys() {
        assert_eq!(redact("GET wss://h/?api-key=abc123&x=1 failed"), "GET wss://h/?api-key=***&x=1 failed");
        assert_eq!(redact("no secrets"), "no secrets");
    }

    #[test]
    fn parses_subscription_ack_and_error() {
        assert_eq!(parse_frame(r#"{"jsonrpc":"2.0","result":42,"id":1}"#).unwrap(), Frame::Subscribed(42));
        assert!(matches!(parse_frame(r#"{"jsonrpc":"2.0","error":{"code":-32602},"id":1}"#).unwrap(), Frame::RpcError(_)));
        assert!(parse_frame("not json").is_err());
    }

    #[test]
    fn parses_logs_notification() {
        let f = r#"{"jsonrpc":"2.0","method":"logsNotification","params":{"result":{"context":{"slot":5},
            "value":{"signature":"sig1","err":null,"logs":["a","b"]}},"subscription":42}}"#;
        let Frame::Notification(n) = parse_frame(f).unwrap() else { panic!() };
        assert_eq!((n.signature.as_str(), n.slot, n.logs.len(), n.failed), ("sig1", 5, 2, false));
        let failed = f.replace(r#""err":null"#, r#""err":{"InstructionError":[0,"Custom"]}"#);
        let Frame::Notification(n) = parse_frame(&failed).unwrap() else { panic!() };
        assert!(n.failed);
    }

    #[test]
    fn subscribe_request_targets_pump_program() {
        let v: Value = serde_json::from_str(&subscribe_request("confirmed")).unwrap();
        assert_eq!(v["method"], "logsSubscribe");
        assert_eq!(v["params"][0]["mentions"][0], PUMP_PROGRAM_ID.to_string());
    }
}
