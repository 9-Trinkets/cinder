mod snapshot;

use std::sync::Arc;

use axum::{
    Json, Router,
    extract::{Path, Query, State},
    http::StatusCode,
    routing::get,
};
use cinder_core::content::loader;
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, PgPool};
use uuid::Uuid;

use super::{ApiError, AppState, PAGE_SIZE, Page, PageQuery, database_error};
use crate::auth::{AuthPlayer, RequireAdmin, RequirePlayInspector};
use snapshot::{SavedSection, SavedState};

pub(super) fn routes() -> Router<Arc<AppState>> {
    Router::new()
        .route("/api/admin/users/{owner}/plays/{play}", get(overview))
        .route(
            "/api/admin/users/{owner}/plays/{play}/{section}",
            get(section),
        )
}

#[derive(FromRow, Serialize)]
struct Overview {
    username: String,
    pack_id: String,
    locale: String,
    last_saved_at: i64,
}

#[derive(FromRow)]
struct OverviewRow {
    #[sqlx(flatten)]
    play: Overview,
    has_campaign: bool,
}

#[derive(Serialize)]
struct InspectorOverview {
    play: Overview,
    campaign_applicable: bool,
    can_inspect: bool,
}

async fn overview(
    _: RequireAdmin,
    auth: AuthPlayer,
    State(state): State<Arc<AppState>>,
    Path((owner, play)): Path<(Uuid, Uuid)>,
) -> Result<Json<InspectorOverview>, ApiError> {
    let row = sqlx::query_as::<_, OverviewRow>(
        "SELECT p.username::text AS username, g.pack_id, g.locale,
                EXTRACT(EPOCH FROM g.updated_at)::bigint AS last_saved_at,
                COALESCE(jsonb_typeof(g.state_json #> '{generated_world,campaign}') = 'object', false)
                    AS has_campaign
         FROM game_plays g JOIN players p ON p.id = g.player_id
         WHERE g.player_id = $1 AND g.id = $2",
    )
    .bind(owner)
    .bind(play)
    .fetch_optional(&*state.pool)
    .await
    .map_err(database_error)?
    .ok_or(PLAY_NOT_FOUND)?;
    let pack_id = row.play.pack_id.clone();
    let campaign_applicable = row.has_campaign
        || tokio::task::spawn_blocking(move || {
            loader::available_packs().contains(&pack_id)
                && loader::load_pack_settings_for_locale(&pack_id, None)
                    .ok()
                    .and_then(|settings| settings.dungeon)
                    .is_some_and(|settings| settings.generates_campaign())
        })
        .await
        .map_err(inspector_error)?;
    Ok(Json(InspectorOverview {
        play: row.play,
        campaign_applicable,
        can_inspect: auth.can_inspect_plays,
    }))
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Section {
    Transcript,
    Quests,
    Campaign,
    World,
}

impl Section {
    const fn as_str(self) -> &'static str {
        match self {
            Self::Transcript => "transcript",
            Self::Quests => "quests",
            Self::Campaign => "campaign",
            Self::World => "world",
        }
    }
}

#[derive(Serialize, FromRow)]
struct TranscriptLine {
    turn_number: i32,
    role: String,
    text: String,
    speaker: Option<String>,
    target: Option<String>,
}

#[derive(Serialize)]
#[serde(untagged)]
enum SectionData {
    Transcript(Page<TranscriptLine>),
    Saved(SavedSection),
}

async fn section(
    RequirePlayInspector(inspector): RequirePlayInspector,
    State(state): State<Arc<AppState>>,
    Path((owner, play, section)): Path<(Uuid, Uuid, Section)>,
    Query(query): Query<PageQuery>,
) -> Result<Json<SectionData>, ApiError> {
    let inspector_id = Uuid::parse_str(&inspector.id).map_err(inspector_error)?;
    let data = match section {
        Section::Transcript => {
            SectionData::Transcript(transcript(&state.pool, owner, play, query.offset).await?)
        }
        _ => SectionData::Saved(saved_section(&state.pool, owner, play, section).await?),
    };
    sqlx::query(
        "INSERT INTO observatory_inspection_audit (inspector_id, owner_id, play_id, section)
         VALUES ($1, $2, $3, $4)",
    )
    .bind(inspector_id)
    .bind(owner)
    .bind(play)
    .bind(section.as_str())
    .execute(&*state.pool)
    .await
    .map_err(database_error)?;
    Ok(Json(data))
}

const PLAY_NOT_FOUND: ApiError = (StatusCode::NOT_FOUND, "saved play not found");

async fn transcript(
    pool: &PgPool,
    owner: Uuid,
    play: Uuid,
    offset: u32,
) -> Result<Page<TranscriptLine>, ApiError> {
    let mut tx = pool.begin().await.map_err(database_error)?;
    sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ READ ONLY")
        .execute(&mut *tx)
        .await
        .map_err(database_error)?;
    sqlx::query_scalar::<_, bool>("SELECT true FROM game_plays WHERE player_id = $1 AND id = $2")
        .bind(owner)
        .bind(play)
        .fetch_optional(&mut *tx)
        .await
        .map_err(database_error)?
        .ok_or(PLAY_NOT_FOUND)?;
    let rows = sqlx::query_as::<_, TranscriptLine>(
        "SELECT turn_number, role, text, speaker, target
         FROM transcript_entries WHERE play_id = $1
         ORDER BY turn_number DESC, id DESC LIMIT $2 OFFSET $3",
    )
    .bind(play)
    .bind(PAGE_SIZE + 1)
    .bind(i64::from(offset))
    .fetch_all(&mut *tx)
    .await
    .map_err(database_error)?;
    tx.commit().await.map_err(database_error)?;
    Ok(Page::new(rows))
}

async fn saved_section(
    pool: &PgPool,
    owner: Uuid,
    play: Uuid,
    section: Section,
) -> Result<SavedSection, ApiError> {
    let row = sqlx::query_as::<_, SavedState>(
        "SELECT pack_id, locale, state_json::text AS state
         FROM game_plays WHERE player_id = $1 AND id = $2",
    )
    .bind(owner)
    .bind(play)
    .fetch_optional(pool)
    .await
    .map_err(database_error)?
    .ok_or(PLAY_NOT_FOUND)?;
    Ok(tokio::task::spawn_blocking(move || row.project(section))
        .await
        .map_err(inspector_error)?)
}

fn inspector_error(error: impl std::fmt::Display) -> ApiError {
    tracing::error!(%error, "observatory inspector failed");
    (
        StatusCode::INTERNAL_SERVER_ERROR,
        "could not load the saved play",
    )
}

#[cfg(test)]
mod tests;
