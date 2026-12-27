use super::materialize::FloorIds;
use super::materialize_tactics_builders::{
    build_counterattack_party, build_guardian_bodyguard, build_guardian_court_party,
    build_guardian_phase_shift, build_hp_hazard_item, build_mp_hazard_item,
    build_offstage_minion_template, build_reinforcement_wave, build_symbiotic_totem,
    build_totem_backlash_hook,
};
use super::skeleton::{FloorRoomRole, FloorSkeleton};
use super::spec::GeneratedFloorSpec;
use super::tactics::{ResolvedTacticalPlan, TacticalTag};
use crate::content::types::{
    ActorCapability, ActorDefinition, ActorMovementRulesDefinition, ActorSkillAssignment,
    ActorSkillConfig, ContentPack, ItemDefinition, MovementOrderDefinition, PartyController,
    PartyDefinition, RoomDefinition, SkillCapability, WaveControllerDefinition,
};
use serde_json::Value;
use std::collections::BTreeMap;

/// Compiled engine-native tactical artifacts produced from a `ResolvedTacticalPlan`.
#[derive(Debug, Default)]
pub(super) struct MaterializedTactics {
    pub(super) extra_actors: Vec<ActorDefinition>,
    pub(super) extra_items: Vec<ItemDefinition>,
    pub(super) parties: Vec<PartyDefinition>,
    pub(super) movement_actors: BTreeMap<String, ActorMovementRulesDefinition>,
    pub(super) waves: Vec<WaveControllerDefinition>,
    pub(super) hooks: BTreeMap<String, Value>,
}

/// Compiles a validated `ResolvedTacticalPlan` onto the floor's actors, rooms,
/// AI parties, movement orders, hazards, waves, and hooks by reusing generic
/// engine combat mechanisms.
#[allow(clippy::too_many_arguments)]
pub(super) fn apply_tactical_plan(
    skeleton: &FloorSkeleton,
    spec: &GeneratedFloorSpec,
    ids: &FloorIds,
    plan: &ResolvedTacticalPlan,
    unlocked_damage_kinds: &[String],
    content: &ContentPack,
    actors: &mut [ActorDefinition],
    rooms: &mut [RoomDefinition],
) -> MaterializedTactics {
    let mut out = MaterializedTactics::default();
    let guardian_room_id = skeleton
        .room_by_role(FloorRoomRole::Guardian)
        .map(|r| r.room_id.as_str())
        .unwrap_or("");
    let encounter_room_ids: Vec<String> = skeleton
        .rooms_by_role(FloorRoomRole::Encounter)
        .into_iter()
        .map(|r| r.room_id.clone())
        .collect();

    apply_movement_motifs(plan, actors, &mut out);
    apply_party_motifs(ids, spec, plan, guardian_room_id, content, actors, &mut out);
    apply_hazard_motifs(
        ids,
        spec,
        plan,
        &encounter_room_ids,
        content,
        rooms,
        &mut out,
    );
    apply_boss_and_skill_motifs(
        ids,
        spec,
        plan,
        guardian_room_id,
        &encounter_room_ids,
        unlocked_damage_kinds,
        content,
        actors,
        &mut out,
    );
    out
}

fn apply_movement_motifs(
    plan: &ResolvedTacticalPlan,
    actors: &mut [ActorDefinition],
    out: &mut MaterializedTactics,
) {
    if plan.has(TacticalTag::RelentlessHunter)
        && let Some(mob) = actors.iter_mut().find(|a| {
            a.has_capability(ActorCapability::DungeonCombatant)
                && !a.has_capability(ActorCapability::CombatHealer)
                && !a.has_capability(ActorCapability::RelentlessHunter)
        })
    {
        add_tag_once(mob, "roamer");
        add_tag_once(mob, "hunter");
        mob.add_capability(ActorCapability::RelentlessHunter);
        out.movement_actors
            .insert(mob.id.clone(), movement_order("hunt", 3));
    }

    if plan.has(TacticalTag::RoamingPatrol)
        && let Some(mob) = actors.iter_mut().find(|a| {
            a.has_capability(ActorCapability::DungeonCombatant)
                && !a.has_capability(ActorCapability::CombatHealer)
                && !a.has_capability(ActorCapability::RelentlessHunter)
        })
    {
        add_tag_once(mob, "roamer");
        out.movement_actors
            .entry(mob.id.clone())
            .or_insert_with(|| movement_order("patrol", 3));
    }
}

