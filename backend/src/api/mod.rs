//! HTTP + WebSocket API (read-only in the MVP).

use axum::{
    Json, Router,
    extract::{
        Path, Query, State,
        ws::{Message, WebSocket, WebSocketUpgrade},
    },
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::get,
};
use serde::Deserialize;
use serde_json::json;
use solana_pubkey::Pubkey;
use tokio::sync::broadcast::error::RecvError;
use tower_http::trace::TraceLayer;

use crate::domain::{TokenView, WsMessage};
use crate::protocol::constants::LAMPORTS_PER_SOL;
use crate::state::AppState;
use crate::storage;

pub fn router(state: AppState) -> Router {
    Router::new()
        .route("/health", get(health))
        .route("/api/tokens", get(list_tokens))
        .route("/api/tokens/{mint}", get(get_token))
        .route("/api/positions", get(positions))
        .route("/api/trades", get(trades))
        .route("/api/statistics", get(statistics))
        .route("/api/settings", get(settings))
        .route("/api/engine/status", get(engine_status))
        .route("/api/engine/events", get(engine_events))
        .route("/ws", get(ws_handler))
        .layer(TraceLayer::new_for_http())
        .with_state(state)
}

#[derive(Debug)]
pub enum ApiError {
    BadRequest(String),
    NotFound(String),
    Internal,
}

impl From<sqlx::Error> for ApiError {
    fn from(e: sqlx::Error) -> Self {
        tracing::error!(error = %e, "database error in API handler");
        Self::Internal
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let (status, msg) = match self {
            Self::BadRequest(m) => (StatusCode::BAD_REQUEST, m),
            Self::NotFound(m) => (StatusCode::NOT_FOUND, m),
            Self::Internal => (StatusCode::INTERNAL_SERVER_ERROR, "internal error".to_string()),
        };
        (status, Json(json!({ "error": msg }))).into_response()
    }
}

type ApiResult<T> = Result<Json<T>, ApiError>;

#[derive(Debug, Deserialize)]
pub struct ListQuery {
    limit: Option<i64>,
    verdict: Option<String>,
    level: Option<String>,
}

fn limit(q: &ListQuery) -> i64 {
    q.limit.unwrap_or(100).clamp(1, 500)
}

async fn health(State(s): State<AppState>) -> Response {
    let db_ok = storage::ping(&s.pool).await.is_ok();
    let body = json!({
        "status": if db_ok { "ok" } else { "degraded" },
        "database": if db_ok { "up" } else { "down" },
        "ingestion": s.engine.connection(),
        "mode": s.engine.mode,
        "provider": s.engine.provider,
        "version": env!("CARGO_PKG_VERSION"),
        "paper_trading_only": true,
        "live_trading_enabled": false,
    });
    let code = if db_ok { StatusCode::OK } else { StatusCode::SERVICE_UNAVAILABLE };
    (code, Json(body)).into_response()
}

async fn list_tokens(State(s): State<AppState>, Query(q): Query<ListQuery>) -> ApiResult<Vec<TokenView>> {
    if let Some(v) = q.verdict.as_deref() {
        if !matches!(v, "reject" | "insufficient_data" | "eligible") {
            return Err(ApiError::BadRequest(format!("unknown verdict {v:?}")));
        }
    }
    let rows = storage::list_tokens(&s.pool, limit(&q), q.verdict.as_deref()).await?;
    Ok(Json(rows.into_iter().map(TokenView::from).collect()))
}

async fn get_token(State(s): State<AppState>, Path(mint): Path<String>) -> ApiResult<serde_json::Value> {
    mint.parse::<Pubkey>().map_err(|_| ApiError::BadRequest("mint is not a valid base58 public key".into()))?;
    let row = storage::get_token(&s.pool, &mint).await?.ok_or_else(|| ApiError::NotFound(format!("token {mint} not found")))?;
    let (risk, events) = tokio::try_join!(storage::latest_risk(&s.pool, &mint), storage::token_events(&s.pool, &mint, 200))?;
    Ok(Json(json!({ "token": TokenView::from(row), "risk": risk, "events": events })))
}

