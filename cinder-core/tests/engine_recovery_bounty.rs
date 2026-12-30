//! Test tier: integration
//! Slice 4 integration tests: floor-scaled Guild recovery bounties on revival,
//! anonymous public Guild rumors, Elda's dynamic Claim Recovery Bounty
//! interaction (single and batched), XP/Gold payouts, private memory, and
//! grounded registrar reaction.

mod support;

use cinder_core::content::loader::load_named_pack;
use cinder_core::content::types::{ActorCapability, ContentPack, PanelDataSource};
use cinder_core::engine::dialogue::ScriptedDialogueGenerator;
use cinder_core::engine::dungeon::{
    FallenDelverRecord, build_floor_skeleton, materialize_floor,
    recovery::corpse_item_id_for_actor, register_generated_floor,
};
use cinder_core::engine::runtime::CinderRuntime;
use cinder_core::engine::state::WorldState;
use std::sync::Arc;
use support::scripted_dungeon_floor;

fn load_lyra() -> ContentPack {
    load_named_pack("lyra", Some("en")).expect("load lyra pack")
}

#[test]
fn revival_enqueues_floor_scaled_bounty_emits_anonymous_rumor_and_elda_pays_out() {
    let pack = load_lyra();
    assert!(
        pack.actor("elda")
            .expect("elda")
            .has_capability(ActorCapability::BountyRegistrar),
        "Elda should have BountyRegistrar capability"
    );

    let mut state = WorldState::new(&pack);
    let skeleton = build_floor_skeleton(1, 42);
    let spec = scripted_dungeon_floor(&pack, 1);
    let floor = materialize_floor(&skeleton, &spec, &pack);
    let delver = floor
        .actors
        .iter()
        .find(|a| a.has_capability(ActorCapability::Recoverable))
        .expect("recoverable delver")
        .clone();
    register_generated_floor(&mut state, &pack, floor);
    let corpse_id = corpse_item_id_for_actor(&delver.id);

    // 1. Revive a delver recovered from Floor 2 at Seraphine's altar.
    state.current_room_id = "revival_altar".to_string();
    state.add_item(&corpse_id);
    state.generated_world.fallen_delvers.insert(
        corpse_id.clone(),
        FallenDelverRecord {
            actor_id: delver.id.clone(),
            actor_name: delver.name.clone(),
            corpse_item_id: corpse_id.clone(),
            floor_number: 2,
            death_room_id: "floor_2_encounter_1".to_string(),
            was_allied: false,
        },
    );

    let sanctum_rt = CinderRuntime::from_state(pack.clone(), state, false).expect("sanctum rt");
    sanctum_rt
        .run_turn(&format!("do seraphine:revive_{}", delver.id))
        .expect("revive delver");
    let after_revive = sanctum_rt.export_state().expect("after revive");

    // Pending bounty: Floor 2 => 25 + 15*2 = 55 Gold, 20 + 12*2 = 44 EXP.
    assert_eq!(
        after_revive.generated_world.pending_recovery_bounties.len(),
        1
    );
    let bounty = &after_revive.generated_world.pending_recovery_bounties[0];
    assert_eq!(bounty.floor_number, 2);
    assert_eq!(bounty.gold_reward, 55);
    assert_eq!(bounty.xp_reward, 44);

    // Anonymous public Guild rumor emitted (no "Lyra" leak!).
    assert!(
        after_revive
            .generated_world
            .chronicle
            .rumors
            .iter()
            .any(|r| r.contains("Floor 2") && !r.contains("Lyra")),
        "expected anonymous Floor 2 recovery rumor, got: {:?}",
        after_revive.generated_world.chronicle.rumors
    );

    // 2. Walk to the Guild Hall -> Elda offers "Claim Recovery Bounty · <Name>".
    let mut hall_state = after_revive;
    hall_state.current_room_id = "guild_hall".to_string();
    let gold_before = hall_state.actor_stat("player", "gold");
    let xp_before = hall_state
        .combat
        .actor_xp
        .get("player")
        .copied()
        .unwrap_or(0);

    let dialogue = Arc::new(
        ScriptedDialogueGenerator::default()
            .with_reply(
                "elda",
                "Thank you for bringing them home safely—here is your bounty!",
            )
            .with_reply("maren", "Heard someone hauled a delver back from Floor 2!"),
    );
    let req_log = dialogue.request_log();
    let hall_rt =
        CinderRuntime::with_dialogue_generator(sanctum_rt.content().clone(), hall_state, dialogue)
            .expect("hall rt");

    let actor_opts = hall_rt
        .panel_options(&PanelDataSource::ActorInteractions)
        .expect("actor interactions");
    let claim_opt = actor_opts
        .iter()
        .find(|opt| opt.id == "elda:claim_recovery_bounty")
        .expect("expected Elda to offer claim_recovery_bounty");
    assert!(
        claim_opt.title.contains(&delver.name),
        "expected single bounty label to include delver name, got: {}",
        claim_opt.title
    );

    // 3. Claim the bounty -> pays Gold + EXP, clears pending list, records Elda's
    //    personal memory, and runs Elda's grounded thank-you reaction.
    let claim_turn = hall_rt
        .run_turn("do elda:claim_recovery_bounty")
        .expect("claim bounty");
    let after_claim = hall_rt.export_state().expect("after claim");
    assert_eq!(
        after_claim.actor_stat("player", "gold"),
        gold_before + 55,
        "claiming Floor 2 recovery bounty must award 55 Gold"
    );
    let xp_after = after_claim
        .combat
        .actor_xp
        .get("player")
        .copied()
        .unwrap_or(0);
    let level_after = after_claim.actor_level("player");
    assert!(
        xp_after > xp_before || level_after > 1,
        "claiming recovery bounty must award EXP (xp_before={xp_before}, xp_after={xp_after}, level={level_after})"
    );
    assert!(
        after_claim
            .generated_world
            .pending_recovery_bounties
            .is_empty(),
        "claimed bounties must be cleared"
    );
    assert!(
        !hall_rt
            .panel_options(&PanelDataSource::ActorInteractions)
            .expect("opts after claim")
            .iter()
            .any(|opt| opt.id == "elda:claim_recovery_bounty"),
        "claim option must disappear once bounties are claimed"
    );

    let claim_text = claim_turn
        .lines
        .iter()
        .map(|l| l.text.as_str())
        .collect::<Vec<_>>()
        .join(" ");
    assert!(
        claim_text.contains("55 Gold")
            && claim_text.contains("Thank you for bringing them home safely"),
        "expected bounty payout narration and Elda's grounded reaction, got: {claim_text}"
    );

    // 4. Verify Maren (PublicRumorListener) hears the anonymous public rumor in dialogue.
    let mut exchange_state = after_claim;
    exchange_state.current_room_id = "guild_exchange".to_string();
    let maren_dialogue =
        Arc::new(ScriptedDialogueGenerator::default().with_reply("maren", "Word travels fast."));
    let maren_log = maren_dialogue.request_log();
    let exchange_rt = CinderRuntime::with_dialogue_generator(
        hall_rt.content().clone(),
        exchange_state,
        maren_dialogue,
    )
    .expect("exchange rt");
    exchange_rt
        .run_turn("talk to maren Any news from the Hall?")
        .expect("talk to maren");

    let elda_reqs = req_log.lock().unwrap();
    assert!(
        elda_reqs[0]
            .subtext_notes
            .iter()
            .any(|note| note.contains("Guild recovery bounty")),
        "expected Elda's private memory of paying the bounty: {:?}",
        elda_reqs[0].subtext_notes
    );
    let maren_reqs = maren_log.lock().unwrap();
    assert!(
        maren_reqs[0]
            .subtext_notes
            .iter()
            .any(|note| note.contains("hauled a fallen delver back from Floor 2")),
        "expected Maren to hear the anonymous public recovery rumor: {:?}",
        maren_reqs[0].subtext_notes
    );
}

