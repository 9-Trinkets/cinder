use super::materialize::{FloorIds, normalize_element};
use super::spec::GeneratedFloorSpec;
use super::tactics::ensure_solvable_resistance;
use crate::content::types::{
    ActorDefinition, ActorSkillAssignment, ActorSkillConfig, ActorSpawnScheduleDefinition,
    ActorTransformation, Condition, ContentPack, HazardTargets, HazardTriggerMode, ItemDefinition,
    ItemHazardDefinition, ItemKind, PartyCombatDecisionRule, PartyController,
    PartyDecisionCondition, PartyDecisionTier, PartyDefinition, PartyReactionAction,
    PartyReactionCooldown, PartyReactionWindow, PartyTargetSelection, TransformationTrigger,
    WaveClock, WaveControllerDefinition, WaveDefinition,
};
use serde_json::{Value, json};
use std::collections::BTreeMap;

pub(super) fn build_guardian_bodyguard(
    actor_id: &str,
    room_id: &str,
    floor: u32,
    spec: &GeneratedFloorSpec,
    content: &ContentPack,
) -> ActorDefinition {
    let f = floor as i32;
    let mut stats = BTreeMap::new();
    stats.insert(content.settings.combat.health_stat_id.clone(), 18 + 6 * f);
    stats.insert(content.settings.combat.attack_stat_id.clone(), 5 + 2 * f);
    stats.insert(content.settings.combat.defense_stat_id.clone(), 4 + f);
    let mut skills = Vec::new();
    if let Some(skill) =
        content.skill_with_autonomous_action(crate::content::types::SkillAutonomousAction::Strike)
    {
        skills.push(ActorSkillAssignment::Id(skill.id.clone()));
    }
    if let Some(skill) = content.skill_with_parameter("damage_soaked") {
        skills.push(ActorSkillAssignment::Id(skill.id.clone()));
    }
    ActorDefinition {
        id: actor_id.to_string(),
        name: format!("{} Vanguard", spec.guardian.name),
        room_id: room_id.to_string(),
        level: floor,
        initial_stats: stats,
        tags: vec![
            "guardian_guard".to_string(),
            "escort".to_string(),
            format!("floor_{floor}"),
        ],
        inspect_text: format!(
            "An armored vanguard sworn to intercept physical blows aimed at {}.",
            spec.guardian.name
        ),
        attackable: true,
        initial_hostile: true,
        xp_drop: 24 + 10 * floor,
        skills,
        ..Default::default()
    }
}

pub(super) fn build_guardian_court_party(
    floor: u32,
    guardian_id: &str,
    guard_id: &str,
    content: &ContentPack,
) -> PartyDefinition {
    let mut combat_rules = Vec::new();
    if let Some(skill) = content.skill_with_parameter("damage_soaked") {
        combat_rules.push(PartyCombatDecisionRule {
            id: format!("floor_{floor}_guard_intercept"),
            skill_id: skill.id.clone(),
            tier: PartyDecisionTier::Order,
            window: PartyReactionWindow::BeforeHostileDamage,
            action: PartyReactionAction::Intercept,
            conditions: vec![
                PartyDecisionCondition::ActorHasTag {
                    tag: "guardian_guard".to_string(),
                },
                PartyDecisionCondition::ActorHealthAtLeastPercent { percent: 25 },
            ],
            target: PartyTargetSelection::Leader,
            candidate_priority: Vec::new(),
            support_effect: None,
            cooldown: PartyReactionCooldown::ActorCombatInterval,
            message: "combat.guard_intercepts".to_string(),
        });
    }
    PartyDefinition {
        id: format!("floor_{floor}_guardian_court"),
        controller: PartyController::Ai,
        leader: Some(guardian_id.to_string()),
        members: vec![guardian_id.to_string(), guard_id.to_string()],
        directives: Vec::new(),
        initial_orders: BTreeMap::from([
            (guardian_id.to_string(), "guard".to_string()),
            (guard_id.to_string(), "guard".to_string()),
        ]),
        combat_rules,
    }
}

pub(super) fn build_counterattack_party(
    floor: u32,
    pair: &[String],
    strike_skill_id: &str,
) -> PartyDefinition {
    let orders: BTreeMap<String, String> = pair
        .iter()
        .map(|id| (id.clone(), "advance".to_string()))
        .collect();
    PartyDefinition {
        id: format!("floor_{floor}_counter_pack"),
        controller: PartyController::Ai,
        leader: Some(pair[0].clone()),
        members: pair.to_vec(),
        directives: Vec::new(),
        initial_orders: orders,
        combat_rules: vec![PartyCombatDecisionRule {
            id: format!("floor_{floor}_pack_counter"),
            skill_id: strike_skill_id.to_string(),
            tier: PartyDecisionTier::Order,
            window: PartyReactionWindow::AfterHostileDamage,
            action: PartyReactionAction::Counterattack,
            conditions: vec![PartyDecisionCondition::OrderIs {
                orders: vec!["advance".to_string()],
            }],
            target: PartyTargetSelection::Attacker,
            candidate_priority: Vec::new(),
            support_effect: None,
            cooldown: PartyReactionCooldown::ActorCombatInterval,
            message: "combat.party_counterattack".to_string(),
        }],
    }
}

