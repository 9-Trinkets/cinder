use super::CinderRuntime;
use crate::content::types::{ContentPack, ItemKind};
use crate::engine::dungeon::{
    ActorProfileBrief, AvailableItemBrief, DungeonFloorRequest, GeneratedFloorSpec,
    PreviousFloorSummary, WorldFactKind, WorldFactUpdate, WorldFactVisibility, apply_npc_movements,
    build_floor_skeleton, build_quest_history_digest, build_quest_obligations,
    collect_conversation_digests, collect_known_dungeon_npcs, collect_party_companions,
    collect_protected_actor_ids, collect_surface_residents, commit_storyteller_commissions,
    enter_existing_floor, fallback_floor_spec, floor_threat_budget, materialize_floor_quests,
    materialize_floor_with_context, register_generated_floor, runtime_entropy_seed,
    strip_protected_actors_from_floor,
};
use crate::engine::narrative::NarrativeLines;
use crate::engine::state::{GamePhase, TurnOutcome};
use std::error::Error;
use std::sync::Arc;

impl CinderRuntime {
    /// Generates the pending uncharted dungeon floor (if any), hydrates it onto
    /// `self.content`, moves the player into its Safe Landing, and returns the
    /// arrival narration. Falls back to a deterministic floor if the designer
    /// fails. An existing floor is entered without invoking either generator.
    pub fn generate_pending_floor(&mut self) -> Result<TurnOutcome, Box<dyn Error>> {
        let (target_floor, request, skeleton, already_exists, phase) = {
            let state = self
                .state
                .lock()
                .map_err(|_| "failed to lock runtime state for floor generation")?;
            let Some(floor_number) = state.pending_floor_generation else {
                return Ok(TurnOutcome {
                    lines: Vec::new(),
                    phase: state.phase.clone(),
                });
            };
            if state.generated_world.floors.contains_key(&floor_number) {
                (floor_number, None, None, true, state.phase.clone())
            } else {
                let player_id = &self.content.settings.combat.player_actor_id;
                let hero_level = state.actor_level(player_id);
                let previous_floors: Vec<PreviousFloorSummary> = state
                    .generated_world
                    .floors
                    .values()
                    .map(|f| PreviousFloorSummary {
                        floor_number: f.floor_number,
                        title: f.title.clone(),
                        biome: f.biome.clone(),
                        summary: f.summary.clone(),
                    })
                    .collect();
                let seed = u64::from(state.clock.turn_number.wrapping_add(1))
                    ^ u64::from(state.clock.current_time_minutes)
                    ^ (u64::from(floor_number).wrapping_mul(0x517C_C1B7_2722_0A95));
                let skeleton = build_floor_skeleton(floor_number, seed);
                let mut chronicle = state.generated_world.chronicle.clone();
                chronicle.distill_from_state(self.content.as_ref(), &state);
                let recent_conversations =
                    collect_conversation_digests(self.content.as_ref(), &state);
                let known_npcs = collect_known_dungeon_npcs(self.content.as_ref(), &state, 16);
                let generation_config = self
                    .content
                    .settings
                    .dungeon
                    .as_ref()
                    .map(|dungeon| dungeon.generation.clone())
                    .unwrap_or_default();
                let roll_seed = runtime_entropy_seed(
                    floor_number,
                    state.clock.turn_number,
                    state.clock.current_time_minutes,
                );
                let party_companions = collect_party_companions(self.content.as_ref(), &state);
                let protected_actor_ids =
                    collect_protected_actor_ids(self.content.as_ref(), &state);
                let tactical_profile = state
                    .generated_world
                    .telemetry
                    .build_profile(self.content.as_ref(), &state);
                let threat_budget =
                    floor_threat_budget(floor_number, Some(&state.generated_world.telemetry));
                let quest_obligations =
                    build_quest_obligations(&state.generated_world.quests, floor_number);
                let existing_quests = build_quest_history_digest(&state.generated_world.quests);
                let mut req = DungeonFloorRequest::from_skeleton(
                    &skeleton,
                    hero_level,
                    self.content.locale.clone(),
                    self.content.settings.title.clone(),
                    previous_floors,
                )
                .with_fallback_content(
                    self.content
                        .settings
                        .dungeon
                        .as_ref()
                        .map(|dungeon| dungeon.fallback_themes.clone())
                        .unwrap_or_default(),
                    self.content
                        .settings
                        .dungeon
                        .as_ref()
                        .and_then(|dungeon| dungeon.fallback_aid_choice.clone()),
                )
                .with_actor_profiles(
                    self.content
                        .actor_profiles
                        .iter()
                        .map(|profile| ActorProfileBrief {
                            id: profile.id.clone(),
                            description: profile.description.clone(),
                            combat_role: profile.combat.as_ref().map(|combat| combat.role),
                            capabilities: profile.capabilities.clone(),
                        })
                        .collect(),
                )
                .with_campaign_context(
                    chronicle,
                    recent_conversations,
                    tactical_profile,
                    threat_budget,
                )
                .with_known_npcs(known_npcs)
                .with_generation_config(generation_config, roll_seed)
                .with_party_context(party_companions, protected_actor_ids)
                .with_quest_context(quest_obligations, existing_quests)
                .with_surface_context(
                    self.content
                        .rooms
                        .iter()
                        .filter(|room| {
                            !state
                                .generated_world
                                .floors
                                .values()
                                .any(|f| f.rooms.iter().any(|r| r.id == room.id))
                        })
                        .map(|room| room.title.clone())
                        .collect(),
                    collect_surface_residents(self.content.as_ref(), &state),
                )
                .with_available_items(
                    self.content
                        .items
                        .iter()
                        .filter(|item| {
                            !item.tags.iter().any(|t| t == "generated")
                                && (item.kind == ItemKind::Potion
                                    || item.tags.iter().any(|t| t == "trade_good"))
                        })
                        .map(|item| AvailableItemBrief {
                            id: item.id.clone(),
                            label: item.label.clone(),
                        })
                        .collect(),
                );
                if let Some(charter) = &state.generated_world.campaign {
                    req.available_campaign_cast = charter
                        .cast
                        .iter()
                        .filter(|actor| self.content.actor(&actor.actor_id()).is_none())
                        .cloned()
                        .collect();
                }
                (
                    floor_number,
                    Some(req),
                    Some(skeleton),
                    false,
                    state.phase.clone(),
                )
            }
        };

        if already_exists {
            let mut lines = NarrativeLines::default();
            {
                let mut state = self
                    .state
                    .lock()
                    .map_err(|_| "failed to lock runtime state to enter floor")?;
                if let Some(floor) = state.generated_world.floors.get(&target_floor).cloned() {
                    enter_existing_floor(
                        &mut state,
                        self.content.as_ref(),
                        &floor,
                        Some(&mut lines),
                    );
                }
            }
            return Ok(TurnOutcome {
                lines: lines.0,
                phase,
            });
        }

        // Run AI GM generation completely outside the state mutex!
        let req = request.expect("request present for uncharted floor");
        let skel = skeleton.expect("skeleton present for uncharted floor");
        let spec = self.dialogue.generate_dungeon_floor(&req).or_else(|error| {
            eprintln!("[cinder] Floor {target_floor} designer unavailable: {error}; using authored theme");
            fallback_unvisited_floor(&req, self.content.as_ref()).map_err(|fallback_error| {
                format!("failed to generate dungeon floor {target_floor}: {error}; fallback: {fallback_error}")
            })
        })?;
        let mut floor = materialize_floor_with_context(
            &skel,
            &spec,
            self.content.as_ref(),
            Some(&req.tactical_profile),
            req.threat_budget,
        );

        let mut lines = NarrativeLines::default();
        let (new_phase, updated_pack) = {
            let mut state = self
                .state
                .lock()
                .map_err(|_| "failed to lock runtime state to commit generated floor")?;
            strip_protected_actors_from_floor(&mut floor, &state, self.content.as_ref());
            apply_npc_movements(
                &mut state,
                self.content.as_ref(),
                &mut floor,
                &spec.npc_movements,
            );
            commit_storyteller_commissions(
                &mut state,
                self.content.as_ref(),
                target_floor,
                &spec.next_floor_commissions,
            );
            materialize_floor_quests(
                &mut floor,
                &mut state.generated_world.quests,
                self.content.as_ref(),
                &spec.quest_quarries,
                &req.tactical_profile.unlocked_damage_kinds,
            );
            let mut chronicle = state.generated_world.chronicle.clone();
            chronicle.record_fact(
                target_floor,
                WorldFactUpdate {
                    id: format!("dungeon_floor_{target_floor}"),
                    topics: vec![
                        format!("Floor {target_floor}"),
                        spec.title.clone(),
                        spec.biome.clone(),
                    ],
                    statement: format!(
                        "Floor {target_floor} is called {}. Its biome is {}. {}",
                        spec.title, spec.biome, spec.summary
                    ),
                    kind: WorldFactKind::Location,
                    visibility: WorldFactVisibility::Public,
                },
            );
            if let Some(delta) = spec.chronicle_delta.as_ref() {
                if let Some(charter) = &state.generated_world.campaign {
                    charter.apply_floor_delta(&mut chronicle, target_floor, delta);
                } else {
                    chronicle.apply_delta(target_floor, delta);
                }
            }
            if spec.has_npc()
                && let Some(npc_actor) = floor
                    .actors
                    .iter()
                    .find(|actor| !actor.attackable && !self.content.is_player_actor(&actor.id))
            {
                chronicle.register_floor_npc(
                    target_floor,
                    &npc_actor.id,
                    &npc_actor.name,
                    &npc_actor.profiles,
                    &spec.npc.persona_notes,
                );
            }
            chronicle.distill_from_state(self.content.as_ref(), &state);
            state.generated_world.chronicle = chronicle;
            register_generated_floor(&mut state, self.content.as_ref(), floor.clone());
            let mut updated_pack = (*self.content).clone();
            state.generated_world.apply_to(&mut updated_pack);
            enter_existing_floor(&mut state, &updated_pack, &floor, Some(&mut lines));
            if !floor.waves.is_empty() {
                let _ = crate::engine::waves::step_wave_controllers(&mut state, &updated_pack);
            }
            (state.phase.clone(), updated_pack)
        };
        self.content = Arc::new(updated_pack);

        Ok(TurnOutcome {
            lines: lines.0,
            phase: new_phase,
        })
    }

    /// Cancels a pending uncharted floor transition (e.g. if the player aborts
    /// after an error), leaving the player safely in their current room.
    pub fn cancel_pending_floor_generation(&self) -> Result<GamePhase, Box<dyn Error>> {
        let mut state = self
            .state
            .lock()
            .map_err(|_| "failed to lock runtime state to cancel transition")?;
        state.pending_floor_generation = None;
        Ok(state.phase.clone())
    }
}

fn fallback_unvisited_floor(
    request: &DungeonFloorRequest,
    content: &ContentPack,
) -> Result<GeneratedFloorSpec, String> {
    let mut spec = fallback_floor_spec(request)?;
    if let Some(id) = spec.npc.actor_id.as_deref()
        && content.actor(id).is_some()
    {
        // A fallback must not reseed an existing actor or move them off their current floor.
        if let Some(delta) = &mut spec.chronicle_delta {
            delta.cast_updates.retain(|actor| actor.id != id);
        }
        spec.npc = Default::default();
    }
    Ok(spec)
}
