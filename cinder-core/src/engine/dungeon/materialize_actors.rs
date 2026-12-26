use super::materialize::{FloorIds, non_empty, normalize_element};
use super::skeleton::{FloorRoomRole, FloorSkeleton};
use super::spec::{
    GeneratedFloorSpec, GeneratedGuardianFlavor, GeneratedMonsterFlavor, GeneratedNpcFlavor,
};
use crate::content::types::{
    ActorDefinition, ActorPromptContext, ActorSkillAssignment, ActorSkillConfig, ContentPack,
    DropSpec, Interaction, PackMessage,
};
use crate::engine::narrative::NarrativeLineKind;
use std::collections::BTreeMap;

/// Materializes all floor actors (encounter squads, healers, roamers,
/// wandering NPC, Floor Guardian, and deeper Guardian escorts).
pub(super) fn build_floor_actors(
    skeleton: &FloorSkeleton,
    spec: &GeneratedFloorSpec,
    ids: &FloorIds,
    content: &ContentPack,
) -> (Vec<ActorDefinition>, Vec<String>) {
    let mut actors = Vec::new();
    let mut respawnable = Vec::new();
    let encounter_rooms = skeleton.rooms_by_role(FloorRoomRole::Encounter);
    let f = ids.floor_number;
    let mut roamers_remaining = roamer_quota(f);

    for (idx, room) in encounter_rooms.iter().enumerate() {
        let squad_size = encounter_squad_size(f, idx);
        let flavors = select_squad_flavors(&spec.monsters, f, idx, squad_size);
        let can_roam = squad_size == 1 && roamers_remaining > 0;
        for (slot, flavor) in flavors.into_iter().enumerate() {
            let actor_id = if slot == 0 {
                format!("floor_{f}_mob_{}", idx + 1)
            } else {
                format!("floor_{f}_mob_{}_{}", idx + 1, slot + 1)
            };
            let is_healer = flavor.is_some_and(is_healer_flavor);
            let is_roamer = can_roam && slot == 0 && !is_healer;
            if is_roamer {
                roamers_remaining -= 1;
            }
            let mut monster =
                build_regular_monster(&actor_id, &room.room_id, f, flavor, is_roamer, content);
            disambiguate_room_actor_name(&mut monster, &actors, &room.room_id);
            respawnable.push(actor_id);
            actors.push(monster);
        }
    }

    if let Some(npc_room) = skeleton.room_by_role(FloorRoomRole::Npc) {
        actors.push(build_wandering_npc(
            f,
            &npc_room.room_id,
            &spec.npc,
            content,
        ));
    }

    if let Some(guardian_room) = skeleton.room_by_role(FloorRoomRole::Guardian) {
        actors.push(build_guardian_actor(
            &ids.guardian_actor_id,
            &guardian_room.room_id,
            f,
            &spec.guardian,
            &ids.relic_item_id,
            content,
        ));
        if f >= 4 {
            let escort_flavor = find_healer_flavor(&spec.monsters)
                .or_else(|| spec.monsters.iter().find(|m| m.archetype == "caster"))
                .or_else(|| spec.monsters.first());
            let mut escort = build_regular_monster(
                &format!("floor_{f}_guardian_escort"),
                &guardian_room.room_id,
                f,
                escort_flavor,
                false,
                content,
            );
            disambiguate_room_actor_name(&mut escort, &actors, &guardian_room.room_id);
            actors.push(escort);
        }
    }

    (actors, respawnable)
}

fn encounter_squad_size(floor: u32, encounter_idx: usize) -> usize {
    let multi_rooms = match floor {
        1 => 0,
        2 => 1,
        3 => 2,
        _ => 3,
    };
    if encounter_idx < multi_rooms { 2 } else { 1 }
}

fn roamer_quota(floor: u32) -> usize {
    match floor {
        1 => 0,
        2 | 3 => 1,
        _ => 2,
    }
}

fn is_healer_flavor(flavor: &GeneratedMonsterFlavor) -> bool {
    flavor.archetype.trim().eq_ignore_ascii_case("healer")
}

fn find_healer_flavor(monsters: &[GeneratedMonsterFlavor]) -> Option<&GeneratedMonsterFlavor> {
    monsters.iter().find(|m| is_healer_flavor(m))
}