pub(super) fn build_hp_hazard_item(
    item_id: String,
    floor: u32,
    spec: &GeneratedFloorSpec,
) -> ItemDefinition {
    ItemDefinition {
        id: item_id,
        label: format!("{} Miasma", spec.biome),
        description: format!(
            "Lingering hazards of the {} sap vitality from anyone fighting here.",
            spec.biome
        ),
        look_description: format!(
            "A volatile {} hazard crackles across the floor, burning anyone who lingers.",
            spec.biome
        ),
        kind: ItemKind::Misc,
        trace_mark: true,
        hazard: Some(ItemHazardDefinition {
            trigger: HazardTriggerMode::OnTick,
            targets: HazardTargets::AlliedLiving,
            stat: None,
            damage: 2 + (floor as i32 / 2),
            charges: Some(6),
            trigger_message: Some("combat.hazard_hp".to_string()),
            ..Default::default()
        }),
        ..Default::default()
    }
}

pub(super) fn build_mp_hazard_item(
    item_id: String,
    floor: u32,
    spec: &GeneratedFloorSpec,
) -> ItemDefinition {
    ItemDefinition {
        id: item_id,
        label: format!("{} Null Rift", spec.biome),
        description: "A shimmering mana sink that siphons MP each turn.".to_string(),
        look_description: "A pale null-mana rift hums in the stone, drinking ambient aether."
            .to_string(),
        kind: ItemKind::Misc,
        trace_mark: true,
        hazard: Some(ItemHazardDefinition {
            trigger: HazardTriggerMode::OnTick,
            targets: HazardTargets::AlliedLiving,
            stat: Some("mp".to_string()),
            damage: 2 + (floor as i32 / 2),
            charges: Some(6),
            trigger_message: Some("combat.hazard_mp".to_string()),
            ..Default::default()
        }),
        ..Default::default()
    }
}

pub(super) fn build_symbiotic_totem(
    actor_id: &str,
    room_id: &str,
    floor: u32,
    spec: &GeneratedFloorSpec,
    content: &ContentPack,
) -> ActorDefinition {
    let f = floor as i32;
    let mut stats = BTreeMap::new();
    stats.insert(content.settings.combat.health_stat_id.clone(), 14 + 5 * f);
    stats.insert(content.settings.combat.attack_stat_id.clone(), 3 + f);
    stats.insert(content.settings.combat.defense_stat_id.clone(), 2 + f / 2);
    let mut skills = Vec::new();
    if let Some(skill) =
        content.skill_with_autonomous_action(crate::content::types::SkillAutonomousAction::Heal)
    {
        skills.push(ActorSkillAssignment::Configured(ActorSkillConfig {
            id: skill.id.clone(),
            power: Some(4 + 2 * f),
            narration_key: Some("combat.hostile_heal".to_string()),
            ..Default::default()
        }));
    }
    if let Some(skill) =
        content.skill_with_autonomous_action(crate::content::types::SkillAutonomousAction::Strike)
    {
        skills.push(ActorSkillAssignment::Id(skill.id.clone()));
    }
    ActorDefinition {
        id: actor_id.to_string(),
        name: format!("{} Resonance Totem", spec.title),
        room_id: room_id.to_string(),
        level: floor,
        initial_stats: stats,
        tags: vec![
            "totem".to_string(),
            "construct".to_string(),
            format!("floor_{floor}"),
        ],
        inspect_text: format!(
            "A glowing pillar bound to {}'s lifeforce. Shattering it will send destructive backlash through the Guardian!",
            spec.guardian.name
        ),
        attackable: true,
        initial_hostile: true,
        xp_drop: 20 + 8 * floor,
        skills,
        ..Default::default()
    }
}

pub(super) fn build_totem_backlash_hook(totem_id: &str, ids: &FloorIds, backlash: i32) -> Value {
    json!({
        "rule": "effect_table",
        "rule_config": {
            "cases_path": "rules",
            "next_on_match": "next",
            "next_on_default": "complete",
            "default_payload_template": { "effects": [] }
        },
        "input_overlay": {
            "rules": [
                {
                    "conditions": [
                        { "path": "actor_id", "operator": "equal", "value": totem_id }
                    ],
                    "payload_template": {
                        "kind": "adjust_actor_stat",
                        "actor_id": ids.guardian_actor_id,
                        "stat": ids.health_stat_id,
                        "delta": -backlash
                    }
                },
                {
                    "conditions": [
                        { "path": "actor_id", "operator": "equal", "value": totem_id }
                    ],
                    "payload_template": {
                        "kind": "narrate_message",
                        "key": "combat.totem_backlash"
                    }
                }
            ]
        }
    })
}