fn apply_party_motifs(
    ids: &FloorIds,
    spec: &GeneratedFloorSpec,
    plan: &ResolvedTacticalPlan,
    guardian_room_id: &str,
    content: &ContentPack,
    actors: &mut [ActorDefinition],
    out: &mut MaterializedTactics,
) {
    let f = ids.floor_number;
    if plan.has(TacticalTag::BodyguardCourt) && !guardian_room_id.is_empty() {
        let guard_id = format!("floor_{f}_guardian_guard");
        out.extra_actors.push(build_guardian_bodyguard(
            &guard_id,
            guardian_room_id,
            f,
            spec,
            content,
        ));
        out.parties.push(build_guardian_court_party(
            f,
            &ids.guardian_actor_id,
            &guard_id,
            content,
        ));
    }

    let paired_rooms = find_multi_monster_rooms(actors);
    if plan.has(TacticalTag::CounterattackPack)
        && let Some((_, pair)) = paired_rooms.first()
    {
        if let Some(skill) = content.skill_with_capability(SkillCapability::PrimaryAttack) {
            out.parties
                .push(build_counterattack_party(f, pair, &skill.id));
        }
    }

    if plan.has(TacticalTag::RoamingWarband)
        && let Some((_, pair)) = paired_rooms.last()
        && !out.parties.iter().any(|p| p.members.contains(&pair[0]))
    {
        let (leader, follower) = (pair[0].clone(), pair[1].clone());
        if let Some(mob) = actors.iter_mut().find(|a| a.id == leader) {
            add_tag_once(mob, "roamer");
        }
        out.movement_actors
            .insert(leader.clone(), movement_order("patrol", 3));
        out.parties.push(PartyDefinition {
            id: format!("floor_{f}_warband"),
            controller: PartyController::Ai,
            leader: Some(leader.clone()),
            members: vec![leader.clone(), follower.clone()],
            directives: Vec::new(),
            initial_orders: BTreeMap::from([
                (leader, "patrol".to_string()),
                (follower, "follow".to_string()),
            ]),
            combat_rules: Vec::new(),
        });
    }
}

