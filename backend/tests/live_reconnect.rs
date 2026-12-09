//! Live source against a local mock Solana pubsub server: subscribe, forward
//! notifications, survive a dropped connection and resubscribe.
use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use sniper::domain::ConnectionState;
use sniper::ingestion::{IngestMsg, backoff::Backoff, live};
use tokio::sync::mpsc;
use tokio_tungstenite::tungstenite::Message;

fn notification(sig: &str, slot: u64) -> String {
    serde_json::json!({"jsonrpc":"2.0","method":"logsNotification","params":{"result":{"context":{"slot":slot},
        "value":{"signature":sig,"err":null,"logs":["Program log: hi"]}},"subscription":7}}).to_string()
}

#[tokio::test]
async fn reconnects_and_resubscribes_after_drop() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let (sub_tx, mut sub_rx) = mpsc::unbounded_channel::<String>();
    tokio::spawn(async move {
        for conn in 0..2u64 {
            let (tcp, _) = listener.accept().await.unwrap();
            let mut ws = tokio_tungstenite::accept_async(tcp).await.unwrap();
            let req = ws.next().await.unwrap().unwrap().into_text().unwrap().to_string();
            sub_tx.send(req).unwrap();
            ws.send(Message::text(r#"{"jsonrpc":"2.0","result":7,"id":1}"#)).await.unwrap();
            ws.send(Message::text(notification(&format!("sig{conn}"), 100 + conn))).await.unwrap();
            if conn == 0 {
                drop(ws); // abrupt drop, no close frame
            } else {
                tokio::time::sleep(Duration::from_secs(30)).await;
            }
        }
    });

    let (tx, mut rx) = mpsc::channel(64);
    let mut src = live::LiveSource::new(format!("ws://{addr}"), "confirmed".into());
    src.backoff = Backoff::new(Duration::from_millis(20), Duration::from_millis(100));
    let handle = tokio::spawn(live::run(src, tx));

    let mut sigs = Vec::new();
    let mut states = Vec::new();
    let deadline = tokio::time::Instant::now() + Duration::from_secs(10);
    while sigs.len() < 2 {
        match tokio::time::timeout_at(deadline, rx.recv()).await.expect("timed out").unwrap() {
            IngestMsg::Notification(n) => sigs.push(n.signature),
            IngestMsg::Connection { state, .. } => states.push(state),
        }
    }
    handle.abort();
    assert_eq!(sigs, ["sig0", "sig1"]);
    assert!(states.contains(&ConnectionState::Disconnected), "{states:?}");
    assert_eq!(states.iter().filter(|s| **s == ConnectionState::Connected).count(), 2, "{states:?}");
    for _ in 0..2 {
        let req: serde_json::Value = serde_json::from_str(&sub_rx.recv().await.unwrap()).unwrap();
        assert_eq!(req["method"], "logsSubscribe");
    }
}

#[tokio::test]
async fn backs_off_when_endpoint_is_down() {
    // Nothing listens on this port: every attempt fails fast and is reported.
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    drop(listener);
    let (tx, mut rx) = mpsc::channel(64);
    let mut src = live::LiveSource::new(format!("ws://{addr}"), "confirmed".into());
    src.backoff = Backoff::new(Duration::from_millis(10), Duration::from_millis(40));
    let handle = tokio::spawn(live::run(src, tx));
    let mut disconnects = 0;
    while disconnects < 3 {
        if let IngestMsg::Connection { state: ConnectionState::Disconnected, detail } =
            tokio::time::timeout(Duration::from_secs(5), rx.recv()).await.unwrap().unwrap()
        {
            assert!(detail.contains("connect failed"), "{detail}");
            disconnects += 1;
        }
    }
    handle.abort();
}
