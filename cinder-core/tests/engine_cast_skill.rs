//! Test tier: integration
//!
//! Engine integration tests for player-castable spells and martial skills (`CommandEffect::CastSkill`).

use cinder_core::content::types::{
    ActionDefinition, ActionPlayerCommand, ActionPlayerInput, ActorDefinition, CommandEffect,
    ContentPack, PanelConfig, PanelDataSource, SkillCastDefinition, SkillDefinition, SkillKind,
    SkillParameterScaling, SkillScalingDefinition, SkillTargetMode, StatDefinition,
};
use cinder_core::engine::dialogue::ScriptedDialogueGenerator;
use cinder_core::engine::runtime::CinderRuntime;
use cinder_core::engine::state::WorldState;
use cinder_core::engine::test_fixtures::minimal_test_pack;
use std::collections::BTreeMap;
use std::sync::Arc;

fn cast_pack() -> ContentPack {
    let mut pack = minimal_test_pack();
    let start_room = pack.opening.start_room_id.clone();
    pack.settings.combat.health_stat_id = "hp".to_string();
    pack.settings.combat.attack_stat_id = "strength".to_string();
    pack.settings.combat.defense_stat_id = "defense".to_string();
    pack.stats.actor.insert(
        "hp".to_string(),
        StatDefinition {
            default: 30,
            min: Some(0),
            max: Some(100),
            time_step_minutes: None,
        },
    );
    pack.stats.actor.insert(
        "mp".to_string(),
        StatDefinition {
            default: 15,
            min: Some(0),
            max: Some(50),
            time_step_minutes: None,
        },
    );
    pack.stats.actor.insert(
        "strength".to_string(),
        StatDefinition {
            default: 6,
            min: Some(0),
            max: Some(99),
            time_step_minutes: None,
        },
    );
    pack.stats.actor.insert(
        "intelligence".to_string(),
        StatDefinition {
            default: 8,
            min: Some(0),
            max: Some(99),
            time_step_minutes: None,
        },
    );
    pack.stats.actor.insert(
        "defense".to_string(),
        StatDefinition {
            default: 2,
            min: Some(0),
            max: Some(99),
            time_step_minutes: None,
        },
    );

    let mut player = ActorDefinition {
        id: "player".to_string(),
        name: "Lyra".to_string(),
        room_id: start_room.clone(),
        ..Default::default()
    };
    player.initial_stats.insert("hp".to_string(), 30);
    player.initial_stats.insert("mp".to_string(), 15);
    player.initial_stats.insert("strength".to_string(), 6);
    player.initial_stats.insert("intelligence".to_string(), 8);
    player.skills = vec![
        cinder_core::content::types::ActorSkillAssignment::Id("flame_edge".to_string()),
        cinder_core::content::types::ActorSkillAssignment::Id("mend".to_string()),
        cinder_core::content::types::ActorSkillAssignment::Id("starfall".to_string()),
    ];

    let mut slime = ActorDefinition {
        id: "frost_slime".to_string(),
        name: "Frost Slime".to_string(),
        room_id: start_room.clone(),
        attackable: true,
        initial_hostile: true,
        ..Default::default()
    };
    slime.initial_stats.insert("hp".to_string(), 30);
    slime.initial_stats.insert("defense".to_string(), 4);
    slime.resistances.insert("fire".to_string(), -5);

    let mut golem = ActorDefinition {
        id: "iron_golem".to_string(),
        name: "Iron Golem".to_string(),
        room_id: start_room,
        attackable: true,
        initial_hostile: true,
        ..Default::default()
    };
    golem.initial_stats.insert("hp".to_string(), 40);
    golem.initial_stats.insert("defense".to_string(), 18);
    golem.resistances.insert("fire".to_string(), 999);

    pack.actors = vec![player, slime, golem];
    pack.actor_index = pack
        .actors
        .iter()
        .enumerate()
        .map(|(i, a)| (a.id.clone(), i))
        .collect();

    pack.skills.skills = vec![
        SkillDefinition {
            id: "flame_edge".to_string(),
            label: "Flame Edge".to_string(),
            kind: Some(SkillKind::Attack),
            target: Some(SkillTargetMode::SingleEnemy),
            scaling: Some(SkillScalingDefinition {
                parameters: BTreeMap::from([(
                    "power".to_string(),
                    SkillParameterScaling {
                        base: 4,
                        growth_per_level: 3,
                        ..Default::default()
                    },
                )]),
                summary_template: Some("Fire +{power}".to_string()),
                zero_summary: None,
            }),
            cast: Some(SkillCastDefinition {
                cost_stat: "mp".to_string(),
                cost: 4,
                damage_kind: Some("fire".to_string()),
                stat_id: Some("strength".to_string()),
                damage_param: Some("power".to_string()),
                sp_reward: 2,
                ..Default::default()
            }),
            ..Default::default()
        },
        SkillDefinition {
            id: "mend".to_string(),
            label: "Mend".to_string(),
            kind: Some(SkillKind::Heal),
            target: Some(SkillTargetMode::SelfActor),
            scaling: Some(SkillScalingDefinition {
                parameters: BTreeMap::from([(
                    "heal".to_string(),
                    SkillParameterScaling {
                        base: 6,
                        growth_per_level: 2,
                        ..Default::default()
                    },
                )]),
                summary_template: Some("Restores +{heal} HP".to_string()),
                zero_summary: None,
            }),
            cast: Some(SkillCastDefinition {
                cost_stat: "mp".to_string(),
                cost: 5,
                stat_id: Some("intelligence".to_string()),
                heal_param: Some("heal".to_string()),
                sp_reward: 1,
                ..Default::default()
            }),
            ..Default::default()
        },
        SkillDefinition {
            id: "starfall".to_string(),
            label: "Starfall Slash".to_string(),
            kind: Some(SkillKind::Spell),
            target: Some(SkillTargetMode::SingleEnemy),
            cast: Some(SkillCastDefinition {
                cost_stat: "mp".to_string(),
                cost: 10,
                damage_kind: Some("arcane".to_string()),
                stat_id: Some("intelligence".to_string()),
                base_power: 10,
                armor_pierce: true,
                sp_reward: 2,
                ..Default::default()
            }),
            ..Default::default()
        },
    ];
    pack.skill_index = pack
        .skills
        .skills
        .iter()
        .enumerate()
        .map(|(i, s)| (s.id.clone(), i))
        .collect();

    let cast_action = ActionDefinition {
        id: "cast".to_string(),
        command: "cast".to_string(),
        label: "Cast".to_string(),
        phrases: vec!["cast".to_string()],
        player_enabled: true,
        effects: vec![CommandEffect::CastSkill],
        player_command: Some(ActionPlayerCommand {
            advances_time: true,
            input: Some(ActionPlayerInput { required: false }),
            ..Default::default()
        }),
        ui: cinder_core::content::types::ActionUi {
            panel_config: Some(PanelConfig {
                title: "Cast".to_string(),
                data_source: PanelDataSource::CastableSkills,
                ..Default::default()
            }),
            ..Default::default()
        },
        ..Default::default()
    };
    pack.action_index
        .insert(cast_action.id.clone(), pack.actions.len());
    pack.actions.push(cast_action);
    pack
}

