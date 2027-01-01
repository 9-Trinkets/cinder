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
        .route("/api/admin/users/{owner}/{source}/{id}", get(overview))
        .route(
            "/api/admin/users/{owner}/{source}/{id}/{section}",
            get(section),
        )
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Source {
    Plays,
    Bookmarks,
}

impl Source {
    const fn table(self) -> &'static str {
        match self {
            Self::Plays => "game_plays",
            Self::Bookmarks => "bookmarks",
        }
    }

    const fn not_found(self) -> ApiError {
        match self {
            Self::Plays => (StatusCode::NOT_FOUND, "saved play not found"),
            Self::Bookmarks => (StatusCode::NOT_FOUND, "bookmark not found"),
        }
    }
}

#[derive(FromRow, Serialize)]
struct Overview {
    username: String,
    pack_id: String,
    locale: String,
    last_saved_at: i64,
    bookmark_label: Option<String>,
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
    Path((owner, source, id)): Path<(Uuid, Source, Uuid)>,
) -> Result<Json<InspectorOverview>, ApiError> {
    let (timestamp, label) = match source {
        Source::Plays => ("g.updated_at", "NULL::text"),
        Source::Bookmarks => ("g.created_at", "g.label"),
    };
    let sql = format!(
        "SELECT p.username::text AS username, g.pack_id, g.locale,
                EXTRACT(EPOCH FROM {timestamp})::bigint AS last_saved_at,
                {label} AS bookmark_label,
                COALESCE(jsonb_typeof(g.state_json #> '{{generated_world,campaign}}') = 'object', false)
                    AS has_campaign
         FROM {} g JOIN players p ON p.id = g.player_id
         WHERE g.player_id = $1 AND g.id = $2",
        source.table()
    );
    let row = sqlx::query_as::<_, OverviewRow>(&sql)
        .bind(owner)
        .bind(id)
        .fetch_optional(&*state.pool)
        .await
        .map_err(database_error)?
        .ok_or(source.not_found())?;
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
    Memory,
    Opportunities,
}

impl Section {
    const fn as_str(self) -> &'static str {
        match self {
            Self::Transcript => "transcript",
            Self::Quests => "quests",
            Self::Campaign => "campaign",
            Self::World => "world",
            Self::Memory => "memory",
            Self::Opportunities => "opportunities",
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
    Path((owner, source, id, section)): Path<(Uuid, Source, Uuid, Section)>,
    Query(query): Query<PageQuery>,
) -> Result<Json<SectionData>, ApiError> {
    let inspector_id = Uuid::parse_str(&inspector.id).map_err(inspector_error)?;
    let data = match section {
        Section::Transcript => {
            SectionData::Transcript(transcript(&state.pool, owner, source, id, query.offset).await?)
        }
        _ => SectionData::Saved(
            saved_section(&state.pool, owner, source, id, section, query.offset).await?,
        ),
    };
    let (play_id, bookmark_id) = match source {
        Source::Plays => (Some(id), None),
        Source::Bookmarks => (None, Some(id)),
    };
    sqlx::query(
        "INSERT INTO observatory_inspection_audit (inspector_id, owner_id, play_id, bookmark_id, section)
         VALUES ($1, $2, $3, $4, $5)",
    )
    .bind(inspector_id)
    .bind(owner)
    .bind(play_id)
    .bind(bookmark_id)
    .bind(section.as_str())
    .execute(&*state.pool)
    .await
    .map_err(database_error)?;
    Ok(Json(data))
}

async fn transcript(
    pool: &PgPool,
    owner: Uuid,
    source: Source,
    id: Uuid,
    offset: u32,
) -> Result<Page<TranscriptLine>, ApiError> {
    let mut tx = pool.begin().await.map_err(database_error)?;
    sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ READ ONLY")
        .execute(&mut *tx)
        .await
        .map_err(database_error)?;
    let exists = format!(
        "SELECT true FROM {} WHERE player_id = $1 AND id = $2",
        source.table()
    );
    sqlx::query_scalar::<_, bool>(&exists)
        .bind(owner)
        .bind(id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(database_error)?
        .ok_or(source.not_found())?;
    let sql = match source {
        Source::Plays => "SELECT turn_number, role, text, speaker, target
            FROM transcript_entries WHERE play_id = $1
            ORDER BY turn_number DESC, id DESC LIMIT $2 OFFSET $3",
        Source::Bookmarks => "SELECT line.turn_number, line.role, line.text, line.speaker, line.target
            FROM bookmarks b
            CROSS JOIN LATERAL jsonb_array_elements(b.transcript_json) WITH ORDINALITY AS entry(value, position)
            CROSS JOIN LATERAL jsonb_to_record(entry.value)
                AS line(turn_number integer, role text, text text, speaker text, target text)
            WHERE b.id = $1 ORDER BY entry.position DESC LIMIT $2 OFFSET $3",
    };
    let rows = sqlx::query_as::<_, TranscriptLine>(sql)
        .bind(id)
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
    source: Source,
    id: Uuid,
    section: Section,
    offset: u32,
) -> Result<SavedSection, ApiError> {
    let sql = format!(
        "SELECT pack_id, locale, state_json::text AS state
         FROM {} WHERE player_id = $1 AND id = $2",
        source.table()
    );
    let row = sqlx::query_as::<_, SavedState>(&sql)
        .bind(owner)
        .bind(id)
        .fetch_optional(pool)
        .await
        .map_err(database_error)?
        .ok_or(source.not_found())?;
    Ok(
        tokio::task::spawn_blocking(move || row.project(section, offset))
            .await
            .map_err(inspector_error)?,
    )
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