async fn positions(State(s): State<AppState>, Query(q): Query<ListQuery>) -> ApiResult<serde_json::Value> {
    Ok(Json(json!(storage::list_positions(&s.pool, limit(&q)).await?)))
}

async fn trades(State(s): State<AppState>, Query(q): Query<ListQuery>) -> ApiResult<serde_json::Value> {
    Ok(Json(json!(storage::list_trades(&s.pool, limit(&q)).await?)))
}

async fn statistics(State(s): State<AppState>) -> ApiResult<serde_json::Value> {
    let st = storage::statistics(&s.pool).await?;
    let sol = |l: i64| l as f64 / LAMPORTS_PER_SOL as f64;
    let balance = s.config.simulation.starting_balance_sol + sol(st.realized_pnl_lamports) - sol(st.open_cost_basis_lamports);
    Ok(Json(json!({
        "simulated": true,
        "tokens": {
            "detected": st.tokens_detected,
            "last_hour": st.tokens_last_hour,
            "rejected": st.tokens_rejected,
            "insufficient_data": st.tokens_insufficient_data,
            "eligible": st.tokens_eligible,
            "unassessed": st.tokens_unassessed,
        },
        "paper": {
            "starting_balance_sol": s.config.simulation.starting_balance_sol,
            "balance_sol": balance,
            "active_positions": st.active_positions,
            "closed_positions": st.closed_positions,
            "realized_pnl_sol": sol(st.realized_pnl_lamports),
            // Not computed until positions carry live prices (Phase 4); 0 only when nothing is open.
            "unrealized_pnl_sol": if st.active_positions == 0 { Some(0.0) } else { None },
            "trades_total": st.trades_total,
            "trades_failed": st.trades_failed,
            "fees_paid_sol": sol(st.fees_paid_lamports),
        },
    })))
}

async fn settings(State(s): State<AppState>) -> Json<serde_json::Value> {
    Json(s.config.public_view())
}

async fn engine_status(State(s): State<AppState>) -> Json<serde_json::Value> {
    Json(json!(s.engine.snapshot()))
}

async fn engine_events(State(s): State<AppState>, Query(q): Query<ListQuery>) -> ApiResult<serde_json::Value> {
    if let Some(l) = q.level.as_deref() {
        if !matches!(l, "debug" | "info" | "warn" | "error") {
            return Err(ApiError::BadRequest(format!("unknown level {l:?}")));
        }
    }
    Ok(Json(json!(storage::list_engine_events(&s.pool, limit(&q), q.level.as_deref()).await?)))
}

async fn ws_handler(State(s): State<AppState>, ws: WebSocketUpgrade) -> Response {
    ws.on_upgrade(move |socket| ws_session(socket, s))
}

async fn send_json(socket: &mut WebSocket, msg: &WsMessage) -> bool {
    match serde_json::to_string(msg) {
        Ok(text) => socket.send(Message::text(text)).await.is_ok(),
        Err(e) => {
            tracing::error!(error = %e, "failed to serialize ws message");
            true
        }
    }
}

async fn ws_session(mut socket: WebSocket, s: AppState) {
    let mut rx = s.events.subscribe();
    if !send_json(&mut socket, &WsMessage::EngineStatus(s.engine.snapshot())).await {
        return;
    }
    loop {
        tokio::select! {
            msg = rx.recv() => {
                let out = match msg {
                    Ok(m) => m,
                    Err(RecvError::Lagged(missed)) => WsMessage::Resync { missed },
                    Err(RecvError::Closed) => return,
                };
                if !send_json(&mut socket, &out).await {
                    return;
                }
            }
            incoming = socket.recv() => match incoming {
                None | Some(Err(_)) | Some(Ok(Message::Close(_))) => return,
                Some(Ok(_)) => {} // dashboard is read-only; ignore client messages
            }
        }
    }
}