#[test]
fn offensive_cast_spends_mp_honors_weakness_and_immunity_and_awards_sp() {
    let pack = cast_pack();
    let state = WorldState::new(&pack);
    let runtime = CinderRuntime::with_dialogue_generator(
        pack,
        state,
        Arc::new(ScriptedDialogueGenerator::default()),
    )
    .expect("runtime");

    // Strength (6) + power (4) - slime defense (4) = 6 raw; fire weakness (-5) -> 11 damage.
    runtime
        .run_turn("cast flame_edge frost_slime")
        .expect("cast");
    let after_hit = runtime.export_state().expect("state");
    assert_eq!(after_hit.actor_stat("player", "mp"), 11);
    assert_eq!(after_hit.actor_stat("frost_slime", "hp"), 19);
    assert_eq!(after_hit.actor_skill_sp("player", "flame_edge"), 2);

    // Iron Golem has fire resistance 999 -> immune (0 damage), still spends MP.
    runtime
        .run_turn("cast flame_edge iron_golem")
        .expect("cast");
    let after_immune = runtime.export_state().expect("state");
    assert_eq!(after_immune.actor_stat("player", "mp"), 7);
    assert_eq!(after_immune.actor_stat("iron_golem", "hp"), 40);
}

#[test]
fn armor_piercing_cast_ignores_target_defense() {
    let pack = cast_pack();
    let state = WorldState::new(&pack);
    let runtime = CinderRuntime::with_dialogue_generator(
        pack,
        state,
        Arc::new(ScriptedDialogueGenerator::default()),
    )
    .expect("runtime");

    // Intelligence (8) + base_power (10) = 18 arcane damage, ignoring Golem's 18 defense.
    runtime
        .run_turn("cast starfall on iron_golem")
        .expect("cast starfall");
    let state = runtime.export_state().expect("state");
    assert_eq!(state.actor_stat("player", "mp"), 5);
    assert_eq!(state.actor_stat("iron_golem", "hp"), 22);
}

