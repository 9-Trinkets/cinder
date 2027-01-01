use cinder_core::content::types::ChoiceSectionDefinition;
use serde::Serialize;
use sqlx::{FromRow, PgPool};

use super::{ApiError, database_error};

#[derive(Serialize)]
pub(super) struct QuestCompletions {
    label: Option<String>,
    rows: Vec<QuestType>,
}

#[derive(Serialize, FromRow)]
struct QuestType {
    id: String,
    label: String,
    offered: i64,
    completed: i64,
}

pub(super) async fn load(
    pool: &PgPool,
    pack: &str,
    definition: Option<ChoiceSectionDefinition>,
) -> Result<Option<QuestCompletions>, ApiError> {
    let mut rows = sqlx::query_as::<_, QuestType>(
        "SELECT entry.quest #>> '{objective,kind}' AS id,
                entry.quest #>> '{objective,kind}' AS label,
                COUNT(DISTINCT (play.id, entry.quest->>'id')) AS offered,
                COUNT(DISTINCT (play.id, entry.quest->>'id'))
                    FILTER (WHERE entry.quest->>'status' = 'completed') AS completed
         FROM game_plays AS play
         CROSS JOIN LATERAL jsonb_array_elements(play.state_json #> '{generated_world,quests}') AS entry(quest)
         WHERE play.pack_id = $1
           AND entry.quest->>'status' IN ('active', 'completed', 'failed')
           AND entry.quest->>'id' IS NOT NULL
           AND entry.quest #>> '{objective,kind}' IS NOT NULL
         GROUP BY 1
         ORDER BY completed DESC, offered DESC, id",
    )
    .bind(pack)
    .fetch_all(pool)
    .await
    .map_err(database_error)?;
    if rows.is_empty() && definition.is_none() {
        return Ok(None);
    }
    if let Some(section) = &definition {
        for row in &mut rows {
            if let Some(label) = section.option_labels.get(&row.id) {
                row.label.clone_from(label);
            }
        }
    }
    Ok(Some(QuestCompletions {
        label: definition.map(|section| section.label),
        rows,
    }))
}
