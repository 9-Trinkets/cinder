use super::*;
use crate::content::loader::load_named_pack;
use crate::engine::conditions::{ConditionContext, all_hold};
use crate::engine::dungeon::{
    DungeonFloorRequest, GeneratedStoryChoice, build_floor_skeleton, fallback_floor_spec,
    materialize_floor,
};
use crate::engine::effects::{EffectContext, apply_world_effects_strict};
use crate::engine::narrative::{NarrativeLineKind, NarrativeLines};
use crate::engine::state::WorldState;
use crate::engine::test_fixtures::minimal_test_pack;

fn npc_with_choices(choices: Vec<GeneratedStoryChoice>) -> GeneratedNpcFlavor {
    GeneratedNpcFlavor {
        actor_id: None,
        name: "Bram the Tinker".to_string(),
        title: None,
        inspect_text: "A soot-streaked tinker.".to_string(),
        greeting: "The seals shift when the guardians wake.".to_string(),
        recruitment_line: None,
        persona_notes: vec!["Knows the lower tunnels.".to_string()],
        choices,
        profiles: Vec::new(),
        merchant_stock: Vec::new(),
    }
}

#[test]
fn generated_npc_keeps_dialogue_in_conversation_and_only_materializes_mechanics() {
    let content = minimal_test_pack();
    let npc = npc_with_choices(vec![
        GeneratedStoryChoice {
            id: "ask_seals".to_string(),
            label: "Ask about the shifting seals".to_string(),
            response_line: "Each guardian carries part of the old key.".to_string(),
            ..Default::default()
        },
        GeneratedStoryChoice {
            id: "chart".to_string(),
            label: "Share floor charts".to_string(),
            reveal_floor_map: true,
            ..Default::default()
        },
    ]);

    let actor = build_wandering_npc(2, "lounge", &npc, &[], &[], &content);

    assert_eq!(actor.interactions.len(), 1);
    assert_eq!(actor.interactions[0].id, "chart");
    assert!(
        actor
            .prompt_context
            .character_notes
            .iter()
            .any(|note| note.contains("guardian") && note.contains("old key"))
    );
    assert!(
        actor
            .prompt_context
            .character_notes
            .iter()
            .any(|note| note.contains("seals shift"))
    );
}

#[test]
fn generated_exchange_hands_over_item_renders_speech_and_rejects_cost_only_trades() {
    let content = load_named_pack("lyra", None).expect("Lyra pack");
    let npc = npc_with_choices(vec![
        // Cost-only trade promising vague "directions" with zero mechanical reward -> rejected!
        GeneratedStoryChoice {
            id: "fake_insights".to_string(),
            label: "Trade a Herb Draught for local insights".to_string(),
            response_line: "I offer directions to the safest paths.".to_string(),
            cost_item: Some("herb_draught".to_string()),
            ..Default::default()
        },
        // Valid trade with gold reward -> accepted, hands over item without "You use ...",
        // and renders NPC response as Speech with speaker attribution.
        GeneratedStoryChoice {
            id: "share_tonic".to_string(),
            label: "Share a Herb Draught".to_string(),
            response_line: "A wise trade—take these coins.".to_string(),
            cost_item: Some("herb_draught".to_string()),
            reward_gold: Some(20),
            ..Default::default()
        },
    ]);
    let actor = build_wandering_npc(2, "lounge", &npc, &[], &[], &content);
    assert_eq!(
        actor.interactions.len(),
        1,
        "cost-only choice without mechanical reward must be rejected"
    );
    let exchange = &actor.interactions[0];
    assert_eq!(exchange.id, "share_tonic");
    assert!(exchange.lines.iter().any(|line| {
        line.kind() == NarrativeLineKind::Narration
            && line.text().contains("You hand Herb Draught to Bram.")
    }));
    assert!(exchange.lines.iter().any(|line| {
        line.kind() == NarrativeLineKind::Speech
            && line.speaker() == Some(actor.id.as_str())
            && line.text().contains("A wise trade")
    }));
    assert!(
        exchange
            .lines
            .iter()
            .any(|line| line.text().contains("You receive 20 Gold."))
    );

    let mut state = WorldState::new(&content);
    let starting_gold = state.actor_stat("player", "gold");
    let starting_draughts = state.item_count("herb_draught");
    let mut effect_lines = NarrativeLines::default();
    apply_world_effects_strict(
        &mut state,
        &content,
        &exchange.effects,
        EffectContext::stage(),
        Some(&mut effect_lines),
    )
    .expect("exchange effects");

    assert_eq!(state.actor_stat("player", "gold"), starting_gold + 20);
    assert_eq!(state.item_count("herb_draught"), starting_draughts - 1);
    assert!(
        !effect_lines.to_text().contains("You use"),
        "handing over cost_item must not emit 'You use ...': {:?}",
        effect_lines.0
    );
}

