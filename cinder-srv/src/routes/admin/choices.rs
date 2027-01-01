use std::sync::Arc;

use axum::{
    Json, Router,
    extract::{Query, State},
    routing::get,
};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;

use super::{ApiError, AppState, database_error};
use crate::auth::RequireAdmin;

#[cfg(test)]
mod tests;

pub(super) fn routes() -> Router<Arc<AppState>> {
    Router::new().route("/api/admin/choices", get(dashboard))
}

#[derive(Deserialize)]
struct Filters {
    pack: String,
}

#[derive(Debug, Serialize, FromRow)]
struct ChoiceRow {
    kind: String,
    group_id: String,
    label: String,
    offered: i64,
    chosen: i64,
    matched: i64,
}

async fn dashboard(
    _: RequireAdmin,
    State(state): State<Arc<AppState>>,
    Query(filters): Query<Filters>,
) -> Result<Json<Vec<ChoiceRow>>, ApiError> {
    sqlx::query_as(
        "WITH totals AS (
         SELECT groups.key AS kind, option.value->>'group_id' AS group_id,
            MIN(option.value->>'label') AS label,
            SUM((option.value->>'offered')::bigint)::bigint AS offered,
            SUM((option.value->>'chosen')::bigint)::bigint AS chosen,
            SUM((option.value->>'matched')::bigint)::bigint AS matched
         FROM game_plays
         CROSS JOIN LATERAL jsonb_each(state_json->'choices') AS groups
         CROSS JOIN LATERAL jsonb_each(groups.value) AS option
         WHERE pack_id = $1
         GROUP BY groups.key, option.value->>'group_id')
         SELECT * FROM totals
         ORDER BY kind, matched::numeric / NULLIF(offered, 0) DESC NULLS LAST, offered DESC, group_id",
    )
    .bind(filters.pack)
    .fetch_all(&*state.pool)
    .await
    .map(Json)
    .map_err(database_error)
}