fn select_squad_flavors<'a>(
    monsters: &'a [GeneratedMonsterFlavor],
    floor: u32,
    encounter_idx: usize,
    squad_size: usize,
) -> Vec<Option<&'a GeneratedMonsterFlavor>> {
    if monsters.is_empty() {
        return vec![None; squad_size];
    }
    let non_healers: Vec<&GeneratedMonsterFlavor> =
        monsters.iter().filter(|m| !is_healer_flavor(m)).collect();
    let primary_pool = if non_healers.is_empty() {
        monsters.iter().collect::<Vec<_>>()
    } else {
        non_healers
    };
    let primary = primary_pool[encounter_idx % primary_pool.len()];
    if squad_size == 1 {
        return vec![Some(primary)];
    }
    let healer = (floor >= 3).then(|| find_healer_flavor(monsters)).flatten();
    let partner = if let Some(healer_flavor) = healer
        && encounter_idx % 2 == 0
    {
        healer_flavor
    } else {
        monsters
            .iter()
            .find(|m| m.name != primary.name)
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
    is_roamer: bool,
    content: &ContentPack,
) -> ActorDefinition {
    let f = floor as i32;
    let archetype = flavor
        .map(|m| m.archetype.trim().to_ascii_lowercase())
        .unwrap_or_else(|| "skirmisher".to_string());
    let (hp, atk, def, xp) = match archetype.as_str() {
        "brute" => (20 + 7 * f, 6 + 2 * f, 3 + f, 24 + 10 * floor),
        "caster" => (12 + 4 * f, 7 + 3 * f, 1 + f / 2, 22 + 9 * floor),
        "healer" => (13 + 5 * f, 4 + 2 * f, 2 + f / 2, 24 + 9 * floor),
        _ => (14 + 5 * f, 5 + 2 * f, 1 + f / 2, 18 + 8 * floor),
    };
    let name = flavor
        .map(|m| non_empty(&m.name, "Dungeon Stalker"))
        .unwrap_or_else(|| "Dungeon Stalker".to_string());
    let inspect_text = flavor
        .map(|m| {
            non_empty(
                &m.inspect_text,
                "A hostile dungeon creature watching your approach.",
            )
        })
        .unwrap_or_else(|| "A hostile dungeon creature watching your approach.".to_string());

    let mut initial_stats = BTreeMap::new();
    initial_stats.insert(content.settings.combat.health_stat_id.clone(), hp);
    initial_stats.insert(content.settings.combat.attack_stat_id.clone(), atk);
    initial_stats.insert(content.settings.combat.defense_stat_id.clone(), def);

    let mut resistances = BTreeMap::new();
    if let Some(m) = flavor {
        let weak = normalize_element(&m.weakness);
        resistances.insert(weak.to_string(), -(4 + f));
        if let Some(res) = m.resistance.as_deref().map(normalize_element)
            && res != weak
        {
            resistances.insert(res.to_string(), 3 + f);
        }
    }

    let drops = regular_monster_drops(floor, content);

    let mut skills = Vec::new();
    if content.skill("strike").is_some() {
        skills.push(ActorSkillAssignment::Id("strike".to_string()));
    }
    if archetype == "healer" && content.skill("heal").is_some() {
        skills.push(ActorSkillAssignment::Configured(ActorSkillConfig {
            id: "heal".to_string(),
            power: Some(4 + 2 * f),
            level: None,
            narration_key: Some("combat.hostile_heal".to_string()),
        }));
    }

    let mut tags = vec!["monster".to_string(), format!("floor_{floor}")];
    if archetype == "healer" {
        tags.push("healer".to_string());
    }
    if is_roamer {
        tags.push("roamer".to_string());
    }

    ActorDefinition {
        id: actor_id.to_string(),
        name,
        room_id: room_id.to_string(),
        level: floor,
        initial_stats,
        tags,
        inspect_text,
        attackable: true,
        initial_hostile: true,
        xp_drop: xp,
        drops,
        resistances,
        skills,
        attack_interval_minutes: None,
        ..Default::default()
    }
}

fn regular_monster_drops(floor: u32, content: &ContentPack) -> BTreeMap<String, DropSpec> {
    let mut drops = BTreeMap::new();
    if floor >= 3 && content.item("greater_magic_stone").is_some() {
        drops.insert("greater_magic_stone".to_string(), DropSpec::Always(1));
    } else if content.item("magic_stone").is_some() {
        drops.insert("magic_stone".to_string(), DropSpec::Always(1));
    }
    if content.item("herb_draught").is_some() {
        drops.insert(
            "herb_draught".to_string(),
            DropSpec::Chance(crate::content::types::DropChanceSpec {
                count: 1,
                chance_percent: 35,
            }),
        );
    }
    drops
}

