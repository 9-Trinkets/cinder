use std::sync::Arc;

use axum::{
    Json, Router,
    extract::{Query, State},
    http::StatusCode,
    routing::get,
};
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, QueryBuilder};
use uuid::Uuid;

use super::{ApiError, AppState, PAGE_SIZE, Page, database_error};
use crate::auth::RequireAdmin;

pub(super) fn routes() -> Router<Arc<AppState>> {
    Router::new().route("/api/admin/generation", get(dashboard))
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Filters {
    pack: Option<String>,
    operation: Option<String>,
    outcome: Option<String>,
    reason: Option<String>,
    group: Option<Uuid>,
    owner: Option<Uuid>,
    offset: u32,
}

impl Filters {
    fn predicate(&self, query: &mut QueryBuilder<'_, sqlx::Postgres>) {
        query.push(" WHERE recorded_at >= now() - interval '30 days'");
        for (column, value) in [
            ("pack_id", &self.pack),
            ("operation", &self.operation),
            ("outcome", &self.outcome),
            ("reason", &self.reason),
        ] {
            if let Some(value) = value.as_ref().filter(|value| !value.is_empty()) {
                query
                    .push(" AND ")
                    .push(column)
                    .push(" = ")
                    .push_bind(value.clone());
            }
        }
        if let (Some(group), Some(owner)) = (self.group, self.owner) {
            query.push(" AND operation_id = ").push_bind(group);
            query.push(" AND owner_id = ").push_bind(owner);
        }
    }
}

#[derive(Serialize, FromRow)]
struct Metrics {
    total: i64,
    succeeded: i64,
    failed: i64,
    cancelled: i64,
    median_ms: Option<i64>,
    p95_ms: Option<i64>,
}

#[derive(Serialize, FromRow)]
struct ReasonCount {
    reason: String,
    count: i64,
}

#[derive(Serialize, FromRow)]
struct PackOperation {
    pack_id: String,
    operation: String,
}

#[derive(Serialize, FromRow)]
struct AttemptRow {
    id: Uuid,
    operation_id: Uuid,
    owner_id: Uuid,
    play_id: Option<Uuid>,
    play_exists: bool,
    pack_id: String,
    operation: String,
    recorded_at: i64,
    duration_ms: i64,
    outcome: String,
    failure_category: Option<String>,
    reason: Option<String>,
    stage: Option<String>,
}

#[derive(Serialize)]
struct Dashboard {
    metrics: Metrics,
    reasons: Vec<ReasonCount>,
    observed: Vec<PackOperation>,
    attempts: Page<AttemptRow>,
}

async fn dashboard(
    _: RequireAdmin,
    State(state): State<Arc<AppState>>,
    Query(filters): Query<Filters>,
) -> Result<Json<Dashboard>, ApiError> {
    if filters.group.is_some() != filters.owner.is_some() {
        return Err((
            StatusCode::BAD_REQUEST,
            "operation group and owner must be supplied together",
        ));
    }
    let mut tx = state.pool.begin().await.map_err(database_error)?;
    sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ READ ONLY")
        .execute(&mut *tx)
        .await
        .map_err(database_error)?;

    let mut metrics = QueryBuilder::new(
        "SELECT count(*) AS total,
                count(*) FILTER (WHERE outcome = 'succeeded') AS succeeded,
                count(*) FILTER (WHERE outcome = 'failed') AS failed,
                count(*) FILTER (WHERE outcome = 'cancelled') AS cancelled,
                percentile_disc(0.5) WITHIN GROUP (ORDER BY duration_ms)
                    FILTER (WHERE outcome = 'succeeded') AS median_ms,
                percentile_disc(0.95) WITHIN GROUP (ORDER BY duration_ms)
                    FILTER (WHERE outcome = 'succeeded') AS p95_ms
         FROM observatory_generation_attempts",
    );
    filters.predicate(&mut metrics);
    let metrics = metrics
        .build_query_as()
        .fetch_one(&mut *tx)
        .await
        .map_err(database_error)?;

    let mut reasons =
        QueryBuilder::new("SELECT reason, count(*) AS count FROM observatory_generation_attempts");
    filters.predicate(&mut reasons);
    reasons.push(" AND outcome = 'failed' GROUP BY reason ORDER BY count DESC, reason");
    let reasons = reasons
        .build_query_as()
        .fetch_all(&mut *tx)
        .await
        .map_err(database_error)?;

    let observed = sqlx::query_as(
        "SELECT DISTINCT pack_id, operation FROM observatory_generation_attempts
         WHERE recorded_at >= now() - interval '30 days' ORDER BY pack_id, operation",
    )
    .fetch_all(&mut *tx)
    .await
    .map_err(database_error)?;

    let mut attempts = QueryBuilder::new(
        "SELECT id, operation_id, owner_id, play_id, pack_id, operation,
                EXTRACT(EPOCH FROM recorded_at)::bigint AS recorded_at, duration_ms,
                outcome, failure_category, reason, stage,
                EXISTS (SELECT 1 FROM game_plays g WHERE g.id = a.play_id AND g.player_id = a.owner_id) AS play_exists
         FROM observatory_generation_attempts a",
    );
    filters.predicate(&mut attempts);
    attempts
        .push(" ORDER BY a.recorded_at DESC, id DESC LIMIT ")
        .push_bind(PAGE_SIZE + 1)
        .push(" OFFSET ")
        .push_bind(i64::from(filters.offset));
    let attempts = attempts
        .build_query_as()
        .fetch_all(&mut *tx)
        .await
        .map_err(database_error)?;
    tx.commit().await.map_err(database_error)?;
    Ok(Json(Dashboard {
        metrics,
        reasons,
        observed,
        attempts: Page::new(attempts),
    }))
}
