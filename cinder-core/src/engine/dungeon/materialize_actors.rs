use super::materialize::{FloorIds, non_empty, normalize_element};
use super::skeleton::{FloorRoomRole, FloorSkeleton};
use super::spec::{
    GeneratedFloorSpec, GeneratedGuardianFlavor, GeneratedMonsterFlavor, GeneratedNpcFlavor,
    GeneratedStoryChoice,
};
use super::tactics::{ResolvedTacticalPlan, TacticalTag, ensure_solvable_resistance};
use crate::content::types::{
    ActorDefinition, ActorPromptContext, ActorSkillAssignment, ActorSkillConfig, Condition,
    ContentPack, DropSpec, Interaction, PackMessage, SkillAutonomousAction, WorldEffect,
};
use crate::engine::narrative::NarrativeLineKind;
use std::collections::BTreeMap;

/// Materializes base floor actors (encounter squads, healers, wandering/recurring
/// NPC with branching story choices, and Floor Guardian). Dynamic AI party
/// escorts, totems, hazards, and waves are layered on by `materialize_tactics`.
pub(super) fn build_floor_actors(
    skeleton: &FloorSkeleton,
    spec: &GeneratedFloorSpec,
    ids: &FloorIds,
    plan: &ResolvedTacticalPlan,
    unlocked_damage_kinds: &[String],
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
    for (idx, room) in encounter_rooms.iter().enumerate() {
        let squad_size = encounter_squad_size(f, idx, needs_squads);
        let flavors = select_squad_flavors(&spec.monsters, allow_healers, idx, squad_size);
        for (slot, flavor) in flavors.into_iter().enumerate() {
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
                unlocked_damage_kinds,
                content,
            );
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
            unlocked_damage_kinds,
            content,
        ));
    }

    (actors, respawnable)
}

fn encounter_squad_size(floor: u32, encounter_idx: usize, needs_squads: bool) -> usize {
    if !needs_squads {
        return 1;
    }
    let multi_rooms = match floor {
        0 | 1 => 0,
        2 => 1,
        3 => 2,
        _ => 3,
    };
    if encounter_idx < multi_rooms { 2 } else { 1 }
}

fn is_healer_flavor(flavor: &GeneratedMonsterFlavor) -> bool {
    flavor.archetype.trim().eq_ignore_ascii_case("healer")
}

fn find_healer_flavor(monsters: &[GeneratedMonsterFlavor]) -> Option<&GeneratedMonsterFlavor> {
    monsters.iter().find(|m| is_healer_flavor(m))
}

fn select_squad_flavors<'a>(
    monsters: &'a [GeneratedMonsterFlavor],
    allow_healers: bool,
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
        if allow_healers
            && encounter_idx == 1
            && let Some(healer) = find_healer_flavor(monsters)
        {
            return vec![Some(healer)];
        }
        return vec![Some(primary)];
    }
    let healer = allow_healers
        .then(|| find_healer_flavor(monsters))
        .flatten();
    let partner = if let Some(healer_flavor) = healer
        && encounter_idx % 2 == 0
    {
        healer_flavor
    } else {
        monsters
            .iter()
            .find(|m| m.name != primary.name && (allow_healers || !is_healer_flavor(m)))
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
    unlocked_damage_kinds: &[String],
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
        if let Some(res) = ensure_solvable_resistance(
            weak,
            m.resistance.as_deref().map(normalize_element),
            unlocked_damage_kinds,
        ) {
            resistances.insert(res, 3 + f);
        }
    }

    let drops = regular_monster_drops(floor, content);

    let mut skills = Vec::new();
    if let Some(skill) = content.skill_with_autonomous_action(SkillAutonomousAction::Strike) {
        skills.push(ActorSkillAssignment::Id(skill.id.clone()));
    }
    if archetype == "healer"
        && let Some(skill) = content.skill_with_autonomous_action(SkillAutonomousAction::Heal)
    {
        skills.push(ActorSkillAssignment::Configured(ActorSkillConfig {
            id: skill.id.clone(),
            power: Some(4 + 2 * f),
            narration_key: Some("combat.hostile_heal".to_string()),
            ..Default::default()
        }));
    }

    let mut tags = vec!["monster".to_string(), format!("floor_{floor}")];
    if archetype == "healer" {
        tags.push("healer".to_string());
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

    let skills =
        if let Some(skill) = content.skill_with_autonomous_action(SkillAutonomousAction::Strike) {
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
    let actor_id = format!("floor_{floor}_npc");
    let mut initial_stats = BTreeMap::new();
    initial_stats.insert(content.settings.combat.health_stat_id.clone(), 30);
    let name = non_empty(&npc.name, "Wandering Delver");
    let greeting = non_empty(
        &npc.greeting,
        "Stay sharp down here, adventurer. Watch for elemental weaknesses.",
    );

    let mut tags = vec!["npc".to_string(), format!("floor_{floor}")];
    let memory_id = npc
        .recurring_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.to_ascii_lowercase());
    if let Some(ref rec_id) = memory_id {
        tags.push(rec_id.clone());
    }
    let canonical_id = memory_id.as_deref().unwrap_or(actor_id.as_str());

    let mut interactions = vec![Interaction {
        id: "greet".to_string(),
        label: format!("Speak with {name}"),
        lines: vec![PackMessage::styled(
            NarrativeLineKind::Speech,
            format!("{name}: \"{greeting}\""),
        )],
        repeatable: true,
        ..Default::default()
    }];

    for (idx, choice) in npc.choices.iter().take(2).enumerate() {
        if let Some(interaction) = build_story_choice_interaction(
            floor,
            idx,
            &actor_id,
            canonical_id,
            &name,
            choice,
            content,
        ) {
            interactions.push(interaction);
        }
    }

    let inspect_text = non_empty(
        &npc.inspect_text,
        "A weathered dungeon explorer resting by lantern light.",
    );
    ActorDefinition {
        id: actor_id,
        name,
        room_id: room_id.to_string(),
        level: floor,
        initial_stats,
        tags,
        appearance: Some(inspect_text.clone()),
        memory_id,
        inspect_text,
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
        interactions,
        ..Default::default()
    }
}