fn build_guardian_actor(
    actor_id: &str,
    room_id: &str,
    floor: u32,
    guardian: &GeneratedGuardianFlavor,
    relic_item_id: &str,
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
    if let Some(res) = guardian.resistance.as_deref().map(normalize_element)
        && res != weak
    {
        resistances.insert(res.to_string(), 4 + f);
    }

    let mut drops = BTreeMap::new();
    drops.insert(relic_item_id.to_string(), DropSpec::Always(1));
    if content.item("greater_magic_stone").is_some() {
        drops.insert("greater_magic_stone".to_string(), DropSpec::Always(1));
    } else if content.item("magic_stone").is_some() {
        drops.insert("magic_stone".to_string(), DropSpec::Always(2));
    }
    if content.item("mana_crystal").is_some() {
        drops.insert("mana_crystal".to_string(), DropSpec::Always(1));
    }

    let skills = if content.skill("strike").is_some() {
        vec![ActorSkillAssignment::Id("strike".to_string())]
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

fn build_wandering_npc(
    floor: u32,
    room_id: &str,
    npc: &GeneratedNpcFlavor,
    content: &ContentPack,
) -> ActorDefinition {
    let mut initial_stats = BTreeMap::new();
    initial_stats.insert(content.settings.combat.health_stat_id.clone(), 30);
    let name = non_empty(&npc.name, "Wandering Delver");
    let greeting = non_empty(
        &npc.greeting,
        "Stay sharp down here, adventurer. Watch for elemental weaknesses.",
    );
    ActorDefinition {
        id: format!("floor_{floor}_npc"),
        name: name.clone(),
        room_id: room_id.to_string(),
        level: floor,
        initial_stats,
        tags: vec!["npc".to_string(), format!("floor_{floor}")],
        inspect_text: non_empty(
            &npc.inspect_text,
            "A weathered dungeon explorer resting by lantern light.",
        ),
        attackable: false,
        initial_hostile: false,
        prompt_context: ActorPromptContext {
            character_notes: npc.persona_notes.clone(),
            response_notes: vec![
                "Speak briefly and warmly in 1-2 sentences like a fellow JRPG dungeon explorer."
                    .to_string(),
            ],
            ..Default::default()
        },
        interactions: vec![Interaction {
            id: "greet".to_string(),
            label: format!("Speak with {name}"),
            lines: vec![PackMessage::styled(
                NarrativeLineKind::Speech,
                format!("{name}: \"{greeting}\""),
            )],
            repeatable: true,
            ..Default::default()
        }],
        ..Default::default()
    }
}

#[cfg(test)]
mod tests {
    use crate::content::types::{SkillDefinition, SkillKind};
    use crate::engine::dungeon::{
        DungeonFloorRequest, GeneratedFloor, build_floor_skeleton, fallback_floor_spec,
        materialize_floor,
    };
    use crate::engine::test_fixtures::minimal_test_pack;
    use std::collections::BTreeMap;

    #[test]
    fn deeper_floors_scale_size_multi_enemy_squads_healers_roamers_and_guardian_escorts() {
        let mut pack = minimal_test_pack();
        pack.skills.skills.push(SkillDefinition {
            id: "strike".to_string(),
            label: "Strike".to_string(),
            kind: Some(SkillKind::Attack),
            ..Default::default()
        });
        pack.skills.skills.push(SkillDefinition {
            id: "heal".to_string(),
            label: "Heal".to_string(),
            kind: Some(SkillKind::Heal),
            ..Default::default()
        });
        pack.skill_index = pack
            .skills
            .skills
            .iter()
            .enumerate()
            .map(|(i, s)| (s.id.clone(), i))
            .collect();

        let build_floor = |floor: u32| {
            let skel = build_floor_skeleton(floor, 42);
            let req = DungeonFloorRequest::from_skeleton(&skel, floor, "en", "Test", Vec::new());
            let spec = fallback_floor_spec(&req);
            materialize_floor(&skel, &spec, &pack)
        };

        let f1 = build_floor(1);
        let f2 = build_floor(2);
        let f3 = build_floor(3);
        let f4 = build_floor(4);

        assert_eq!(f1.rooms.len(), 7);
        assert_eq!(f2.rooms.len(), 9);
        assert_eq!(f3.rooms.len(), 10);
        assert_eq!(f4.rooms.len(), 11);

        assert!(
            f2.rooms
                .iter()
                .find(|r| r.id == f2.entrance_room_id)
                .unwrap()
                .safe
        );
        assert!(
            f2.rooms
                .iter()
                .find(|r| r.id == "floor_2_npc")
                .unwrap()
                .safe
        );

        let count_roamers = |f: &GeneratedFloor| {
            f.actors
                .iter()
                .filter(|a| a.tags.iter().any(|t| t == "roamer"))
                .count()
        };
        assert_eq!(count_roamers(&f1), 0);
        assert_eq!(count_roamers(&f2), 1);
        assert_eq!(count_roamers(&f4), 2);

        let max_mobs_in_room = |floor: &GeneratedFloor| -> usize {
            let mut counts = BTreeMap::<&str, usize>::new();
            for a in &floor.actors {
                if a.attackable {
                    *counts.entry(a.room_id.as_str()).or_default() += 1;
                }
            }
            counts.into_values().max().unwrap_or(0)
        };
        assert_eq!(max_mobs_in_room(&f1), 1);
        assert_eq!(max_mobs_in_room(&f2), 2);
        assert_eq!(max_mobs_in_room(&f3), 2);

        let f3_healers: Vec<_> = f3
            .actors
            .iter()
            .filter(|a| a.tags.iter().any(|t| t == "healer"))
            .collect();
        assert!(!f3_healers.is_empty());
        assert!(f3_healers.iter().all(|h| h.skill("heal").is_some()));

        let f4_guardian_room_hostiles: Vec<_> = f4
            .actors
            .iter()
            .filter(|a| a.room_id == f4.guardian_room_id && a.attackable)
            .collect();
        assert_eq!(f4_guardian_room_hostiles.len(), 2);
        assert!(
            !f4.respawnable_actor_ids
                .contains(&"floor_4_guardian_escort".to_string())
        );
    }
}
