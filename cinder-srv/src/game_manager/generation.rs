use cinder_core::engine::generation::{Attempt, Failure};
use sqlx::PgPool;
use uuid::Uuid;

#[derive(Clone, Copy)]
pub(super) enum Disposition {
    Committed,
    NotCommitted,
    Superseded,
}

pub(super) async fn record(
    pool: &PgPool,
    owner: Uuid,
    pack: &str,
    play: Option<Uuid>,
    operation_id: Uuid,
    attempts: Vec<Attempt>,
    disposition: Disposition,
) {
    for attempt in attempts {
        let (outcome, failure) = match (attempt.failure, disposition) {
            (Some(failure), _) => ("failed", Some(failure)),
            (None, Disposition::Committed) => ("succeeded", None),
            (None, Disposition::NotCommitted) => (
                "failed",
                Some(Failure::new("save", "save.not_committed", "persistence")),
            ),
            (None, Disposition::Superseded) => (
                "cancelled",
                Some(Failure::new("cancelled", "save.superseded", "persistence")),
            ),
        };
        if let Err(error) = sqlx::query(
            "INSERT INTO observatory_generation_attempts
             (id, operation_id, owner_id, play_id, pack_id, operation, duration_ms, outcome, failure_category, reason, stage)
             VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11)",
        )
        .bind(Uuid::new_v4())
        .bind(operation_id)
        .bind(owner)
        .bind(play)
        .bind(pack)
        .bind(attempt.operation.code())
        .bind(attempt.duration_ms)
        .bind(outcome)
        .bind(failure.map(|failure| failure.category))
        .bind(failure.map(|failure| failure.reason))
        .bind(failure.map(|failure| failure.stage))
        .execute(pool)
        .await
        {
            tracing::warn!(%error, "generation attempt telemetry could not be recorded");
        }
    }
}