#[test]
fn multiple_pending_bounties_batch_cleanly_on_elda() {
    let pack = load_lyra();
    let mut state = WorldState::new(&pack);
    state.current_room_id = "guild_hall".to_string();
    state.generated_world.pending_recovery_bounties.push(
        cinder_core::engine::dungeon::RecoveryBountyRecord {
            actor_id: "npc_kaelen".to_string(),
            actor_name: "Kaelen".to_string(),
            floor_number: 1,
            gold_reward: 40,
            xp_reward: 32,
        },
    );
    state.generated_world.pending_recovery_bounties.push(
        cinder_core::engine::dungeon::RecoveryBountyRecord {
            actor_id: "npc_bram".to_string(),
            actor_name: "Bram".to_string(),
            floor_number: 3,
            gold_reward: 70,
            xp_reward: 56,
        },
    );
    let gold_before = state.actor_stat("player", "gold");

    let runtime = CinderRuntime::from_state(pack, state, false).expect("runtime");
    let opts = runtime
        .panel_options(&PanelDataSource::ActorInteractions)
        .expect("opts");
    let claim_opt = opts
        .iter()
        .find(|o| o.id == "elda:claim_recovery_bounty")
        .expect("batched claim option");
    assert_eq!(claim_opt.title, "Claim Recovery Bounties (2)");

    runtime
        .run_turn("do elda:claim_recovery_bounty")
        .expect("claim batched bounties");
    let after = runtime.export_state().expect("after batched claim");
    assert_eq!(after.actor_stat("player", "gold"), gold_before + 110);
    assert!(after.generated_world.pending_recovery_bounties.is_empty());
}