pub(super) fn build_offstage_minion_template(
    template_id: &str,
    floor: u32,
    spec: &GeneratedFloorSpec,
    content: &ContentPack,
) -> ActorDefinition {
    let f = floor as i32;
    let base_name = spec
        .monsters
        .first()
        .map(|m| m.name.as_str())
        .filter(|s| !s.trim().is_empty())
        .unwrap_or("Labyrinth Thrall");
    let mut stats = BTreeMap::new();
    stats.insert(content.settings.combat.health_stat_id.clone(), 10 + 4 * f);
    stats.insert(content.settings.combat.attack_stat_id.clone(), 4 + 2 * f);
    stats.insert(content.settings.combat.defense_stat_id.clone(), 1 + f / 2);
    let mut skills = Vec::new();
    if let Some(skill) =
        content.skill_with_autonomous_action(crate::content::types::SkillAutonomousAction::Strike)
    {
        skills.push(ActorSkillAssignment::Id(skill.id.clone()));
    }
    ActorDefinition {
        id: template_id.to_string(),
        name: format!("Conjured {base_name}"),
        room_id: String::new(),
        level: floor,
        initial_stats: stats,
        tags: vec!["summon".to_string(), format!("floor_{floor}")],
        inspect_text: format!("A lesser {base_name} drawn forth by the floor's magic."),
        attackable: true,
        initial_hostile: true,
        xp_drop: 10 + 4 * floor,
        skills,
        ..Default::default()
    }
}

pub(super) fn build_reinforcement_wave(
    floor: u32,
    guardian_id: &str,
    spawn_room: &str,
    tpl_id: String,
) -> WaveControllerDefinition {
    WaveControllerDefinition {
        id: format!("floor_{floor}_reinforcements"),
        clock: WaveClock::Minutes,
        start_conditions: vec![Condition::StoryVarIs {
            name: "current_floor".to_string(),
            value: floor.to_string(),
        }],
        start_signal: None,
        stop_conditions: vec![Condition::Defeated(guardian_id.to_string())],
        stop_story_var: None,
        rout_on_stop: true,
        rout_message: None,
        initial_delay_seconds: 6,
        wave_cooldown_seconds: 0,
        cooldown_message: None,
        waves: vec![WaveDefinition {
            id: format!("floor_{floor}_wave_1"),
            duration_seconds: 0,
            cooldown_seconds: None,
            on_start_effects: Vec::new(),
            narrative_lines: Vec::new(),
            start_message: None,
            spawns: vec![ActorSpawnScheduleDefinition {
                id: Some(format!("floor_{floor}_wave_spawn")),
                template_id: tpl_id,
                room_id: spawn_room.to_string(),
                batch_size: 1,
                interval_seconds: 8,
                total_count: 2,
                stop_story_var: String::new(),
                rout_on_stop: true,
                rout_message: String::new(),
                party_order: Some("hunt".to_string()),
            }],
        }],
        repeating: false,
        cycle_scale: None,
    }
}

pub(super) fn build_guardian_phase_shift(
    floor: u32,
    spec: &GeneratedFloorSpec,
    unlocked_damage_kinds: &[String],
    content: &ContentPack,
) -> ActorTransformation {
    let old_weak = normalize_element(&spec.guardian.weakness);
    let new_weak = pick_shifted_weakness(old_weak, unlocked_damage_kinds);
    let new_res = ensure_solvable_resistance(new_weak, Some(old_weak), unlocked_damage_kinds);
    let mut resistance_overrides = BTreeMap::new();
    resistance_overrides.insert(new_weak.to_string(), -(6 + floor as i32));
    if let Some(res) = new_res {
        resistance_overrides.insert(res, 4 + floor as i32);
    }
    let mut stat_deltas = BTreeMap::new();
    stat_deltas.insert(content.settings.combat.attack_stat_id.clone(), 2);
    stat_deltas.insert(content.settings.combat.defense_stat_id.clone(), 1);
    ActorTransformation {
        id: "phase_2".to_string(),
        trigger: TransformationTrigger::HealthBelowPercent { percent: 50 },
        rename: None,
        stance: None,
        follows_player: false,
        signals: Vec::new(),
        narration_keys: Vec::new(),
        silent: false,
        story_vars: BTreeMap::new(),
        stat_deltas,
        resistance_overrides,
        attack_kind: Some(new_weak.to_string()),
        inline_narration: Some(format!(
            "{{actor_name}} roars as its aura fractures and shifts—its power surges, leaving it vulnerable to {new_weak}!"
        )),
    }
}

fn pick_shifted_weakness(current: &str, unlocked_damage_kinds: &[String]) -> &'static str {
    for cand in ["fire", "ice", "arcane", "physical"] {
        if cand != current && unlocked_damage_kinds.iter().any(|k| k == cand) {
            return cand;
        }
    }
    match current {
        "fire" => "ice",
        "ice" => "arcane",
        _ => "fire",
    }
}