fn apply_hazard_motifs(
    ids: &FloorIds,
    spec: &GeneratedFloorSpec,
    plan: &ResolvedTacticalPlan,
    encounter_room_ids: &[String],
    content: &ContentPack,
    rooms: &mut [RoomDefinition],
    out: &mut MaterializedTactics,
) {
    let f = ids.floor_number;
    if plan.has(TacticalTag::RoomHazardHp)
        && let Some(room_id) = encounter_room_ids.first()
    {
        let item_id = format!("floor_{f}_hazard_hp");
        out.extra_items
            .push(build_hp_hazard_item(item_id.clone(), f, spec));
        if let Some(room) = rooms.iter_mut().find(|r| &r.id == room_id) {
            room.items.insert(item_id, 1);
        }
    }

    if plan.has(TacticalTag::RoomHazardMp)
        && content.stats.actor.contains_key("mp")
        && let Some(room_id) = encounter_room_ids.last()
    {
        let item_id = format!("floor_{f}_hazard_mp");
        out.extra_items
            .push(build_mp_hazard_item(item_id.clone(), f, spec));
        if let Some(room) = rooms.iter_mut().find(|r| &r.id == room_id) {
            room.items.insert(item_id, 1);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn apply_boss_and_skill_motifs(
    ids: &FloorIds,
    spec: &GeneratedFloorSpec,
    plan: &ResolvedTacticalPlan,
    guardian_room_id: &str,
    encounter_room_ids: &[String],
    unlocked_damage_kinds: &[String],
    content: &ContentPack,
    actors: &mut [ActorDefinition],
    out: &mut MaterializedTactics,
) {
    let f = ids.floor_number;
    if plan.has(TacticalTag::SymbioticTotem) && !guardian_room_id.is_empty() {
        let totem_id = format!("floor_{f}_totem");
        let backlash = 14 + (f as i32) * 5;
        out.extra_actors.push(build_symbiotic_totem(
            &totem_id,
            guardian_room_id,
            f,
            spec,
            content,
        ));
        out.hooks.insert(
            "actor.defeated".to_string(),
            build_totem_backlash_hook(&totem_id, ids, backlash),
        );
    }

    if plan.has(TacticalTag::ManaSiphonFoes)
        && let Some(skill) = content.skill_with_capability(SkillCapability::ResourceDrain)
    {
        assign_mana_siphon(actors, f, &skill.id);
    }
    if plan.has(TacticalTag::TelegraphedHeavy)
        && let Some(skill) = content.skill_with_capability(SkillCapability::TelegraphedAttack)
    {
        assign_telegraphed_cleave(actors, &ids.guardian_actor_id, f, &skill.id);
    }
    if plan.has(TacticalTag::BattlefieldSummoner)
        && let Some(skill) = content.skill_with_capability(SkillCapability::Summon)
    {
        let tpl_id = format!("floor_{f}_summon_tpl");
        out.extra_actors
            .push(build_offstage_minion_template(&tpl_id, f, spec, content));
        assign_call_minion(actors, &ids.guardian_actor_id, tpl_id, &skill.id);
    }
    if plan.has(TacticalTag::ReinforcementWave)
        && let Some(spawn_room) = encounter_room_ids.first()
    {
        let tpl_id = format!("floor_{f}_wave_raider");
        out.extra_actors
            .push(build_offstage_minion_template(&tpl_id, f, spec, content));
        out.waves.push(build_reinforcement_wave(
            f,
            &ids.guardian_actor_id,
            spawn_room,
            tpl_id,
        ));
    }
    if plan.has(TacticalTag::GuardianPhaseShift)
        && let Some(guardian) = actors.iter_mut().find(|a| a.id == ids.guardian_actor_id)
    {
        guardian.transformations.push(build_guardian_phase_shift(
            f,
            spec,
            unlocked_damage_kinds,
            content,
        ));
    }
}

fn assign_mana_siphon(actors: &mut [ActorDefinition], floor: u32, skill_id: &str) {
    let drain_amt = 3 + (floor as i32 / 2);
    if let Some(mob) = actors.iter_mut().find(|a| {
        a.has_capability(ActorCapability::DungeonCombatant)
            && !a.has_capability(ActorCapability::CombatHealer)
            && a.skill(skill_id).is_none()
    }) {
        mob.skills
            .push(ActorSkillAssignment::Configured(ActorSkillConfig {
                id: skill_id.to_string(),
                power: Some(drain_amt),
                stat: Some("mp".to_string()),
                narration_key: Some("combat.hostile_drain".to_string()),
                ..Default::default()
            }));
    }
}

fn assign_telegraphed_cleave(
    actors: &mut [ActorDefinition],
    guardian_id: &str,
    floor: u32,
    skill_id: &str,
) {
    if let Some(guardian) = actors.iter_mut().find(|a| a.id == guardian_id)
        && guardian.skill(skill_id).is_none()
    {
        guardian
            .skills
            .push(ActorSkillAssignment::Configured(ActorSkillConfig {
                id: skill_id.to_string(),
                power: Some(4 + floor as i32),
                narration_key: Some("combat.hostile_telegraph".to_string()),
                ..Default::default()
            }));
    }
}

fn assign_call_minion(
    actors: &mut [ActorDefinition],
    guardian_id: &str,
    tpl_id: String,
    skill_id: &str,
) {
    if let Some(guardian) = actors.iter_mut().find(|a| a.id == guardian_id)
        && guardian.skill(skill_id).is_none()
    {
        guardian
            .skills
            .push(ActorSkillAssignment::Configured(ActorSkillConfig {
                id: skill_id.to_string(),
                template_id: Some(tpl_id),
                max_active: Some(2),
                narration_key: Some("combat.hostile_summon".to_string()),
                ..Default::default()
            }));
    }
}

fn add_tag_once(actor: &mut ActorDefinition, tag: &str) {
    if !actor.tags.iter().any(|t| t == tag) {
        actor.tags.push(tag.to_string());
    }
}

fn movement_order(token: &str, cadence_ticks: u32) -> ActorMovementRulesDefinition {
    ActorMovementRulesDefinition {
        order: Some(MovementOrderDefinition {
            token: token.to_string(),
            cadence_ticks,
            ..Default::default()
        }),
        ..Default::default()
    }
}

fn find_multi_monster_rooms(actors: &[ActorDefinition]) -> Vec<(String, Vec<String>)> {
    let mut by_room: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for actor in actors {
        if actor.has_capability(ActorCapability::DungeonCombatant) {
            by_room
                .entry(actor.room_id.clone())
                .or_default()
                .push(actor.id.clone());
        }
    }
    by_room
        .into_iter()
        .filter(|(_, ids)| ids.len() >= 2)
        .collect()
}
