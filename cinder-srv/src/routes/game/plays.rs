use axum::{
    Json,
    extract::{Path, Query, State},
    http::StatusCode,
};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use uuid::Uuid;

use crate::auth::AuthPlayer;
use crate::game_manager;
use crate::routes::AppState;

use super::account::{ListPacksQuery, display_locale};
use super::{internal, now_unix_secs};

#[derive(Serialize)]
pub struct PlayInfo {
    pub play_id: String,
    pub pack_id: String,
    pub created_at: String,
    pub updated_at: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub intro_text: String,
    #[serde(default)]
    pub intro_lines: Vec<cinder_core::engine::narrative::NarrativeLine>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub intro_paced: bool,
    #[serde(default)]
    pub day_number: u32,
    #[serde(default)]
    pub current_room_name: String,
}

#[derive(Deserialize)]
pub struct CreatePlayRequest {
    pub pack_id: String,
    /// Optional explicit locale for this play. When absent, the player's
    /// account preference is used, then the pack's own default language.
    #[serde(default)]
    pub locale: Option<String>,
}

pub async fn create_play(
    State(state): State<Arc<AppState>>,
    auth: AuthPlayer,
    Json(req): Json<CreatePlayRequest>,
) -> Result<Json<PlayInfo>, (StatusCode, String)> {
    let player_uuid = Uuid::parse_str(&auth.id).map_err(internal)?;
    let existing = sqlx::query_scalar::<_, Uuid>(
        "SELECT id FROM game_plays WHERE player_id = $1 AND pack_id = $2 LIMIT 1",
    )
    .bind(player_uuid)
    .bind(&req.pack_id)
    .fetch_optional(&*state.pool)
    .await
    .map_err(internal)?;

    if existing.is_some() {
        return Err((
            StatusCode::CONFLICT,
            "A running chronicle already exists for this tale. Delete it before beginning a new one.".to_string(),
        ));
    }

    let (play_id, title, intro_text, intro_lines, intro_paced) =
        game_manager::create_play(&state.pool, &auth.id, &req.pack_id, req.locale.as_deref())
            .await
            .map_err(internal)?;

    Ok(Json(PlayInfo {
        play_id,
        pack_id: req.pack_id,
        created_at: now_unix_secs(),
        updated_at: now_unix_secs(),
        day_number: 1,
        current_room_name: String::new(),
        title,
        intro_text,
        intro_lines,
        intro_paced,
    }))
}

pub async fn list_plays(
    State(state): State<Arc<AppState>>,
    auth: AuthPlayer,
    Query(query): Query<ListPacksQuery>,
) -> Result<Json<Vec<PlayInfo>>, (StatusCode, String)> {
    let locale = display_locale(&state, &auth, query.locale).await;
    let rows = sqlx::query_as::<_, (String, String, i64, i64, Option<String>, Option<i64>)>(
        "SELECT id::text, pack_id, EXTRACT(EPOCH FROM created_at)::bigint, EXTRACT(EPOCH FROM updated_at)::bigint, \
         state_json->>'current_room_id', (state_json->>'current_time_minutes')::bigint \
         FROM game_plays WHERE player_id = $1 ORDER BY updated_at DESC",
    )
    .bind(Uuid::parse_str(&auth.id).map_err(internal)?)
    .fetch_all(&*state.pool)
    .await
    .map_err(internal)?;

    let mut room_titles: std::collections::HashMap<
        String,
        std::collections::HashMap<String, String>,
    > = std::collections::HashMap::new();

    Ok(Json(
        rows.into_iter()
            .map(
                |(id, pack_id, created_at, updated_at, room_id, time_minutes)| {
                    let day_number = time_minutes
                        .map(|minutes| (minutes as u32 / (24 * 60)) + 1)
                        .unwrap_or(0);
                    let current_room_name = room_id
                        .map(|room_id| {
                            let titles = room_titles.entry(pack_id.clone()).or_insert_with(|| {
                                cinder_core::content::loader::load_named_pack(
                                    &pack_id,
                                    locale.as_deref(),
                                )
                                .map(|pack| {
                                    pack.rooms
                                        .into_iter()
                                        .map(|room| (room.id, room.title))
                                        .collect()
                                })
                                .unwrap_or_default()
                            });
                            let lookup_id = if room_id == "watchtower_front" {
                                "exterior_gate"
                            } else {
                                &room_id
                            };
                            titles.get(lookup_id).cloned().unwrap_or(room_id)
                        })
                        .unwrap_or_default();
                    PlayInfo {
                        play_id: id,
                        pack_id,
                        created_at: created_at.to_string(),
                        updated_at: updated_at.to_string(),
                        title: String::new(),
                        intro_text: String::new(),
                        intro_lines: Vec::new(),
                        intro_paced: false,
                        day_number,
                        current_room_name,
                    }
                },
            )
            .collect(),
    ))
}

