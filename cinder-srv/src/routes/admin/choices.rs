use std::{collections::BTreeMap, sync::Arc};

use axum::{
    Json, Router,
    extract::{Query, State},
    routing::get,
};
use cinder_core::content::{
    loader,
    types::{ActorCapability, ContentPack},
};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;

use super::{ApiError, AppState, database_error};
use crate::auth::RequireAdmin;

pub(super) fn routes() -> Router<Arc<AppState>> {
    Router::new().route("/api/admin/choices", get(dashboard))
}

#[derive(Deserialize)]
struct Filters {
    pack: Option<String>,
    locale: Option<String>,
}

#[derive(Serialize)]
struct Dashboard {
    packs: Vec<String>,
    pack: Option<String>,
    quests: Vec<QuestRow>,
    skills: Vec<ChoiceRow>,
    recruitment: Vec<ChoiceRow>,
}

#[derive(Serialize, FromRow)]
struct QuestRow {
    id: String,
    offered: i64,
    completed: i64,
}

#[derive(Serialize, FromRow)]
struct ChoiceRow {
    id: String,
    label: Option<String>,
    count: i64,
}

#[derive(FromRow)]
struct RecruitmentTotal {
    profiles: Vec<String>,
    count: i64,
}

async fn dashboard(
    _: RequireAdmin,
    State(state): State<Arc<AppState>>,
    Query(filters): Query<Filters>,
) -> Result<Json<Dashboard>, ApiError> {
    let pool = &*state.pool;
    let packs: Vec<String> = sqlx::query_scalar(
        "SELECT DISTINCT pack_id FROM gameplay_events
         WHERE event_type IN ('quest_assigned', 'quest_completed', 'skill_used', 'npc_recruited')
         ORDER BY pack_id",
    )
    .fetch_all(pool)
    .await
    .map_err(database_error)?;
    let pack = filters
        .pack
        .filter(|pack| packs.contains(pack))
        .or_else(|| packs.first().cloned());
    let mut result = Dashboard {
        packs,
        pack,
        quests: Vec::new(),
        skills: Vec::new(),
        recruitment: Vec::new(),
    };
    let Some(pack) = result.pack.as_deref() else {
        return Ok(Json(result));
    };
    result.quests = sqlx::query_as(
        "SELECT payload->>'quest_type' AS id,
            count(*) FILTER (WHERE event_type = 'quest_assigned') AS offered,
            count(*) FILTER (WHERE event_type = 'quest_completed') AS completed
         FROM gameplay_events
         WHERE pack_id = $1 AND event_type IN ('quest_assigned', 'quest_completed')
         GROUP BY payload->>'quest_type' ORDER BY offered DESC, completed DESC, id",
    )
    .bind(pack)
    .fetch_all(pool)
    .await
    .map_err(database_error)?;
    result.skills = sqlx::query_as(
        "SELECT payload->>'skill_id' AS id, NULL::text AS label, count(*)
         FROM gameplay_events WHERE pack_id = $1 AND event_type = 'skill_used'
         GROUP BY payload->>'skill_id' ORDER BY count DESC, id",
    )
    .bind(pack)
    .fetch_all(pool)
    .await
    .map_err(database_error)?;
    let recruitment = sqlx::query_as(
        "SELECT ARRAY(SELECT jsonb_array_elements_text(payload->'profile_ids')) AS profiles, count(*)
         FROM gameplay_events WHERE pack_id = $1 AND event_type = 'npc_recruited'
         GROUP BY profiles",
    )
    .bind(pack)
    .fetch_all(pool)
    .await
    .map_err(database_error)?;
    let content = load_content(pack, filters.locale.as_deref());
    for row in &mut result.skills {
        row.label = content
            .as_ref()
            .and_then(|pack| pack.skill(&row.id))
            .map(|skill| skill.label.clone());
    }
    result.recruitment = recruitment_by_job(recruitment, content.as_ref());
    Ok(Json(result))
}

fn load_content(pack: &str, locale: Option<&str>) -> Option<ContentPack> {
    if !loader::available_packs().iter().any(|id| id == pack) {
        return None;
    }
    let locale = locale.filter(|requested| {
        loader::available_locales(&loader::pack_dir(pack))
            .is_ok_and(|locales| locales.iter().any(|locale| locale.code == *requested))
    });
    crate::game_manager::get_cached_pack(pack, locale.unwrap_or("")).ok()
}

fn recruitment_by_job(
    totals: Vec<RecruitmentTotal>,
    content: Option<&ContentPack>,
) -> Vec<ChoiceRow> {
    let mut counts = BTreeMap::new();
    for row in totals {
        let job = row.profiles.iter().find(|id| {
            content
                .and_then(|pack| pack.actor_profile(id))
                .is_some_and(|profile| {
                    profile
                        .capabilities
                        .contains(&ActorCapability::DungeonDelver)
                })
        });
        let id = job
            .or_else(|| row.profiles.first())
            .cloned()
            .unwrap_or_default();
        *counts.entry(id).or_insert(0) += row.count;
    }
    let mut rows: Vec<_> = counts
        .into_iter()
        .map(|(id, count)| ChoiceRow {
            id,
            label: None,
            count,
        })
        .collect();
    rows.sort_by(|a, b| b.count.cmp(&a.count).then_with(|| a.id.cmp(&b.id)));
    rows
}