#[test]
fn self_heal_cast_restores_hp_capped_at_max_and_rejects_low_mp() {
    let pack = cast_pack();
    let mut state = WorldState::new(&pack);
    state.adjust_actor_stat(&pack, "player", "hp", -20).unwrap();
    assert_eq!(state.actor_stat("player", "hp"), 10);

    let runtime = CinderRuntime::with_dialogue_generator(
        pack,
        state,
        Arc::new(ScriptedDialogueGenerator::default()),
    )
    .expect("runtime");

    // Mend: Intelligence (8) + heal (6) = 14 HP restored -> 24 HP, costs 5 MP -> 10 MP.
    runtime.run_turn("cast mend").expect("cast mend");
    let after_first = runtime.export_state().expect("state");
    assert_eq!(after_first.actor_stat("player", "hp"), 24);
    assert_eq!(after_first.actor_stat("player", "mp"), 10);

    // Second cast caps at max HP (30), costs 5 MP -> 5 MP.
    runtime.run_turn("cast mend").expect("cast mend 2");
    let after_second = runtime.export_state().expect("state");
    assert_eq!(after_second.actor_stat("player", "hp"), 30);
    assert_eq!(after_second.actor_stat("player", "mp"), 5);

    // Starfall costs 10 MP, player only has 5 MP -> rejected, MP unchanged.
    let rejected = runtime
        .run_turn("cast starfall iron_golem")
        .expect("cast rejected");
    let after_reject = runtime.export_state().expect("state");
    assert_eq!(after_reject.actor_stat("player", "mp"), 5);
    assert_eq!(
        after_reject
            .skill_usage
            .records()
            .map(|(id, row)| (id, row.uses))
            .collect::<Vec<_>>(),
        [("mend", 2)]
    );
    assert!(
        rejected
            .lines
            .iter()
            .any(|l| l.text.contains("Not enough MP"))
    );
}

#[test]
fn castable_skills_panel_options_list_self_and_enemy_targets() {
    let pack = cast_pack();
    let state = WorldState::new(&pack);
    let runtime = CinderRuntime::with_dialogue_generator(
        pack,
        state,
        Arc::new(ScriptedDialogueGenerator::default()),
    )
    .expect("runtime");

    let options = runtime
        .panel_options(&PanelDataSource::CastableSkills)
        .expect("panel options");
    assert!(options.iter().any(|o| o.command == "cast mend"));
    assert!(
        options
            .iter()
            .any(|o| o.command == "cast flame_edge frost_slime")
    );
    assert!(
        options
            .iter()
            .any(|o| o.command == "cast starfall iron_golem")
    );
}

