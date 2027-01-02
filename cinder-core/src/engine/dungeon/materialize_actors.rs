use super::materialize::{FloorIds, humanize_label, non_empty, normalize_element};
use super::materialize_drops::{guardian_drops, regular_monster_drops};
use super::materialize_npcs::build_floor_npc;
use super::skeleton::{FloorRoomRole, FloorSkeleton};
use super::spec::{GeneratedFloorSpec, GeneratedGuardianFlavor, GeneratedMonsterFlavor};
use super::tactics::{ResolvedTacticalPlan, TacticalTag, ensure_solvable_resistance};
use crate::content::types::{
    ActorCapability, ActorCombatRole, ActorDefinition, ActorSkillAssignment, ContentPack,
    SkillCapability,
};
use std::collections::BTreeMap;

pub(super) struct FloorActorItemIds<'a> {
    pub monster_drops: &'a [String],
    pub merchant_stock: &'a [String],
    pub choice_rewards: &'a [Option<String>],
}

/// Materializes base floor actors (encounter squads, healers, wandering/recurring
/// NPC with branching story choices, and Floor Guardian). Dynamic AI party
/// escorts, totems, hazards, and waves are layered on by `materialize_tactics`.
pub(super) fn build_floor_actors(
    skeleton: &FloorSkeleton,
    spec: &GeneratedFloorSpec,
    ids: &FloorIds,
    plan: &ResolvedTacticalPlan,
    unlocked_damage_kinds: &[String],
    item_ids: FloorActorItemIds<'_>,
    content: &ContentPack,
) -> (Vec<ActorDefinition>, Vec<String>) {
    let mut actors = Vec::new();
    let mut respawnable = Vec::new();
    let encounter_rooms = skeleton.rooms_by_role(FloorRoomRole::Encounter);
    let f = ids.floor_number;
    let needs_squads = plan.has(TacticalTag::MultiEnemySquads)
        || plan.has(TacticalTag::CounterattackPack)
        || plan.has(TacticalTag::RoamingWarband);
    let allow_healers = plan.has(TacticalTag::FieldHealers);
    let encounter_count = encounter_rooms.len();
    for (idx, room) in encounter_rooms.iter().enumerate() {
        let squad_size = encounter_squad_size(f, idx, encounter_count, needs_squads);
        let flavors = select_squad_flavors(&spec.monsters, allow_healers, idx, squad_size, content);
        for (slot, flavor) in flavors.into_iter().enumerate() {
            let economic_drop_id = flavor
                .and_then(|selected| {
                    spec.monsters
                        .iter()
                        .position(|candidate| std::ptr::eq(candidate, selected))
                })
                .and_then(|index| item_ids.monster_drops.get(index))
                .map(String::as_str);
            let actor_id = if slot == 0 {
                format!("floor_{f}_mob_{}", idx + 1)
            } else {
                format!("floor_{f}_mob_{}_{}", idx + 1, slot + 1)
            };
            let mut monster = build_regular_monster(
                &actor_id,
                &room.room_id,
                f,
                flavor,
                economic_drop_id,
                unlocked_damage_kinds,
                content,
            );
            disambiguate_room_actor_name(&mut monster, &actors, &room.room_id);
            respawnable.push(actor_id);
            actors.push(monster);
        }
    }
    if spec.has_npc()
        && let Some(npc_room) = skeleton.room_by_role(FloorRoomRole::Npc)
    {
        actors.push(build_floor_npc(
            f,
            &npc_room.room_id,
            &spec.npc,
            item_ids.merchant_stock,
            item_ids.choice_rewards,
            content,
            None,
        ));
    }

    if let Some(guardian_room) = skeleton.room_by_role(FloorRoomRole::Guardian) {
        actors.push(build_guardian_actor(
            &ids.guardian_actor_id,
            &guardian_room.room_id,
            f,
            &spec.guardian,
            &ids.relic_item_id,
            unlocked_damage_kinds,
            content,
        ));
    }

    (actors, respawnable)
}

