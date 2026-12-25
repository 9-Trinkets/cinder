use sqlx::{PgPool, Postgres, Transaction};
use uuid::Uuid;

pub(super) type PlayRow = (String, String, String);
pub(super) const MAX_TRANSCRIPT_LINES: i64 = 200;
pub(super) const MAX_PLAY_WRITE_RETRIES: usize = 5;

#[derive(Debug)]
pub(super) struct PendingTranscriptEntry {
    pub role: String,
    pub text: String,
    pub speaker: Option<String>,
    pub target: Option<String>,
}

/// DB `role` value for a narrative line kind. "player" lines carry the echoed
/// command; everything else uses the kind's snake_case name so reloaded
/// history can recover the styling.
pub(super) fn narrative_role(
    kind: &cinder_core::engine::narrative::NarrativeLineKind,
) -> &'static str {
    match kind {
        cinder_core::engine::narrative::NarrativeLineKind::Player => "player",
        cinder_core::engine::narrative::NarrativeLineKind::Heading => "heading",
        cinder_core::engine::narrative::NarrativeLineKind::Error => "error",
        cinder_core::engine::narrative::NarrativeLineKind::Narration => "narrative",
        cinder_core::engine::narrative::NarrativeLineKind::System => "system",
        cinder_core::engine::narrative::NarrativeLineKind::Channel => "channel",
        cinder_core::engine::narrative::NarrativeLineKind::Speech => "speech",
        cinder_core::engine::narrative::NarrativeLineKind::Note => "note",
    }
}

pub(super) fn narrative_kind(role: &str) -> cinder_core::engine::narrative::NarrativeLineKind {
    match role {
        "player" => cinder_core::engine::narrative::NarrativeLineKind::Player,
        "heading" => cinder_core::engine::narrative::NarrativeLineKind::Heading,
        "error" => cinder_core::engine::narrative::NarrativeLineKind::Error,
        "system" => cinder_core::engine::narrative::NarrativeLineKind::System,
        "channel" => cinder_core::engine::narrative::NarrativeLineKind::Channel,
        "speech" => cinder_core::engine::narrative::NarrativeLineKind::Speech,
        "note" => cinder_core::engine::narrative::NarrativeLineKind::Note,
        _ => cinder_core::engine::narrative::NarrativeLineKind::Narration,
    }
}

pub(super) async fn load_play_row(
    tx: &mut Transaction<'_, Postgres>,
    play_id: &Uuid,
    player_id: &Uuid,
    for_update: bool,
) -> Result<PlayRow, String> {
    let query = if for_update {
        "SELECT pack_id, locale, state_json::text FROM game_plays WHERE id = $1 AND player_id = $2 FOR UPDATE"
    } else {
        "SELECT pack_id, locale, state_json::text FROM game_plays WHERE id = $1 AND player_id = $2"
    };

    sqlx::query_as::<_, PlayRow>(query)
        .bind(play_id)
        .bind(player_id)
        .fetch_optional(&mut **tx)
        .await
        .map_err(|e| format!("db error: {e}"))?
        .ok_or_else(|| "play not found".to_string())
}

pub(super) async fn load_play_row_unlocked(
    pool: &PgPool,
    play_id: &Uuid,
    player_id: &Uuid,
) -> Result<PlayRow, String> {
    sqlx::query_as::<_, PlayRow>(
        "SELECT pack_id, locale, state_json::text FROM game_plays WHERE id = $1 AND player_id = $2",
    )
    .bind(play_id)
    .bind(player_id)
    .fetch_optional(pool)
    .await
    .map_err(|e| format!("db error: {e}"))?
    .ok_or_else(|| "play not found".to_string())
}

pub(super) async fn fetch_transcript_lines(
    pool: &PgPool,
    play_id: &Uuid,
    player_id: &Uuid,
) -> Result<Vec<String>, String> {
    sqlx::query_scalar::<_, String>(
        "SELECT line FROM (
             SELECT te.turn_number, te.id,
                 CASE
                     WHEN te.role = 'player' THEN '> ' || te.text
                     WHEN te.speaker IS NOT NULL AND te.target IS NOT NULL THEN te.speaker || ' (to ' || te.target || '): ' || te.text
                     WHEN te.speaker IS NOT NULL THEN te.speaker || ': ' || te.text
                     ELSE te.text
                 END AS line
             FROM transcript_entries te
             JOIN game_plays s ON s.id = te.play_id
             WHERE te.play_id = $1 AND s.player_id = $2
             ORDER BY te.turn_number DESC, te.id DESC
             LIMIT $3
         ) recent
         ORDER BY recent.turn_number ASC, recent.id ASC",
    )
    .bind(play_id)
    .bind(player_id)
    .bind(MAX_TRANSCRIPT_LINES)
    .fetch_all(pool)
    .await
    .map_err(|e| format!("transcript query error: {e}"))
}

pub(super) async fn insert_transcript_entries(
    tx: &mut Transaction<'_, Postgres>,
    play_id: &Uuid,
    turn_number: u32,
    entries: &[PendingTranscriptEntry],
) -> Result<(), String> {
    for entry in entries {
        sqlx::query(
            "INSERT INTO transcript_entries (play_id, turn_number, role, text, speaker, target) VALUES ($1, $2, $3, $4, $5, $6)",
        )
        .bind(play_id)
        .bind(turn_number as i32)
        .bind(&entry.role)
        .bind(&entry.text)
        .bind(&entry.speaker)
        .bind(&entry.target)
        .execute(&mut **tx)
        .await
        .map_err(|e| format!("transcript insert error: {e}"))?;
    }
    Ok(())
}

pub(super) fn parse_uuid(value: &str, field: &str) -> Result<Uuid, String> {
    Uuid::parse_str(value).map_err(|e| format!("invalid {field}: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use cinder_core::engine::narrative::NarrativeLineKind;

    #[test]
    fn test_narrative_role_roundtrip() {
        let kinds = [
            NarrativeLineKind::Player,
            NarrativeLineKind::Heading,
            NarrativeLineKind::Error,
            NarrativeLineKind::Narration,
            NarrativeLineKind::System,
            NarrativeLineKind::Channel,
            NarrativeLineKind::Speech,
            NarrativeLineKind::Note,
        ];
        for kind in kinds {
            let role = narrative_role(&kind);
            assert_eq!(narrative_kind(role), kind);
        }
    }
}
