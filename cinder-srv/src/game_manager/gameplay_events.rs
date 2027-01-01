use cinder_core::engine::gameplay_events::GameplayEvent;
use sqlx::{Postgres, Transaction};
use uuid::Uuid;

pub(super) async fn track_event(
    tx: &mut Transaction<'_, Postgres>,
    player_id: Uuid,
    play_id: Uuid,
    pack_id: &str,
    operation_id: Uuid,
    event: &GameplayEvent,
) -> Result<(), String> {
    sqlx::query(
        "INSERT INTO gameplay_events (player_id, play_id, pack_id, operation_id, turn_number, payload)
         VALUES ($1, $2, $3, $4, $5, $6)",
    )
    .bind(player_id)
    .bind(play_id)
    .bind(pack_id)
    .bind(operation_id)
    .bind(i64::from(event.turn_number))
    .bind(sqlx::types::Json(&event.kind))
    .execute(&mut **tx)
    .await
    .map_err(|error| format!("gameplay event insert error: {error}"))?;
    Ok(())
}

#[cfg(test)]
mod tests;