fn encounter_squad_size(
    floor: u32,
    encounter_idx: usize,
    encounter_count: usize,
    needs_squads: bool,
) -> usize {
    if !needs_squads || floor <= 1 {
        return 1;
    }
    let multi_rooms = ((floor - 1) as usize).min(encounter_count.div_ceil(2));
    if encounter_idx < multi_rooms { 2 } else { 1 }
}

fn is_healer_flavor(flavor: &GeneratedMonsterFlavor, content: &ContentPack) -> bool {
    content
        .actor_profile(&flavor.profile_id)
        .is_some_and(|profile| {
            profile
                .combat
                .as_ref()
                .is_some_and(|combat| combat.role == ActorCombatRole::Healer)
                || profile
                    .capabilities
                    .contains(&ActorCapability::CombatHealer)
        })
}

fn find_healer_flavor<'a>(
    monsters: &'a [GeneratedMonsterFlavor],
    content: &ContentPack,
) -> Option<&'a GeneratedMonsterFlavor> {
    monsters.iter().find(|m| is_healer_flavor(m, content))
}

fn select_squad_flavors<'a>(
    monsters: &'a [GeneratedMonsterFlavor],
    allow_healers: bool,
    encounter_idx: usize,
    squad_size: usize,
    content: &ContentPack,
) -> Vec<Option<&'a GeneratedMonsterFlavor>> {
    if monsters.is_empty() {
        return vec![None; squad_size];
    }
    let non_healers: Vec<&GeneratedMonsterFlavor> = monsters
        .iter()
        .filter(|m| !is_healer_flavor(m, content))
        .collect();
    let primary_pool = if non_healers.is_empty() {
        monsters.iter().collect::<Vec<_>>()
    } else {
        non_healers
    };
    let primary = primary_pool[encounter_idx % primary_pool.len()];
    if squad_size == 1 {
        if allow_healers
            && encounter_idx == 1
            && let Some(healer) = find_healer_flavor(monsters, content)
        {
            return vec![Some(healer)];
        }
        return vec![Some(primary)];
    }
    let healer = allow_healers
        .then(|| find_healer_flavor(monsters, content))
        .flatten();
    let partner = if let Some(healer_flavor) = healer
        && encounter_idx.is_multiple_of(2)
    {
        healer_flavor
    } else {
        monsters
            .iter()
            .find(|m| m.name != primary.name && (allow_healers || !is_healer_flavor(m, content)))
            .unwrap_or(primary)
    };
    vec![Some(primary), Some(partner)]
}

fn disambiguate_room_actor_name(
    actor: &mut ActorDefinition,
    existing: &[ActorDefinition],
    room_id: &str,
) {
    let clash = existing
        .iter()
        .any(|other| other.room_id == room_id && other.name.eq_ignore_ascii_case(&actor.name));
    if clash {
        actor.name = format!("Feral {}", actor.name);
    }
}

fn build_regular_monster(
    actor_id: &str,
    room_id: &str,
    floor: u32,
    flavor: Option<&GeneratedMonsterFlavor>,
    economic_drop_id: Option<&str>,
    unlocked_damage_kinds: &[String],
    content: &ContentPack,
) -> ActorDefinition {
    let f = floor as i32;
    let requested_profile = flavor
        .map(|monster| monster.profile_id.trim())
        .and_then(|profile_id| content.actor_profile(profile_id))
        .filter(|profile| profile.combat.is_some())
        .or_else(|| content.default_combat_actor_profile());
    let name = flavor
        .map(|m| humanize_label(&m.name, "Dungeon Stalker"))
        .unwrap_or_else(|| "Dungeon Stalker".to_string());
    let inspect_text = flavor
        .map(|m| {
            non_empty(
                &m.inspect_text,
                "A hostile dungeon creature watching your approach.",
            )
        })
        .unwrap_or_else(|| "A hostile dungeon creature watching your approach.".to_string());

    let mut resistances = BTreeMap::new();
    if let Some(m) = flavor {
        let weak = normalize_element(&m.weakness);
        resistances.insert(weak.to_string(), -(4 + f));
        if let Some(res) = ensure_solvable_resistance(
            weak,
            m.resistance.as_deref().map(normalize_element),
            unlocked_damage_kinds,
        ) {
            resistances.insert(res, 3 + f);
        }
    }

    let mut drops = regular_monster_drops(floor, content);
    if let Some(item_id) = economic_drop_id {
        drops.insert(
            item_id.to_string(),
            crate::content::types::DropSpec::Always(1),
        );
    }

    let mut actor = ActorDefinition {
        id: actor_id.to_string(),
        name,
        room_id: room_id.to_string(),
        level: floor,
        profiles: requested_profile
            .map(|profile| vec![profile.id.clone()])
            .unwrap_or_default(),
        tags: vec![format!("floor_{floor}")],
        inspect_text,
        drops,
        resistances,
        attack_interval_minutes: None,
        ..Default::default()
    };
    content.apply_actor_profiles(&mut actor);
    actor
}