#[test]
fn reveal_floor_map_choice_uncovers_generated_floor_map() {
    let mut content = load_named_pack("lyra", None).expect("Lyra pack");
    let skeleton = build_floor_skeleton(1, 55);
    let dungeon = content.settings.dungeon.as_ref().expect("dungeon settings");
    let req = DungeonFloorRequest::from_skeleton(&skeleton, 1, "en", "Lyra", vec![])
        .with_fallback_content(dungeon.fallback_themes.clone(), None);
    let mut spec = fallback_floor_spec(&req).expect("fallback spec");
    spec.npc.choices = vec![GeneratedStoryChoice {
        id: "trade_chart".to_string(),
        label: "Trade a Herb Draught for floor charts".to_string(),
        response_line: "Here—every corridor on this floor, marked in charcoal.".to_string(),
        cost_item: Some("herb_draught".to_string()),
        reveal_floor_map: true,
        ..Default::default()
    }];

    let floor = materialize_floor(&skeleton, &spec, &content);
    let npc = floor
        .actors
        .iter()
        .find(|a| !a.attackable)
        .expect("floor npc")
        .clone();
    let chart_choice = npc
        .interactions
        .iter()
        .find(|i| i.id == "trade_chart")
        .expect("map reveal interaction");
    assert!(
        chart_choice
            .lines
            .iter()
            .any(|line| line.text().contains("charted on your map"))
    );

    let mut state = WorldState::new(&content);
    crate::engine::dungeon::register_generated_floor(&mut state, &content, floor.clone());
    state.generated_world.apply_to(&mut content);
    let ctx_before = ConditionContext::new(&content, &state, &floor.entrance_room_id);
    assert!(
        !all_hold(&floor.map.reveal_when, &ctx_before),
        "floor map should remain fogged before trading for charts"
    );

    apply_world_effects_strict(
        &mut state,
        &content,
        &chart_choice.effects,
        EffectContext::stage(),
        None,
    )
    .expect("apply map reveal choice");

    assert_eq!(state.story_vars.get("floor_1_map_revealed"), Some("true"));
    let ctx_after = ConditionContext::new(&content, &state, &floor.entrance_room_id);
    assert!(
        all_hold(&floor.map.reveal_when, &ctx_after),
        "reveal_floor_map choice must satisfy floor.map.reveal_when"
    );
}

