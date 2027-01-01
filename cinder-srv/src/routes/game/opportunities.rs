use std::sync::Arc;

use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};
use serde::Deserialize;
use uuid::Uuid;

use super::{AppState, internal};
use crate::{auth::AuthPlayer, game_manager::record_presentation};

#[derive(Deserialize)]
pub(super) struct Presentation {
    surface: String,
    ids: Vec<String>,
    panel: Option<String>,
    turn: Option<u32>,
}

pub(super) async fn present(
    State(state): State<Arc<AppState>>,
    auth: AuthPlayer,
    Path(play): Path<Uuid>,
    Json(request): Json<Presentation>,
) -> Result<Json<()>, (StatusCode, String)> {
    let owner = Uuid::parse_str(&auth.id).map_err(internal)?;
    record_presentation(
        &state.pool,
        owner,
        play,
        &request.surface,
        &request.ids,
        request.panel.as_deref().zip(request.turn),
    )
    .await
    .map_err(|error| {
        if error == "play not found" {
            (StatusCode::NOT_FOUND, error)
        } else {
            tracing::warn!(%error, "opportunity presentation could not be recorded");
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                "could not record presentation".into(),
            )
        }
    })?;
    Ok(Json(()))
}