fn build_guardian_actor(
    actor_id: &str,
    room_id: &str,
    floor: u32,
    guardian: &GeneratedGuardianFlavor,
    relic_item_id: &str,
    unlocked_damage_kinds: &[String],
    content: &ContentPack,
) -> ActorDefinition {
    let f = floor as i32;
    let mut initial_stats = BTreeMap::new();
    initial_stats.insert(content.settings.combat.health_stat_id.clone(), 36 + 14 * f);
    initial_stats.insert(content.settings.combat.attack_stat_id.clone(), 8 + 3 * f);
    initial_stats.insert(content.settings.combat.defense_stat_id.clone(), 4 + f);

    let mut resistances = BTreeMap::new();
    let weak = normalize_element(&guardian.weakness);
    resistances.insert(weak.to_string(), -(5 + f));
    if let Some(res) = ensure_solvable_resistance(
        weak,
        guardian.resistance.as_deref().map(normalize_element),
        unlocked_damage_kinds,
    ) {
        resistances.insert(res, 4 + f);
    }

    let drops = guardian_drops(floor, relic_item_id, content);

    let skills = if let Some(skill) = content.skill_with_capability(SkillCapability::PrimaryAttack)
    {
        vec![ActorSkillAssignment::Id(skill.id.clone())]
    } else {
        Vec::new()
    };
    ActorDefinition {
        id: actor_id.to_string(),
        name: non_empty(&guardian.name, &format!("Floor {floor} Guardian")),
        room_id: room_id.to_string(),
        level: floor + 1,
        initial_stats,
        tags: vec![
            "guardian".to_string(),
            "boss".to_string(),
            format!("floor_{floor}"),
        ],
        capabilities: vec![ActorCapability::MajorEnemy],
        inspect_text: non_empty(
            &guardian.inspect_text,
            "A formidable Floor Guardian blocking the stairs downward.",
        ),
        attackable: true,
        initial_hostile: true,
        xp_drop: 60 + 25 * floor,
        drops,
        resistances,
        skills,
        attack_interval_minutes: None,
        ..Default::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::test_fixtures::minimal_test_pack;

    #[test]
    fn generated_monster_uses_pack_authored_combat_profile() {
        let content = minimal_test_pack();
        let flavor = GeneratedMonsterFlavor {
            name: "Test Mender".to_string(),
            inspect_text: "A synthetic healer.".to_string(),
            profile_id: "combat_healer".to_string(),
            weakness: "fire".to_string(),
            resistance: None,
            economic_drop: None,
        };

        let actor = build_regular_monster(
            "test-mender",
            "lounge",
            3,
            Some(&flavor),
            Some("test-remnant"),
            &[],
            &content,
        );

        assert_eq!(actor.profiles, ["combat_healer"]);
        assert_eq!(
            actor.initial_stats[&content.settings.combat.health_stat_id],
            28
        );
        assert_eq!(actor.xp_drop, 51);
        assert!(actor.has_capability(ActorCapability::CombatHealer));
        assert!(actor.drops.contains_key("test-remnant"));
    }
}