#[test]
fn generated_healing_and_mana_tonics_materialize_as_usable_potions() {
    use crate::content::types::ItemKind;
    use crate::engine::delver_actions::potion_hook_stat_delta;
    use crate::engine::dungeon::{GeneratedItemBlueprint, GeneratedItemTemplate};
    use crate::engine::runtime::CinderRuntime;

    let pack = load_named_pack("lyra", None).expect("Lyra pack");
    let skeleton = build_floor_skeleton(2, 88);
    let dungeon = pack.settings.dungeon.as_ref().expect("dungeon settings");
    let req = DungeonFloorRequest::from_skeleton(&skeleton, 2, "en", "Lyra", vec![])
        .with_fallback_content(dungeon.fallback_themes.clone(), None);
    let mut spec = fallback_floor_spec(&req).expect("fallback spec");
    spec.monsters[0].economic_drop = Some(GeneratedItemBlueprint {
        name: "Healing Saltband".to_string(),
        description: "A brine-soaked poultice wrapped in dry kelp.".to_string(),
        template: GeneratedItemTemplate::HealingTonic,
    });
    spec.monsters[1].economic_drop = Some(GeneratedItemBlueprint {
        name: "Starlit Dew".to_string(),
        description: "A cool drop of glowing subterranean nectar.".to_string(),
        template: GeneratedItemTemplate::ManaTonic,
    });

    let floor = materialize_floor(&skeleton, &spec, &pack);
    let mut state = WorldState::new(&pack);
    crate::engine::dungeon::register_generated_floor(&mut state, &pack, floor);
    state.add_item("floor_2_monster_tonic_1");
    state.add_item("floor_2_monster_tonic_2");
    state.adjust_actor_stat(&pack, "player", "hp", -20).unwrap();
    state.adjust_actor_stat(&pack, "player", "mp", -15).unwrap();
    let hp_before = state.actor_stat("player", "hp");
    let mp_before = state.actor_stat("player", "mp");

    let runtime = CinderRuntime::from_state(pack, state, false).expect("runtime");
    let hydrated = runtime.content();
    let heal_item = hydrated
        .item("floor_2_monster_tonic_1")
        .expect("healing tonic");
    let mana_item = hydrated
        .item("floor_2_monster_tonic_2")
        .expect("mana tonic");
    assert_eq!(heal_item.kind, ItemKind::Potion);
    assert_eq!(mana_item.kind, ItemKind::Potion);
    assert!(potion_hook_stat_delta(hydrated, &heal_item.use_hook, "hp").is_some_and(|d| d > 0));
    assert!(potion_hook_stat_delta(hydrated, &mana_item.use_hook, "mp").is_some_and(|d| d > 0));

    let heal_turn = runtime
        .run_turn("use floor_2_monster_tonic_1")
        .expect("use healing tonic");
    let after_heal = runtime.export_state().expect("state after heal");
    assert!(after_heal.actor_stat("player", "hp") > hp_before);
    assert!(
        heal_turn
            .lines
            .iter()
            .any(|l| l.text.contains("Healing Saltband"))
    );

    let mana_turn = runtime
        .run_turn("use floor_2_monster_tonic_2")
        .expect("use mana tonic");
    let after_mana = runtime.export_state().expect("state after mana");
    assert!(after_mana.actor_stat("player", "mp") > mp_before);
    assert!(
        mana_turn
            .lines
            .iter()
            .any(|l| l.text.contains("Starlit Dew") && l.text.contains("mana"))
    );
}

#[test]
fn gold_cost_choice_checks_balance_deducts_gold_and_rejects_unbacked_gold_trade() {
    let content = load_named_pack("lyra", None).expect("Lyra pack");
    let npc = npc_with_choices(vec![
        // Claims "Trade gold for Herb Draught" without setting cost_gold -> rejected!
        GeneratedStoryChoice {
            id: "free_bug".to_string(),
            label: "Trade gold for Herb Draught".to_string(),
            response_line: "Here you go.".to_string(),
            reward_item: Some("herb_draught".to_string()),
            ..Default::default()
        },
        // Proper gold-for-item trade -> gates on gold >= 15, appends price, deducts 15 Gold.
        GeneratedStoryChoice {
            id: "buy_draught".to_string(),
            label: "Trade gold for Herb Draught".to_string(),
            response_line: "Fair coin for a fresh draught.".to_string(),
            cost_gold: Some(15),
            reward_item: Some("herb_draught".to_string()),
            ..Default::default()
        },
    ]);

    let actor = build_wandering_npc(2, "lounge", &npc, &[], &[], &content);
    assert_eq!(actor.interactions.len(), 1);
    let trade = &actor.interactions[0];
    assert_eq!(trade.id, "buy_draught");
    assert_eq!(trade.label, "Trade gold for Herb Draught · 15 Gold");
    assert!(
        trade
            .lines
            .iter()
            .any(|l| l.text().contains("You hand 15 Gold to Bram."))
    );

    let mut state = WorldState::new(&content);
    // Insufficient gold -> condition fails.
    let current_gold = state.actor_stat("player", "gold");
    state
        .adjust_actor_stat(&content, "player", "gold", -current_gold + 10)
        .unwrap();
    let poor_ctx = ConditionContext::new(&content, &state, "lounge");
    assert!(!all_hold(&trade.when, &poor_ctx));

    // Sufficient gold -> condition passes, deducts 15 Gold, grants Herb Draught.
    state
        .adjust_actor_stat(&content, "player", "gold", 20)
        .unwrap();
    let rich_ctx = ConditionContext::new(&content, &state, "lounge");
    assert!(all_hold(&trade.when, &rich_ctx));
    let draughts_before = state.item_count("herb_draught");
    apply_world_effects_strict(
        &mut state,
        &content,
        &trade.effects,
        EffectContext::stage(),
        None,
    )
    .expect("gold trade effects");
    assert_eq!(state.actor_stat("player", "gold"), 15);
    assert_eq!(state.item_count("herb_draught"), draughts_before + 1);
}