#[derive(Deserialize)]
pub struct CommandRequest {
    pub input: String,
    /// Readable text to record in the transcript instead of `input`, for
    /// commands issued by UI controls (e.g. `attack golem-pale-se`).
    #[serde(default)]
    pub display: Option<String>,
}

pub async fn run_command(
    State(state): State<Arc<AppState>>,
    auth: AuthPlayer,
    Path(play_id): Path<String>,
    Json(req): Json<CommandRequest>,
) -> Result<Json<game_manager::CommandResponse>, (StatusCode, String)> {
    let resp = game_manager::run_command(
        &state.pool,
        &play_id,
        &auth.id,
        &req.input,
        req.display.as_deref(),
    )
    .await
    .map_err(internal)?;
    Ok(Json(resp))
}

pub async fn run_tick(
    State(state): State<Arc<AppState>>,
    auth: AuthPlayer,
    Path(play_id): Path<String>,
) -> Result<Json<game_manager::CommandResponse>, (StatusCode, String)> {
    let resp = game_manager::run_realtime_tick(&state.pool, &play_id, &auth.id)
        .await
        .map_err(internal)?;
    Ok(Json(resp))
}

pub async fn generate_floor_handler(
    State(state): State<Arc<AppState>>,
    auth: AuthPlayer,
    Path(play_id): Path<String>,
) -> Result<Json<game_manager::CommandResponse>, (StatusCode, String)> {
    let resp = game_manager::generate_floor(&state.pool, &play_id, &auth.id)
        .await
        .map_err(internal)?;
    Ok(Json(resp))
}

pub async fn cancel_transition_handler(
    State(state): State<Arc<AppState>>,
    auth: AuthPlayer,
    Path(play_id): Path<String>,
) -> Result<Json<game_manager::CommandResponse>, (StatusCode, String)> {
    let resp = game_manager::cancel_floor_generation(&state.pool, &play_id, &auth.id)
        .await
        .map_err(internal)?;
    Ok(Json(resp))
}

pub async fn transcript_handler(
    State(state): State<Arc<AppState>>,
    auth: AuthPlayer,
    Path(play_id): Path<String>,
) -> Result<Json<Vec<cinder_core::engine::narrative::NarrativeLine>>, (StatusCode, String)> {
    let lines = game_manager::get_transcript(&state.pool, &play_id, &auth.id)
        .await
        .map_err(internal)?;
    Ok(Json(lines))
}

pub async fn play_ui(
    State(state): State<Arc<AppState>>,
    auth: AuthPlayer,
    Path(play_id): Path<String>,
) -> Result<Json<game_manager::UiSnapshot>, (StatusCode, String)> {
    let snapshot = game_manager::get_play_ui(&state.pool, &play_id, &auth.id)
        .await
        .map_err(internal)?;
    Ok(Json(snapshot))
}

#[derive(Deserialize)]
pub struct LocaleRequest {
    pub locale: String,
}

pub async fn set_locale_handler(
    State(state): State<Arc<AppState>>,
    auth: AuthPlayer,
    Path(play_id): Path<String>,
    Json(req): Json<LocaleRequest>,
) -> Result<Json<game_manager::CommandResponse>, (StatusCode, String)> {
    let response = game_manager::set_locale(&state.pool, &play_id, &auth.id, &req.locale)
        .await
        .map_err(internal)?;
    Ok(Json(response))
}

pub async fn delete_play_handler(
    State(state): State<Arc<AppState>>,
    auth: AuthPlayer,
    Path(play_id): Path<String>,
) -> Result<Json<()>, (StatusCode, String)> {
    let play_id = Uuid::parse_str(&play_id).map_err(internal)?;
    let player_id = Uuid::parse_str(&auth.id).map_err(internal)?;
    sqlx::query("DELETE FROM game_plays WHERE id = $1 AND player_id = $2")
        .bind(play_id)
        .bind(player_id)
        .execute(&*state.pool)
        .await
        .map_err(internal)?;
    Ok(Json(()))
}
