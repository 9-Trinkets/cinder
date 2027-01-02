use super::quest_storyteller::collect_surface_residents;
use super::quests::{GeneratedCommissionSpec, GeneratedQuest, QuestObjective, QuestStatus};
use super::quests_materialize::candidate_room_indices;
use super::quests_spec::commission_with_objective;
use super::recovery::{corpse_item_id_for_actor, place_fallen_delver};
use super::spec::GeneratedNpcFlavor;
use super::types::GeneratedFloor;
use crate::content::types::{ActorCapability, ActorDefinition, ContentPack};
use crate::engine::state::WorldState;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RescuedDelver {
    pub(super) appearance: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub(super) background: String,
    pub(super) persona: String,
    pub(super) profile_id: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub(super) recruitment_line: String,
    pub(super) revival_speech: String,
}

pub(super) fn profile_ids(content: &ContentPack) -> Vec<String> {
    content
        .actor_profiles_with_capability(ActorCapability::DungeonDelver)
        .into_iter()
        .filter(|profile| profile.capabilities.contains(&ActorCapability::Recoverable))
        .map(|profile| profile.id.clone())
        .collect()
}

pub(super) fn can_plan(content: &ContentPack, state: &WorldState) -> bool {
    let health = &content.settings.combat.health_stat_id;
    content
        .stats
        .actor
        .get(health)
        .is_some_and(|stat| stat.clamp(0) == 0 && stat.clamp(1) == 1)
        && collect_surface_residents(content, state)
            .iter()
            .any(|resident| {
                content.actor(&resident.actor_id).is_some_and(|actor| {
                    actor.has_capability(ActorCapability::Reviver)
                        && !state.actor_is_defeated(&actor.id, health)
                        && !state.actor_is_offstage(content, &actor.id)
                })
            })
}

pub(super) fn commission(
    spec: &GeneratedCommissionSpec,
    floor_number: u32,
    content: &ContentPack,
    id: String,
    delver: Option<Box<RescuedDelver>>,
) -> Option<GeneratedQuest> {
    let objective = QuestObjective::ReviveDelver {
        actor_id: format!("{id}_delver"),
        actor_name: spec.target_label.trim().to_string(),
        delver,
    };
    commission_with_objective(spec, floor_number, content, &[], id, objective)
}

pub(super) fn place_actor(
    floor: &mut GeneratedFloor,
    content: &ContentPack,
    actor_id: &str,
    actor_name: &str,
    delver: Option<&RescuedDelver>,
) {
    let Some(index) = candidate_room_indices(floor).first().copied() else {
        return;
    };
    let health = &content.settings.combat.health_stat_id;
    let room_id = &floor.rooms[index].id;
    if let Some(delver) = delver {
        let npc = GeneratedNpcFlavor {
            name: actor_name.into(),
            inspect_text: delver.appearance.clone(),
            persona_notes: vec![delver.background.clone(), delver.persona.clone()],
            profiles: vec![delver.profile_id.clone()],
            recruitment_line: Some(delver.recruitment_line.clone()),
            ..Default::default()
        };
        let actor = super::materialize_npcs::build_floor_npc(
            floor.floor_number.max(1),
            room_id,
            &npc,
            &[],
            &[],
            content,
            Some(actor_id),
        );
        floor.actors.push(actor);
        return;
    }
    let max_hp = content
        .stats
        .actor
        .get(health)
        .map_or(1, |stat| stat.default.max(1));
    let mut actor = ActorDefinition {
        id: actor_id.into(),
        name: actor_name.into(),
        aliases: vec![actor_name.to_lowercase()],
        room_id: room_id.clone(),
        level: floor.floor_number.max(1),
        capabilities: vec![ActorCapability::Recoverable],
        ..Default::default()
    };
    actor.initial_stats.entry(health.clone()).or_insert(max_hp);
    floor.actors.push(actor);
}

pub(super) fn has_scripted_revival(state: &WorldState, revived_id: &str) -> bool {
    state.generated_world.quests.iter().any(|quest| {
        quest.status == QuestStatus::Active
            && matches!(&quest.objective, QuestObjective::ReviveDelver {
                actor_id, delver: Some(_), ..
            } if actor_id == revived_id)
    })
}

pub(crate) fn seed_corpse(state: &mut WorldState, content: &ContentPack, floor: &GeneratedFloor) {
    let target = state.generated_world.quests.iter().find_map(|quest| {
        if quest.target_floor == floor.floor_number
            && let QuestObjective::ReviveDelver { actor_id, .. } = &quest.objective
        {
            return floor.actors.iter().find(|actor| actor.id == *actor_id);
        }
        None
    });
    if let Some(actor) = target {
        let health = &content.settings.combat.health_stat_id;
        let hp = state.actor_stat(&actor.id, health);
        let _ = state.adjust_actor_stat(content, &actor.id, health, -hp);
        place_fallen_delver(
            state,
            &actor.id,
            &actor.name,
            &actor.room_id,
            floor.floor_number,
        );
    }
}

pub(super) fn progress_text(
    state: &WorldState,
    status: QuestStatus,
    actor_id: &str,
    actor_name: &str,
) -> String {
    if status == QuestStatus::Completed {
        format!("{actor_name} revived")
    } else if state.has_item(&corpse_item_id_for_actor(actor_id)) {
        format!("Bring {actor_name} to a surface altar for revival")
    } else {
        format!("Recover {actor_name}'s body")
    }
}
