use cinder_core::engine::{dungeon::quests::record_journal_presentation, state::WorldState};
use sqlx::PgPool;
use uuid::Uuid;

use super::{db::load_play_row, get_cached_pack};

mod choices;

pub async fn record_presentation(
    pool: &PgPool,
    owner: Uuid,
    play: Uuid,
    surface: &str,
    ids: &[String],
    panel: Option<(&str, u32)>,
) -> Result<(), String> {
    let mut tx = pool.begin().await.map_err(|error| error.to_string())?;
    let (pack, locale, saved) = load_play_row(&mut tx, &play, &owner, true).await?;
    let mut state = WorldState::from_saved_json(&saved)?;
    let mut content = get_cached_pack(&pack, &locale)?;
    let (field, ledger) = match (surface, panel) {
        ("quest_journal", _) => {
            state.generated_world.apply_to(&mut content);
            if !record_journal_presentation(
                &mut state,
                &content,
                &ids.iter().map(String::as_str).collect(),
            ) {
                return Ok(());
            }
            ("opportunities", serde_json::to_value(&state.opportunities))
        }
        ("player_choices", Some((panel, turn))) => {
            if !choices::record(&mut state, (&pack, content), &saved, panel, turn, ids)? {
                return Ok(());
            }
            ("choices", serde_json::to_value(&state.choices))
        }
        _ => return Ok(()),
    };
    let ledger = ledger.map_err(|error| error.to_string())?;
    sqlx::query(
        "UPDATE game_plays SET state_json = jsonb_set(state_json, ARRAY[$4::text], $3)
             WHERE id = $1 AND player_id = $2",
    )
    .bind(play)
    .bind(owner)
    .bind(ledger)
    .bind(field)
    .execute(&mut *tx)
    .await
    .map_err(|error| error.to_string())?;
    tx.commit().await.map_err(|error| error.to_string())
}
