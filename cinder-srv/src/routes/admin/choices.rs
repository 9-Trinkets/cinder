use std::{collections::BTreeMap, sync::Arc};

use axum::{
    Json, Router,
    extract::{Query, State},
    routing::get,
};
use cinder_core::content::loader;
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

async fn dashboard(
    _: RequireAdmin,
    State(state): State<Arc<AppState>>,
    Query(filters): Query<Filters>,
) -> Result<Json<Vec<ChoiceSection>>, ApiError> {
    let rows = sqlx::query_as::<_, ChoiceRow>(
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
    let mut sections = configured_sections(&filters, &mut recorded);
    sections.extend(recorded.into_iter().map(|(id, options)| ChoiceSection {
        label: id.clone(),
        id,
        empty: None,
        options,
    }));
    Ok(Json(sections))
}

fn configured_sections(
    filters: &Filters,
    recorded: &mut BTreeMap<String, Vec<ChoiceOption>>,
) -> Vec<ChoiceSection> {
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
    settings
        .choice_sections
        .into_iter()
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
