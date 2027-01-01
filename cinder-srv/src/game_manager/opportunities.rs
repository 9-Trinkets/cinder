use cinder_core::engine::{dungeon::quests::record_journal_presentation, state::WorldState};
use sqlx::PgPool;
use uuid::Uuid;

use super::{db::load_play_row, get_cached_pack};

pub async fn record_presentation(
    pool: &PgPool,
    owner: Uuid,
    play: Uuid,
    surface: &str,
    ids: &[String],
) -> Result<(), String> {
    let mut tx = pool.begin().await.map_err(|error| error.to_string())?;
    let (pack, locale, saved) = load_play_row(&mut tx, &play, &owner, true).await?;
    let mut state = WorldState::from_saved_json(&saved)?;
    let mut content = get_cached_pack(&pack, &locale)?;
    state.generated_world.apply_to(&mut content);
    let ids = ids.iter().map(String::as_str).collect();
    let recorded = match surface {
        "quest_journal" => record_journal_presentation(&mut state, &content, &ids),
        _ => false,
    };
    if recorded {
        let ledger =
            serde_json::to_value(&state.opportunities).map_err(|error| error.to_string())?;
        sqlx::query(
            "UPDATE game_plays SET state_json = jsonb_set(state_json, '{opportunities}', $3)
             WHERE id = $1 AND player_id = $2",
        )
        .bind(play)
        .bind(owner)
        .bind(ledger)
        .execute(&mut *tx)
        .await
        .map_err(|error| error.to_string())?;
    }
    tx.commit().await.map_err(|error| error.to_string())
}
