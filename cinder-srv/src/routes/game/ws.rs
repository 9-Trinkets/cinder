use axum::{
    extract::{Path, Query, State, ws::WebSocketUpgrade},
    http::StatusCode,
    response::IntoResponse,
};
use serde::Deserialize;
use std::sync::Arc;
use uuid::Uuid;

use crate::auth::validate_token;
use crate::game_manager;
use crate::routes::AppState;

use super::internal;

#[derive(Deserialize)]
pub struct WsQuery {
    pub token: String,
    pub tick_ms: Option<u64>,
}

pub async fn ws_tick_handler(
    State(state): State<Arc<AppState>>,
    Path(play_id): Path<String>,
    Query(query): Query<WsQuery>,
    ws: WebSocketUpgrade,
) -> Result<impl IntoResponse, (StatusCode, String)> {
    let claims =
        validate_token(&query.token, state.config.jwt_secret.as_bytes()).map_err(|_| {
            (
                StatusCode::UNAUTHORIZED,
                "invalid or expired token".to_string(),
            )
        })?;

    let play_id = Uuid::parse_str(&play_id).map_err(internal)?;
    let player_id = Uuid::parse_str(&claims.sub).map_err(internal)?;

    let pool = state.pool.clone();
    let play_id_str = play_id.to_string();
    let player_id_str = player_id.to_string();
    let tick_ms = query.tick_ms.unwrap_or(2000);

    Ok(ws.on_upgrade(move |socket| handle_ws(socket, pool, play_id_str, player_id_str, tick_ms)))
}

async fn handle_ws(
    socket: axum::extract::ws::WebSocket,
    pool: crate::db::DbPool,
    play_id: String,
    player_id: String,
    tick_ms: u64,
) {
    use axum::extract::ws::Message;
    use futures_util::{SinkExt, StreamExt};

    let (mut ws_sender, mut ws_receiver) = socket.split();
    let (out_tx, mut out_rx) = tokio::sync::mpsc::unbounded_channel::<Message>();

    let writer_handle = tokio::spawn(async move {
        while let Some(msg) = out_rx.recv().await {
            if ws_sender.send(msg).await.is_err() {
                break;
            }
        }
    });

    let tick_duration = std::time::Duration::from_millis(tick_ms);
    let mut interval =
        tokio::time::interval_at(tokio::time::Instant::now() + tick_duration, tick_duration);
    interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);

    loop {
        tokio::select! {
            _ = interval.tick() => {
                let status_tx = out_tx.clone();
                let on_speaker = move |actor_name: &str| {
                    let _ = status_tx.send(Message::Text(serde_json::json!({
                        "type": "tick_status",
                        "status": "generating",
                        "actor_name": actor_name
                    }).to_string().into()));
                };

                match game_manager::run_realtime_tick_with_status(&pool, &play_id, &player_id, on_speaker).await {
                    Ok(resp) => {
                        let _ = out_tx.send(Message::Text(serde_json::json!({
                            "type": "tick_status",
                            "status": "idle"
                        }).to_string().into()));

                        if resp.lines.is_empty()
                            && resp.movie.is_none()
                            && !resp.game_over
                            && resp.ui_snapshot.is_none()
                        {
                            continue;
                        }
                        match serde_json::to_string(&resp) {
                            Ok(json) => {
                                if out_tx.send(Message::Text(json.into())).is_err() {
                                    break;
                                }
                            }
                            Err(_) => break,
                        }
                    }
                    Err(e) => {
                        tracing::error!("ws tick error: {e}");
                        let _ = out_tx.send(Message::Text(serde_json::json!({
                            "type": "tick_status",
                            "status": "idle"
                        }).to_string().into()));
                        break;
                    }
                }
            }
            msg = ws_receiver.next() => {
                match msg {
                    Some(Ok(Message::Close(_))) | None => break,
                    _ => {}
                }
            }
        }
    }

    writer_handle.abort();
}
