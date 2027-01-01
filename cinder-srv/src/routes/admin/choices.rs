use std::{collections::BTreeMap, sync::Arc};

use axum::{
    Json, Router,
    extract::{Query, State},
    routing::get,
};
use cinder_core::content::{loader, types::ChoiceSectionDefinition};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;

use super::{ApiError, AppState, database_error};
use crate::auth::RequireAdmin;

mod quests;
#[cfg(test)]
mod tests;

pub(super) fn routes() -> Router<Arc<AppState>> {
    Router::new()
        .route("/api/admin/choices", get(dashboard))
        .route("/api/admin/choices/packs", get(list_packs))
}

async fn list_packs(
    _: RequireAdmin,
    State(state): State<Arc<AppState>>,
) -> Result<Json<Vec<String>>, ApiError> {
    sqlx::query_scalar(
        "SELECT pack_id FROM game_plays UNION SELECT pack_id FROM bookmarks ORDER BY pack_id",
    )
    .fetch_all(&*state.pool)
    .await
    .map(Json)
    .map_err(database_error)
}

#[derive(Deserialize)]
struct Filters {
    pack: String,
    locale: Option<String>,
}

#[derive(Debug, FromRow)]
struct ChoiceRow {
    kind: String,
    group_id: String,
    label: String,
    offered: i64,
    chosen: i64,
    matched: i64,
}

#[derive(Serialize)]
struct ChoiceSection {
    id: String,
    label: String,
    empty: Option<String>,
    options: Vec<ChoiceOption>,
}

#[derive(Serialize)]
struct ChoiceOption {
    group_id: String,
    label: String,
    offered: i64,
    chosen: i64,
    matched: i64,
}

#[derive(Serialize)]
struct Dashboard {
    quests: Option<quests::QuestCompletions>,
    sections: Vec<ChoiceSection>,
}

async fn dashboard(
    _: RequireAdmin,
    State(state): State<Arc<AppState>>,
    Query(filters): Query<Filters>,
) -> Result<Json<Dashboard>, ApiError> {
    // Saved ledgers contain cumulative counts, not individual events.
    let rows = sqlx::query_as::<_, ChoiceRow>(
        "WITH saves AS (
            SELECT id AS session_id, false AS standalone_bookmark, state_json
            FROM game_plays WHERE pack_id = $1
            UNION ALL
            SELECT COALESCE(play_id, id), play_id IS NULL, state_json
            FROM bookmarks WHERE pack_id = $1
         ), instances AS (
            SELECT groups.key AS kind, option.value->>'group_id' AS group_id,
                MIN(option.value->>'label') AS label,
                MAX((option.value->>'offered')::bigint) AS offered,
                MAX((option.value->>'chosen')::bigint) AS chosen,
                MAX((option.value->>'matched')::bigint) AS matched
            FROM saves
            CROSS JOIN LATERAL jsonb_each(state_json->'choices') AS groups
            CROSS JOIN LATERAL jsonb_each(groups.value) AS option
            WHERE groups.key <> 'quest'
            GROUP BY saves.standalone_bookmark, saves.session_id, groups.key, option.key, option.value->>'group_id'
         ), totals AS (
            SELECT kind, group_id, MIN(label) AS label,
                SUM(offered)::bigint AS offered, SUM(chosen)::bigint AS chosen, SUM(matched)::bigint AS matched
            FROM instances GROUP BY kind, group_id
         )
         SELECT * FROM totals
         ORDER BY kind, matched::numeric / NULLIF(offered, 0) DESC NULLS LAST, offered DESC, group_id",
    )
    .bind(&filters.pack)
    .fetch_all(&*state.pool)
    .await
    .map_err(database_error)?;
    let mut recorded: BTreeMap<String, Vec<ChoiceOption>> = BTreeMap::new();
    for row in rows {
        recorded.entry(row.kind).or_default().push(ChoiceOption {
            group_id: row.group_id,
            label: row.label,
            offered: row.offered,
            chosen: row.chosen,
            matched: row.matched,
        });
    }
    let mut definitions = section_definitions(&filters);
    let quest_definition = definitions
        .iter()
        .position(|section| section.id == "quest_completions")
        .map(|index| definitions.remove(index));
    let quests = quests::load(&state.pool, &filters.pack, quest_definition).await?;
    let mut sections = configured_sections(definitions, &mut recorded);
    sections.extend(recorded.into_iter().map(|(id, options)| ChoiceSection {
        label: id.clone(),
        id,
        empty: None,
        options,
    }));
    Ok(Json(Dashboard { quests, sections }))
}

fn section_definitions(filters: &Filters) -> Vec<ChoiceSectionDefinition> {
    if !loader::available_packs().contains(&filters.pack) {
        return Vec::new();
    }
    let locale = filters.locale.as_deref().filter(|requested| {
        loader::available_locales(&loader::pack_dir(&filters.pack))
            .is_ok_and(|locales| locales.iter().any(|locale| locale.code == *requested))
    });
    let settings = match loader::load_pack_settings_for_locale(&filters.pack, locale) {
        Ok(settings) => settings,
        Err(error) => {
            tracing::warn!(pack = %filters.pack, %error, "could not load player choice labels");
            return Vec::new();
        }
    };
    settings.choice_sections
}

fn configured_sections(
    definitions: Vec<ChoiceSectionDefinition>,
    recorded: &mut BTreeMap<String, Vec<ChoiceOption>>,
) -> Vec<ChoiceSection> {
    definitions
        .into_iter()
        .filter(|section| section.id != "quest")
        .map(|section| {
            let mut options = recorded.remove(&section.id).unwrap_or_default();
            for option in &mut options {
                if let Some(label) = section.option_labels.get(&option.group_id) {
                    option.label.clone_from(label);
                }
            }
            ChoiceSection {
                id: section.id,
                label: section.label,
                empty: section.empty,
                options,
            }
        })
        .collect()
}
