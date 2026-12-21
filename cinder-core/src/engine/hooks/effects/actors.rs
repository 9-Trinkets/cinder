use super::{SetStanceByTagEffect, WorldHookEffect};
use crate::content::types::{ContentPack, TransformationTrigger};
use crate::engine::narrative::NarrativeLines;
use crate::engine::reducer::handlers::push_rendered_message;
use crate::engine::state::{ActorStance, SpawnActorConfig, SpawnActorOutcome, WorldState};
use serde_json::Value;

impl WorldHookEffect {
    pub(super) fn apply_convert_actor_to_ally(
        &self,
        state: &mut WorldState,
        content: &ContentPack,
        actor_id: &str,
        follows_player: bool,
        messages: &[String],
        lines: Option<&mut NarrativeLines>,
    ) {
        self.apply_set_actor_stance(
            state,
            content,
            actor_id,
            ActorStance::Allied,
            follows_player,
            messages,
            lines,
        );
        if follows_player {
            let _ = state.assign_party_order(content, actor_id, "follow".to_string());
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn apply_set_actor_stance(
        &self,
        state: &mut WorldState,
        content: &ContentPack,
        actor_id: &str,
        stance: ActorStance,
        follows_player: bool,
        messages: &[String],
        lines: Option<&mut NarrativeLines>,
    ) {
        state.set_actor_stance(content, actor_id, stance, follows_player);
        if let Some(lines) = lines {
            let actor_name = content
                .actor(actor_id)
                .map(|actor| actor.name.as_str())
                .unwrap_or(actor_id);
            for key in messages {
                if let Some(line) = content.render_message(key, &[("actor", actor_name)]) {
                    lines.narration(line);
                }
            }
        }
    }

    pub(super) fn apply_set_stance_by_tag(
        &self,
        state: &mut WorldState,
        content: &ContentPack,
        effect: &SetStanceByTagEffect,
        lines: Option<&mut NarrativeLines>,
    ) {
        let SetStanceByTagEffect {
            tag,
            stance,
            from_stances,
            follows_player,
            messages,
        } = effect;
        let changed =
            state.set_actor_stance_by_tag(content, tag, *stance, from_stances, *follows_player);
        if let Some(lines) = lines {
            for (_actor_id, actor_name) in changed {
                for key in messages {
                    if let Some(line) =
                        content.render_message(key, &[("actor", actor_name.as_str())])
                    {
                        lines.narration(line);
                    }
                }
            }
        }
    }

    pub(super) fn apply_awaken_allies_in_room(
        &self,
        state: &mut WorldState,
        content: &ContentPack,
        input: &Value,
        stage_id: &str,
        none_message: &str,
        lines: Option<&mut NarrativeLines>,
    ) {
        let health_stat_id = &content.settings.combat.health_stat_id;
        let room_id = state.current_room_id.clone();
        let triggers: Vec<(String, String)> = state
            .actors(content)
            .filter(|actor| {
                !content.is_player_actor(&actor.id)
                    && state.stance(&actor.id) == ActorStance::Allied
                    && !state.actor_is_defeated(&actor.id, health_stat_id)
                    && !state.actor_is_offstage(content, &actor.id)
                    && !state.actor_is_imprisoned(content, &actor.id)
                    && state.actor_is_in_room(content, &actor.id, &room_id)
                    && !state.is_actor_transformed(&actor.id, stage_id)
            })
            .filter_map(|actor| {
                let stage = actor
                    .transformations
                    .iter()
                    .find(|stage| stage.id == stage_id)?;
                match &stage.trigger {
                    TransformationTrigger::StoryVar { key, value } => {
                        Some((key.clone(), value.clone()))
                    }
                    _ => None,
                }
            })
            .collect();
        for (key, value) in &triggers {
            state.story_vars.set_unchecked(key, value);
        }
        if triggers.is_empty() && !none_message.is_empty() {
            self.apply_narrate_message(content, input, none_message, &[], false, lines);
        }
    }

    pub(super) fn apply_grant_skill(
        &self,
        state: &mut WorldState,
        content: &ContentPack,
        skill_id: &str,
        actor_id: Option<&str>,
    ) -> Result<(), String> {
        if content.skill(skill_id).is_none() {
            return Err(format!("hook grants unknown skill '{skill_id}'"));
        }
        let actor_id = actor_id.unwrap_or(&content.settings.combat.player_actor_id);
        if state.actor(content, actor_id).is_none() {
            return Err(format!("hook grants skill to unknown actor '{actor_id}'"));
        }
        state.grant_actor_skill(actor_id, skill_id);
        Ok(())
    }

    pub(super) fn apply_spawn_actor(
        &self,
        state: &mut WorldState,
        content: &ContentPack,
        lines: Option<&mut NarrativeLines>,
    ) {
        let WorldHookEffect::SpawnActor {
            template_id,
            room_id,
            stance,
            follows_player,
            messages,
            scale_with_actor_id,
            scale_stat,
            max_active_instances,
            max_instances_messages,
        } = self
        else {
            return;
        };

        let config = SpawnActorConfig {
            template_id,
            room_id: room_id.as_deref(),
            stance: *stance,
            follows_player: *follows_player,
            scale_with_actor_id: scale_with_actor_id.as_deref(),
            scale_stat: scale_stat.as_deref(),
            max_active_instances: *max_active_instances,
        };

        match state.spawn_actor(content, config) {
            SpawnActorOutcome::Success(info) => {
                if let Some(lines) = lines {
                    let hp_str = info.scaled_hp.to_string();
                    let str_str = info.scaled_str.to_string();
                    let intel_str = info.scaled_intel.to_string();
                    let scaler_val_str = info.scaler_val.to_string();
                    for key in messages {
                        if let Some(line) = content.render_message(
                            key,
                            &[
                                ("actor", info.actor_name.as_str()),
                                ("instance_id", info.instance_id.as_str()),
                                ("room_id", info.target_room_id.as_str()),
                                ("hp", hp_str.as_str()),
                                ("strength", str_str.as_str()),
                                ("intelligence", intel_str.as_str()),
                                ("intel", scaler_val_str.as_str()),
                            ],
                        ) {
                            push_rendered_message(lines, content, line, content.message_voice(key));
                        }
                    }
                }
            }
            SpawnActorOutcome::CapacityExceeded { max, template_name } => {
                if let Some(lines) = lines {
                    let max_str = max.to_string();
                    for key in max_instances_messages {
                        if let Some(line) = content.render_message(
                            key,
                            &[
                                ("actor", template_name.as_str()),
                                ("template_id", template_id.as_str()),
                                ("max", max_str.as_str()),
                            ],
                        ) {
                            push_rendered_message(lines, content, line, content.message_voice(key));
                        }
                    }
                }
            }
            SpawnActorOutcome::TemplateNotFound => {}
        }
    }
}
