use std::sync::Arc;

use axum::{
    Json, Router,
    extract::{Path, Query, State},
    http::{HeaderValue, StatusCode, header},
    middleware,
    response::Response,
    routing::get,
};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;

use super::AppState;
use crate::auth::{RequireAdmin, auth_middleware};

mod choices;
mod generation;
mod inspector;

const PAGE_SIZE: i64 = 25;
type ApiError = (StatusCode, &'static str);

pub fn routes(state: Arc<AppState>) -> Router<Arc<AppState>> {
    Router::new()
        .route("/api/admin/users", get(list_users))
        .route("/api/admin/users/{id}", get(user_plays))
        .route("/api/admin/packs", get(list_packs))
        .merge(choices::routes())
        .merge(inspector::routes())
        .merge(generation::routes())
        .route_layer(middleware::from_fn_with_state(state, auth_middleware))
        .layer(middleware::map_response(prevent_caching))
}

async fn prevent_caching(mut response: Response) -> Response {
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response
}

#[derive(Deserialize)]
struct UserQuery {
    #[serde(default)]
    q: String,
    #[serde(default)]
    pack: String,
    #[serde(default)]
    offset: u32,
}

#[derive(Deserialize)]
struct PageQuery {
    #[serde(default)]
    offset: u32,
}

#[derive(Deserialize)]
struct UserDetailQuery {
    #[serde(default)]
    offset: u32,
    #[serde(default)]
    bookmark_offset: u32,
}

#[derive(Serialize)]
struct Page<T> {
    rows: Vec<T>,
    has_more: bool,
}

impl<T> Page<T> {
    fn new(mut rows: Vec<T>) -> Self {
        let has_more = rows.len() > PAGE_SIZE as usize;
        rows.truncate(PAGE_SIZE as usize);
        Self { rows, has_more }
    }
}

#[derive(Serialize, FromRow)]
struct UserSummary {
    id: Uuid,
    username: String,
    created_at: i64,
}

#[derive(Serialize, FromRow)]
struct DirectoryUser {
    #[sqlx(flatten)]
    user: UserSummary,
    play_count: i64,
    last_activity_at: Option<i64>,
}

#[derive(Serialize, FromRow)]
struct PlaySummary {
    id: Uuid,
    pack_id: String,
    started_at: i64,
    last_activity_at: i64,
    status: String,
}

#[derive(Serialize)]
struct UserPlays {
    user: UserSummary,
    plays: Page<PlaySummary>,
    bookmarks: Page<BookmarkSummary>,
}

#[derive(Serialize, FromRow)]
struct BookmarkSummary {
    id: Uuid,
    pack_id: String,
    label: String,
    created_at: i64,
}

async fn list_packs(
    _: RequireAdmin,
    State(state): State<Arc<AppState>>,
) -> Result<Json<Vec<String>>, ApiError> {
    sqlx::query_scalar("SELECT DISTINCT pack_id FROM game_plays ORDER BY pack_id")
        .fetch_all(&*state.pool)
        .await
        .map(Json)
        .map_err(database_error)
}

async fn list_users(
    _: RequireAdmin,
    State(state): State<Arc<AppState>>,
    Query(query): Query<UserQuery>,
) -> Result<Json<Page<DirectoryUser>>, ApiError> {
    let name = query.q.trim();
    let pack = query.pack.trim();
    if name.chars().count() > 255 || pack.chars().count() > 255 {
        return Err((StatusCode::BAD_REQUEST, "directory filters are too long"));
    }
    let rows = sqlx::query_as::<_, DirectoryUser>(
        "SELECT page.*, stats.play_count, stats.last_activity_at
         FROM (
            SELECT p.id, p.username::text AS username,
                   EXTRACT(EPOCH FROM p.created_at)::bigint AS created_at
            FROM players p
            WHERE ($1 = '' OR strpos(lower(p.username::text), lower($1)) > 0)
              AND ($2 = '' OR EXISTS (
                SELECT 1 FROM game_plays g WHERE g.player_id = p.id AND g.pack_id = $2
              ))
            ORDER BY lower(p.username::text), p.id
            LIMIT $3 OFFSET $4
         ) page
         CROSS JOIN LATERAL (
            SELECT count(*) AS play_count,
                   EXTRACT(EPOCH FROM max(g.updated_at))::bigint AS last_activity_at
            FROM game_plays g WHERE g.player_id = page.id
         ) stats
         ORDER BY lower(page.username), page.id",
    )
    .bind(name)
    .bind(pack)
    .bind(PAGE_SIZE + 1)
    .bind(i64::from(query.offset))
    .fetch_all(&*state.pool)
    .await
    .map_err(database_error)?;
    Ok(Json(Page::new(rows)))
}

async fn user_plays(
    _: RequireAdmin,
    State(state): State<Arc<AppState>>,
    Path(id): Path<Uuid>,
    Query(query): Query<UserDetailQuery>,
) -> Result<Json<UserPlays>, ApiError> {
    let user = sqlx::query_as::<_, UserSummary>(
        "SELECT id, username::text AS username, EXTRACT(EPOCH FROM created_at)::bigint AS created_at
         FROM players WHERE id = $1",
    )
    .bind(id)
    .fetch_optional(&*state.pool)
    .await
    .map_err(database_error)?
    .ok_or((StatusCode::NOT_FOUND, "player not found"))?;
    let plays = sqlx::query_as::<_, PlaySummary>(
        "SELECT id, pack_id, EXTRACT(EPOCH FROM created_at)::bigint AS started_at,
                EXTRACT(EPOCH FROM updated_at)::bigint AS last_activity_at,
                CASE WHEN state_json->>'phase' IN ('active', 'act_ended', 'game_ended')
                     THEN state_json->>'phase' ELSE 'unknown' END AS status
         FROM game_plays
         WHERE player_id = $1
         ORDER BY updated_at DESC, id
         LIMIT $2 OFFSET $3",
    )
    .bind(id)
    .bind(PAGE_SIZE + 1)
    .bind(i64::from(query.offset))
    .fetch_all(&*state.pool)
    .await
    .map_err(database_error)?;
    let bookmarks = sqlx::query_as::<_, BookmarkSummary>(
        "SELECT id, pack_id, label, EXTRACT(EPOCH FROM created_at)::bigint AS created_at
         FROM bookmarks WHERE player_id = $1
         ORDER BY created_at DESC, id
         LIMIT $2 OFFSET $3",
    )
    .bind(id)
    .bind(PAGE_SIZE + 1)
    .bind(i64::from(query.bookmark_offset))
    .fetch_all(&*state.pool)
    .await
    .map_err(database_error)?;
    Ok(Json(UserPlays {
        user,
        plays: Page::new(plays),
        bookmarks: Page::new(bookmarks),
    }))
}

fn database_error(error: sqlx::Error) -> ApiError {
    tracing::error!(%error, "admin directory query failed");
    (
        StatusCode::INTERNAL_SERVER_ERROR,
        "could not load the admin directory",
    )
}

#[cfg(test)]
#[path = "admin_tests.rs"]
mod tests;