#[test]
fn generated_npc_separates_name_and_title_and_surfaces_title_on_inspect() {
    use crate::engine::runtime::CinderRuntime;

    let mut content = minimal_test_pack();

    // 1. Defensive split on "Name, Title"
    let comma_npc = GeneratedNpcFlavor {
        name: "Sylvaen, the Whispered Scout".to_string(),
        inspect_text: "A lithe scout with wind-chapped cheeks.".to_string(),
        greeting: "Watch the echoes.".to_string(),
        ..Default::default()
    };
    let sylvaen = build_wandering_npc(1, "lounge", &comma_npc, &[], &[], &content);
    assert_eq!(sylvaen.name, "Sylvaen");
    assert_eq!(sylvaen.title.as_deref(), Some("the Whispered Scout"));
    assert_eq!(sylvaen.full_name(), "Sylvaen, the Whispered Scout");
    assert!(
        sylvaen
            .aliases
            .iter()
            .any(|a| a == "Sylvaen, the Whispered Scout")
    );

    // 2. Explicit title strips accidental duplicate suffix in name
    let explicit_npc = GeneratedNpcFlavor {
        name: "Isera, the Crystal Watcher".to_string(),
        title: Some("the Crystal Watcher".to_string()),
        inspect_text: "She studies refracted light through a quartz prism.".to_string(),
        ..Default::default()
    };
    let isera = build_wandering_npc(2, "lounge", &explicit_npc, &[], &[], &content);
    assert_eq!(isera.name, "Isera");
    assert_eq!(isera.title.as_deref(), Some("the Crystal Watcher"));

    // 3. Defensive split on "Name the Title" (e.g. fallback themes)
    let fallback_npc = GeneratedNpcFlavor {
        name: "Kaelen the Cartographer".to_string(),
        inspect_text: "Carries charcoal-stained parchment.".to_string(),
        ..Default::default()
    };
    let kaelen = build_wandering_npc(1, "lounge", &fallback_npc, &[], &[], &content);
    assert_eq!(kaelen.name, "Kaelen");
    assert_eq!(kaelen.title.as_deref(), Some("the Cartographer"));
    assert!(
        kaelen
            .aliases
            .iter()
            .any(|a| a == "Kaelen the Cartographer")
    );

    // 4. Relocating an existing NPC preserves their established title
    content.actors.push(sylvaen.clone());
    crate::engine::test_fixtures::rebuild_test_pack_indexes(&mut content);
    let relocated_spec = GeneratedNpcFlavor {
        actor_id: Some(sylvaen.id.clone()),
        name: "Sylvaen".to_string(),
        title: None,
        inspect_text: "Still watching the shadows deeper down.".to_string(),
        ..Default::default()
    };
    let relocated = build_wandering_npc(3, "lounge", &relocated_spec, &[], &[], &content);
    assert_eq!(relocated.id, sylvaen.id);
    assert_eq!(relocated.name, "Sylvaen");
    assert_eq!(relocated.title.as_deref(), Some("the Whispered Scout"));

    // 5. Inspecting ("look at Sylvaen") surfaces "Sylvaen, the Whispered Scout."
    let runtime = CinderRuntime::new(content, false).expect("runtime");
    let turn = runtime.run_turn("look at Sylvaen").expect("look at");
    let output = turn
        .lines
        .iter()
        .map(|l| l.text.as_str())
        .collect::<Vec<_>>()
        .join("\n");
    assert!(
        output.contains("Sylvaen, the Whispered Scout."),
        "expected title on inspect, got: {output}"
    );
    assert!(output.contains("A lithe scout with wind-chapped cheeks."));
}