fn build_story_choice_interaction(
    floor: u32,
    idx: usize,
    npc_actor_id: &str,
    canonical_npc_id: &str,
    npc_name: &str,
    choice: &GeneratedStoryChoice,
    content: &ContentPack,
) -> Option<Interaction> {
    let label = choice.label.trim();
    if label.is_empty() {
        return None;
    }
    let id = non_empty(&choice.id, &format!("choice_{floor}_{idx}"));
    let flag = non_empty(&choice.story_flag, &format!("floor_{floor}_{id}"));
    let mut when = vec![Condition::Not(Box::new(Condition::StoryVar(flag.clone())))];
    let mut effects = vec![WorldEffect::SetStoryVar {
        key: flag.clone(),
        value: "true".to_string(),
        messages: Vec::new(),
    }];

    let deed = non_empty(&choice.deed_summary, &format!("{label} ({npc_name})"));
    effects.push(WorldEffect::SetStoryVar {
        key: format!("choice_deed:{flag}"),
        value: deed.clone(),
        messages: Vec::new(),
    });
    effects.push(WorldEffect::SetStoryVar {
        key: format!("choice_memory:{canonical_npc_id}:{flag}"),
        value: deed,
        messages: Vec::new(),
    });

    if let Some(cost_item) = choice
        .cost_item
        .as_deref()
        .map(str::trim)
        .filter(|id| !id.is_empty() && content.item(id).is_some())
    {
        when.push(Condition::Carries(cost_item.to_string()));
        effects.push(WorldEffect::ConsumeItem {
            item_id: cost_item.to_string(),
        });
    }
    if let Some(reward_item) = choice
        .reward_item
        .as_deref()
        .map(str::trim)
        .filter(|id| !id.is_empty() && content.item(id).is_some())
    {
        effects.push(WorldEffect::AcquireItem {
            item_id: reward_item.to_string(),
            from_actor_id: Some(npc_actor_id.to_string()),
        });
    }
    if let Some(gold) = choice.reward_gold.filter(|&g| g > 0)
        && let Some(currency) = content.settings.currency.as_ref()
    {
        effects.push(WorldEffect::AdjustActorStat {
            actor_id: content.settings.combat.player_actor_id.clone(),
            stat: currency.stat_id.clone(),
            delta: gold.min(100),
        });
    }
    if choice.join_as_ally {
        effects.push(WorldEffect::ConvertActorToAlly {
            actor_id: npc_actor_id.to_string(),
            follows_player: true,
            messages: Vec::new(),
        });
    }

    let response = non_empty(
        &choice.response_line,
        &format!("{npc_name} nods solemnly and remembers your choice."),
    );
    Some(Interaction {
        id,
        label: label.to_string(),
        when,
        lines: vec![PackMessage::styled(NarrativeLineKind::Narration, response)],
        effects,
        repeatable: false,
        ..Default::default()
    })
}