#[test]
fn all_enemies_cast_hits_every_enemy_and_restore_stat_recovers_mp() {
    let mut pack = cast_pack();
    pack.skills.skills.push(SkillDefinition {
        id: "tempest_arc".to_string(),
        label: "Tempest Arc".to_string(),
        kind: Some(SkillKind::Spell),
        target: Some(SkillTargetMode::AllEnemies),
        cast: Some(SkillCastDefinition {
            cost_stat: "mp".to_string(),
            cost: 8,
            damage_kind: Some("arcane".to_string()),
            stat_id: Some("intelligence".to_string()),
            base_power: 6,
            armor_pierce: true,
            sp_reward: 2,
            ..Default::default()
        }),
        ..Default::default()
    });
    pack.skills.skills.push(SkillDefinition {
        id: "siphon_slash".to_string(),
        label: "Siphon Slash".to_string(),
        kind: Some(SkillKind::Attack),
        target: Some(SkillTargetMode::SingleEnemy),
        scaling: Some(SkillScalingDefinition {
            parameters: BTreeMap::from([(
                "mp_gain".to_string(),
                SkillParameterScaling {
                    base: 5,
                    growth_per_level: 1,
                    ..Default::default()
                },
            )]),
            summary_template: None,
            zero_summary: None,
        }),
        cast: Some(SkillCastDefinition {
            cost_stat: "mp".to_string(),
            cost: 0,
            damage_kind: Some("physical".to_string()),
            stat_id: Some("strength".to_string()),
            base_power: 2,
            restore_stat: Some("mp".to_string()),
            restore_param: Some("mp_gain".to_string()),
            sp_reward: 2,
            ..Default::default()
        }),
        ..Default::default()
    });
    pack.skill_index = pack
        .skills
        .skills
        .iter()
        .enumerate()
        .map(|(i, s)| (s.id.clone(), i))
        .collect();
    pack.actors[0]
        .skills
        .push(cinder_core::content::types::ActorSkillAssignment::Id(
            "tempest_arc".to_string(),
        ));
    pack.actors[0]
        .skills
        .push(cinder_core::content::types::ActorSkillAssignment::Id(
            "siphon_slash".to_string(),
        ));

    let state = WorldState::new(&pack);
    let runtime = CinderRuntime::with_dialogue_generator(
        pack,
        state,
        Arc::new(ScriptedDialogueGenerator::default()),
    )
    .expect("runtime");

    // Panel surfaces AoE option cleanly without per-target duplication.
    let options = runtime
        .panel_options(&PanelDataSource::CastableSkills)
        .expect("panel options");
    let aoe_opts: Vec<_> = options
        .iter()
        .filter(|o| o.command == "cast tempest_arc")
        .collect();
    assert_eq!(aoe_opts.len(), 1);
    assert!(aoe_opts[0].title.contains("All Enemies"));

    // Tempest Arc spends 8 MP once and hits BOTH Frost Slime (30 -> 16) and Iron Golem (40 -> 26).
    runtime.run_turn("cast tempest_arc").expect("cast aoe");
    let after_aoe = runtime.export_state().expect("state");
    assert_eq!(after_aoe.actor_stat("player", "mp"), 7);
    assert_eq!(after_aoe.actor_stat("frost_slime", "hp"), 16);
    assert_eq!(after_aoe.actor_stat("iron_golem", "hp"), 26);
    assert_eq!(after_aoe.actor_skill_sp("player", "tempest_arc"), 2);
    assert_eq!(
        after_aoe
            .skill_usage
            .records()
            .map(|(id, row)| (id, row.uses))
            .collect::<Vec<_>>(),
        [("tempest_arc", 1)]
    );

    // Siphon Slash costs 0 MP, damages Frost Slime, and restores +5 MP (7 -> 12).
    runtime
        .run_turn("cast siphon_slash frost_slime")
        .expect("cast siphon");
    let after_siphon = runtime.export_state().expect("state");
    assert!(after_siphon.actor_stat("frost_slime", "hp") < 16);
    assert_eq!(after_siphon.actor_stat("player", "mp"), 12);
}