#[test]
fn active_party_companion_syncs_chronicle_and_cannot_be_relocated_as_floor_npc() {
    use crate::engine::dungeon::chronicle_grounding::format_chronicle_section;
    use crate::engine::dungeon::register_generated_floor;
    use crate::engine::state::{ActorRelationship, ActorStance};

    let mut content = load_named_pack("lyra", None).expect("Lyra pack");
    let themes = content
        .settings
        .dungeon
        .as_ref()
        .expect("dungeon settings")
        .fallback_themes
        .clone();
    let mut state = WorldState::new(&content);

    let skel1 = build_floor_skeleton(1, 101);
    let req1 = DungeonFloorRequest::from_skeleton(&skel1, 1, "en", "Lyra", vec![])
        .with_fallback_content(themes.clone(), None);
    let mut spec1 = fallback_floor_spec(&req1).expect("fallback spec 1");
    spec1.npc.name = "Bren".to_string();
    let floor1 = materialize_floor(&skel1, &spec1, &content);
    let bren = floor1
        .actors
        .iter()
        .find(|a| !a.attackable)
        .expect("floor 1 npc")
        .clone();
    state.generated_world.chronicle.register_floor_npc(
        1,
        &bren.id,
        &bren.name,
        &bren.profiles,
        &[],
    );
    register_generated_floor(&mut state, &content, floor1);
    state.generated_world.apply_to(&mut content);

    state.set_relationship(
        &bren.id,
        ActorRelationship {
            stance: ActorStance::Allied,
            follows_player: true,
        },
    );
    let player_room = state.current_room_id.clone();
    state.set_actor_room(&bren.id, &player_room);

    // 1 & 2: Distilling live state syncs party status and splits chronicle prompt cleanly.
    let mut chronicle = state.generated_world.chronicle.clone();
    chronicle.distill_from_state(&content, &state);
    let cast_entry = chronicle
        .cast
        .iter()
        .find(|m| m.id == bren.id)
        .expect("bren in cast");
    assert_eq!(cast_entry.status, "in_party");
    assert_eq!(cast_entry.relationship, "companion");

    let skel2 = build_floor_skeleton(2, 202);
    let req2 = DungeonFloorRequest::from_skeleton(&skel2, 2, "en", "Lyra", vec![])
        .with_fallback_content(themes, None)
        .with_campaign_context(chronicle, vec![], Default::default(), 10);
    let rendered = format_chronicle_section(&req2);
    assert!(rendered.contains("Current Party Companions"));
    assert!(!rendered.contains("reuse an actor_id"));

    // 3: Floor registration strips active companions instead of relocating them.
    let mut spec2 = fallback_floor_spec(&req2).expect("fallback spec 2");
    spec2.npc.actor_id = Some(bren.id.clone());
    spec2.npc.name = "Bren".to_string();
    let floor2 = materialize_floor(&skel2, &spec2, &content);
    register_generated_floor(&mut state, &content, floor2);

    let stored_f2 = state.generated_world.floors.get(&2).expect("floor 2");
    assert!(stored_f2.actors.iter().all(|a| a.id != bren.id));
    assert_eq!(state.actor_current_room_id(&content, &bren.id), player_room);
    assert!(state.follows_player(&bren.id));
}
