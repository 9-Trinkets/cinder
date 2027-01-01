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
    #[serde(default)]
    pub operation_id: Option<Uuid>,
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

    let (play_id, title, intro_text, intro_lines, intro_paced) = game_manager::create_play(
        &state.pool,
        &auth.id,
        &req.pack_id,
        req.locale.as_deref(),
        req.operation_id,
    )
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
    let rows = sqlx::query_as::<
        _,
        (
            String,
            String,
            i64,
            i64,
            Option<String>,
            Option<i64>,
            Option<String>,
        ),
    >(
        "SELECT id::text, pack_id, EXTRACT(EPOCH FROM created_at)::bigint, EXTRACT(EPOCH FROM updated_at)::bigint, \
         state_json->>'current_room_id', (state_json->>'current_time_minutes')::bigint, \
         (state_json->'generated_world')::text \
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
                |(
                    id,
                    pack_id,
                    created_at,
                    updated_at,
                    room_id,
                    time_minutes,
                    generated_world_json,
                )| {
                    let day_number = time_minutes
                        .map(|minutes| (minutes as u32 / (24 * 60)) + 1)
                        .unwrap_or(0);
                    let current_room_name = room_id
                        .map(|room_id| {
                            let titles = room_titles.entry(pack_id.clone()).or_insert_with(|| {
                                match cinder_core::content::loader::load_pack_room_titles_for_locale(
                                    &pack_id,
                                    locale.as_deref(),
                                ) {
                                    Ok(titles) => titles,
                                    Err(err) => {
                                        tracing::warn!(
                                            pack_id = %pack_id,
                                            locale = ?locale,
                                            error = %err,
                                            "failed to load room titles for play listing"
                                        );
                                        std::collections::HashMap::new()
                                    }
                                }
                            });
                            resolve_play_room_name(
                                titles,
                                generated_world_json.as_deref(),
                                &room_id,
                            )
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

fn resolve_play_room_name(
    pack_titles: &std::collections::HashMap<String, String>,
    generated_world_json: Option<&str>,
    room_id: &str,
) -> String {
    if let Some(title) = pack_titles.get(room_id) {
        return title.clone();
    }
    if let Some(title) = resolve_generated_room_title(generated_world_json, room_id) {
        return title;
    }
    room_id.to_string()
}

fn resolve_generated_room_title(
    generated_world_json: Option<&str>,
    room_id: &str,
) -> Option<String> {
    let raw = generated_world_json?;
    let world: cinder_core::engine::dungeon::GeneratedWorld = serde_json::from_str(raw).ok()?;
    world.floors.values().find_map(|floor| {
        floor
            .rooms
            .iter()
            .find(|room| room.id == room_id && !room.title.trim().is_empty())
            .map(|room| room.title.clone())
    })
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

#[derive(Deserialize)]
pub struct GenerationQuery {
    operation_id: Option<Uuid>,
}

pub async fn generate_floor_handler(
    State(state): State<Arc<AppState>>,
    auth: AuthPlayer,
    Path(play_id): Path<String>,
    Query(query): Query<GenerationQuery>,
) -> Result<Json<game_manager::CommandResponse>, (StatusCode, String)> {
    let resp = game_manager::generate_floor(&state.pool, &play_id, &auth.id, query.operation_id)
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

#[cfg(test)]
mod tests {
    use super::resolve_play_room_name;
    use cinder_core::content::types::{MapDefinition, RoomDefinition};
    use cinder_core::engine::dungeon::{GeneratedFloor, GeneratedWorld};
    use std::collections::HashMap;

    #[test]
    fn resolves_static_and_generated_dungeon_room_titles() {
        let pack_titles = HashMap::from([("guild_hall".to_string(), "Guild Hall".to_string())]);
        let mut world = GeneratedWorld::default();
        world.floors.insert(
            2,
            GeneratedFloor {
                floor_number: 2,
                title: "Sunken Observatory".to_string(),
                biome: "flooded ruin".to_string(),
                summary: "Starlight reflects off dark water.".to_string(),
                entrance_room_id: "floor_2_entrance".to_string(),
                guardian_room_id: "floor_2_guardian".to_string(),
                guardian_actor_id: None,
                respawnable_actor_ids: Vec::new(),
                spring_feature_keys: Vec::new(),
                map: MapDefinition::default(),
                rooms: vec![RoomDefinition {
                    id: "floor_2_encounter_3".to_string(),
                    title: "Hall of Echoing Prisms".to_string(),
                    ..Default::default()
                }],
                actors: Vec::new(),
                items: Vec::new(),
                doctrine_name: String::new(),
                tactical_motifs: Vec::new(),
                parties: Vec::new(),
                movement_actors: std::collections::BTreeMap::new(),
                waves: Vec::new(),
                hooks: std::collections::BTreeMap::new(),
            },
        );
        let raw_world = serde_json::to_string(&world).expect("serialize generated world");

        assert_eq!(
            resolve_play_room_name(&pack_titles, Some(&raw_world), "guild_hall"),
            "Guild Hall"
        );
        assert_eq!(
            resolve_play_room_name(&pack_titles, Some(&raw_world), "floor_2_encounter_3"),
            "Hall of Echoing Prisms"
        );
        assert_eq!(
            resolve_play_room_name(&pack_titles, None, "floor_2_encounter_3"),
            "floor_2_encounter_3"
        );
    }

    #[test]
    fn loads_lyra_surface_room_titles_for_supported_and_fallback_locales() {
        for locale in [Some("en"), Some("zh-TW"), None] {
            let titles =
                cinder_core::content::loader::load_pack_room_titles_for_locale("lyra", locale)
                    .expect("load lyra room titles");
            assert_eq!(
                resolve_play_room_name(&titles, None, "guild_hall"),
                "Adventurers' Guild Hall"
            );
            assert_eq!(
                resolve_play_room_name(&titles, None, "dungeon_gate"),
                "The Descent Gate"
            );
        }
        // Also verify full pack load succeeds even with fallback locale.
        cinder_core::content::loader::load_named_pack("lyra", Some("zh-TW"))
            .expect("load lyra pack with fallback locale");
    }
}
