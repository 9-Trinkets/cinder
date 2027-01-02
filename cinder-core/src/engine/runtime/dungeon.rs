use super::CinderRuntime;
use crate::content::types::{ContentPack, ItemKind};
use crate::engine::dungeon::arc::{ArcPlanningRequest, place_beat};
use crate::engine::dungeon::quests_rescue;
use crate::engine::dungeon::{
    ActorProfileBrief, AvailableItemBrief, DungeonFloorRequest, GeneratedFloor, GeneratedFloorSpec,
    PreviousFloorSummary, WorldFactKind, WorldFactUpdate, WorldFactVisibility, apply_npc_movements,
    build_floor_skeleton, build_quest_history_digest, build_quest_obligations,
    collect_conversation_digests, collect_known_dungeon_npcs, collect_party_companions,
    collect_protected_actor_ids, collect_surface_residents, commit_storyteller_commissions,
    enter_existing_floor, floor_threat_budget, materialize_floor_quests,
    materialize_floor_with_context, register_generated_floor, runtime_entropy_seed,
    strip_protected_actors_from_floor,
};
use crate::engine::generation::Failure;
use crate::engine::narrative::NarrativeLines;
use crate::engine::state::{GamePhase, TurnOutcome, WorldState};
use std::error::Error;
use std::sync::Arc;

fn floor_failure(error: &str) -> Failure {
    use crate::engine::dungeon::DesignDeskRole;
    for role in DesignDeskRole::ALL {
        if let Some(detail) = error.strip_prefix(role.label()) {
            if detail.starts_with(" invalid JSON") {
                return Failure::new("invalid_response", "floor.invalid_draft", role.role_name());
            }
            if detail.starts_with(" failed (attempt") {
                return Failure::provider(detail, role.role_name());
            }
        }
    }
    if error.starts_with("missing required Design Desk")
        || error.starts_with("Design Desk workflow role")
    {
        Failure::new("configuration", "floor.workflow", "workflow")
    } else {
        let failure = Failure::provider(error, "floor_generation");
        if failure.category == "timeout" {
            failure
        } else {
            Failure::new("unclassified", "floor.unclassified", "floor_generation")
        }
    }
}

fn commit_floor_quests(
    state: &mut WorldState,
    content: &ContentPack,
    floor: &mut GeneratedFloor,
    spec: &mut GeneratedFloorSpec,
    request: &DungeonFloorRequest,
) {
    let standalone_budget = 2 - usize::from(request.planned_arc_beat.is_some());
    if state.generated_world.planned_quest_arcs {
        for commission in &mut spec.next_floor_commissions {
            commission.arc_id.clear();
            commission.arc_title.clear();
            commission.follows_quest_id.clear();
        }
    }
    let commissions = &spec.next_floor_commissions;
    commit_storyteller_commissions(
        state,
        content,
        floor.floor_number,
        &commissions[..commissions.len().min(standalone_budget)],
    );
    materialize_floor_quests(
        floor,
        &mut state.generated_world.quests,
        content,
        &spec.quest_quarries,
        &request.tactical_profile.unlocked_damage_kinds,
    );
    if request.planned_arc_beat.is_some() {
        place_beat(
            state,
            content,
            floor,
            &spec.quest_quarries,
            &request.tactical_profile.unlocked_damage_kinds,
            spec.planned_commission.take(),
        );
    }
}

impl CinderRuntime {
    /// Generates the pending uncharted dungeon floor (if any), hydrates it onto
    /// `self.content`, moves the player into its Safe Landing, and returns the
    /// arrival narration. Idempotent: if the requested floor already exists,
    /// enters it immediately without invoking the AI GM.
    pub fn generate_pending_floor(&mut self) -> Result<TurnOutcome, Box<dyn Error>> {
        self.prepare_pending_arc()?;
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
                req.planned_arc_beat = state
                    .generated_world
                    .active_arc
                    .as_ref()
                    .and_then(|arc| arc.ready_beat(&state.generated_world.quests))
                    .cloned();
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
        let mut spec = crate::engine::generation::observe(
            crate::engine::generation::Operation::Floor,
            || self.dialogue.generate_dungeon_floor(&req),
            |result| result.as_ref().err().map(|error| floor_failure(error)),
        )
        .map_err(|e| format!("failed to generate dungeon floor {target_floor}: {e}"))?;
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
            commit_floor_quests(
                &mut state,
                self.content.as_ref(),
                &mut floor,
                &mut spec,
                &req,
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
            quests_rescue::seed_corpse(&mut state, self.content.as_ref(), &floor);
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

    fn prepare_pending_arc(&self) -> Result<(), Box<dyn Error>> {
        let (floor, request) = {
            let state = self
                .state
                .lock()
                .map_err(|_| "failed to lock runtime state for arc planning")?;
            let Some(floor) = state.pending_floor_generation else {
                return Ok(());
            };
            if state.generated_world.floors.contains_key(&floor) {
                return Ok(());
            }
            let Some(request) = ArcPlanningRequest::for_world(self.content.as_ref(), &state) else {
                return Ok(());
            };
            (floor, request)
        };
        let arc = request.generate(self.dialogue.as_ref()).map_err(|error| {
            eprintln!("[cinder] quest arc planning failed on Floor {floor}: {error}");
            "quest arc planning failed"
        })?;
        let mut state = self
            .state
            .lock()
            .map_err(|_| "failed to lock runtime state to install quest arc")?;
        if state.pending_floor_generation == Some(floor)
            && ArcPlanningRequest::for_world(self.content.as_ref(), &state)
                .is_some_and(|current| current.ordinal == request.ordinal)
        {
            state.generated_world.active_arc = Some(arc);
        }
        Ok(())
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

#[cfg(test)]
mod tests {
    use super::floor_failure;

    #[test]
    fn floor_failure_distinguishes_specialist_timeout_from_rejected_draft() {
        let timeout = floor_failure("lead designer failed (attempt 4): role timed out after 45s");
        assert_eq!(
            (timeout.category, timeout.stage),
            ("timeout", "dungeon_lead_designer")
        );

        let draft = floor_failure("encounter designer invalid JSON (attempt 4): invalid enemy");
        assert_eq!(
            (draft.reason, draft.stage),
            ("floor.invalid_draft", "dungeon_encounter_designer")
        );
    }
}
