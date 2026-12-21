use axum::{
    Json,
    extract::{Path, Query, State},
    http::StatusCode,
};
use serde::Deserialize;
use std::sync::Arc;

use crate::auth::AuthPlayer;
use crate::game_manager;
use crate::routes::AppState;

use super::account::{ListPacksQuery, display_locale};
use super::internal;

#[derive(Deserialize)]
pub struct CreateBookmarkRequest {
    pub label: Option<String>,
}

pub async fn create_bookmark_handler(
    State(state): State<Arc<AppState>>,
    auth: AuthPlayer,
    Path(play_id): Path<String>,
    Json(req): Json<CreateBookmarkRequest>,
) -> Result<Json<game_manager::BookmarkInfo>, (StatusCode, String)> {
    let bookmark = game_manager::create_bookmark(&state.pool, &play_id, &auth.id, req.label)
        .await
        .map_err(internal)?;
    Ok(Json(bookmark))
}

pub async fn list_play_bookmarks_handler(
    State(state): State<Arc<AppState>>,
    auth: AuthPlayer,
    Path(play_id): Path<String>,
    Query(query): Query<ListPacksQuery>,
) -> Result<Json<Vec<game_manager::BookmarkInfo>>, (StatusCode, String)> {
    let locale = display_locale(&state, &auth, query.locale).await;
    let bookmarks =
        game_manager::list_play_bookmarks(&state.pool, &play_id, &auth.id, locale.as_deref())
            .await
            .map_err(internal)?;
    Ok(Json(bookmarks))
}

pub async fn list_pack_bookmarks_handler(
    State(state): State<Arc<AppState>>,
    auth: AuthPlayer,
    Path(pack_id): Path<String>,
    Query(query): Query<ListPacksQuery>,
) -> Result<Json<Vec<game_manager::BookmarkInfo>>, (StatusCode, String)> {
    let locale = display_locale(&state, &auth, query.locale).await;
    let bookmarks =
        game_manager::list_pack_bookmarks(&state.pool, &auth.id, &pack_id, locale.as_deref())
            .await
            .map_err(internal)?;
    Ok(Json(bookmarks))
}

pub async fn resume_bookmark_handler(
    State(state): State<Arc<AppState>>,
    auth: AuthPlayer,
    Path(bookmark_id): Path<String>,
) -> Result<Json<game_manager::ResumeBookmarkResult>, (StatusCode, String)> {
    let result = game_manager::resume_bookmark(&state.pool, &bookmark_id, &auth.id)
        .await
        .map_err(internal)?;
    Ok(Json(result))
}

pub async fn delete_bookmark_handler(
    State(state): State<Arc<AppState>>,
    auth: AuthPlayer,
    Path(bookmark_id): Path<String>,
) -> Result<Json<()>, (StatusCode, String)> {
    game_manager::delete_bookmark(&state.pool, &bookmark_id, &auth.id)
        .await
        .map_err(internal)?;
    Ok(Json(()))
}
