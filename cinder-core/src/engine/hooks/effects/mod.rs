mod actors;
mod movement;
mod narrative;

use crate::content::types::ContentPack;
use crate::engine::narrative::NarrativeLines;
use crate::engine::state::{ActorStance, WorldState};
use crate::engine::world_mutation::{WorldMutation, WorldMutationApplier};
use serde::{Deserialize, Deserializer};
use serde_json::Value;

#[derive(Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(crate) enum WorldHookEffect {
    AdjustPairStat {
        participant_a_id: String,
        participant_b_id: String,
        stat: String,
        #[serde(deserialize_with = "deserialize_i32ish")]
        delta: i32,
    },
    AdjustActorStat {
        actor_id: String,
        stat: String,
        #[serde(deserialize_with = "deserialize_i32ish")]
        delta: i32,
    },
    /// Turns an actor into an ally (and optionally a follower). `messages` are
    /// pack-authored message keys rendered with `{actor}` for narration.
    ConvertActorToAlly {
        actor_id: String,
        #[serde(default)]
        follows_player: bool,
        #[serde(default)]
        messages: Vec<String>,
    },
    /// Sets an actor's stance and follower state directly.
    SetActorStance {
        actor_id: String,
        stance: ActorStance,
        #[serde(default)]
        follows_player: bool,
        #[serde(default)]
        messages: Vec<String>,
    },
    /// Sets the stance of matching living actors carrying `tag`.
    SetStanceByTag(SetStanceByTagEffect),
    /// Sets a content-authored standing order for any actor, driving
    /// AI-controlled parties without requiring the actor to be allied.
    SetPartyOrder { actor_id: String, order: String },
    /// Sets a content-authored standing order for every living actor carrying
    /// `tag` (e.g. advance a whole role group reactively).
    SetPartyOrderByTag { tag: String, order: String },
    /// Moves one or more actors to a designated room.
    #[serde(alias = "move_actor")]
    MoveActors {
        #[serde(default)]
        actor_id: Option<String>,
        #[serde(default)]
        tag: Option<String>,
        #[serde(default)]
        stance: Option<ActorStance>,
        /// Moves every living actor that follows the player, wherever they are.
        #[serde(default)]
        following_player: bool,
        room_id: String,
    },
    /// Sets a story variable (e.g. a flag marking a boss as defeated) and
    /// optionally narrates pack-authored message keys afterward.
    SetStoryVar {
        key: String,
        value: String,
        #[serde(default)]
        messages: Vec<String>,
    },
    /// Grants a declared skill to an actor. Omitted actor id targets the player.
    GrantSkill {
        skill_id: String,
        #[serde(default)]
        actor_id: Option<String>,
    },
    AcquireItem {
        item_id: String,
        #[serde(default)]
        from_actor_id: Option<String>,
    },
    /// Defeats every living actor carrying `tag`.
    DefeatActorsByTag { tag: String },
    /// Plot beat rendered through the pack's message table.
    NarrateMessage {
        key: String,
        #[serde(default)]
        vars: Vec<(String, String)>,
        #[serde(default)]
        generate_commentary: bool,
    },
    /// Wakes every allied, living, dormant actor in the player's room whose
    /// stage `stage_id` is triggered by a story variable, by setting that
    /// variable. `none_message` is narrated when there was no one to wake.
    AwakenAlliesInRoom {
        stage_id: String,
        #[serde(default)]
        none_message: String,
    },
    /// Instantiates a new runtime actor from an authored template.
    SpawnActor {
        template_id: String,
        #[serde(default)]
        room_id: Option<String>,
        #[serde(default)]
        stance: Option<ActorStance>,
        #[serde(default)]
        follows_player: bool,
        #[serde(default)]
        messages: Vec<String>,
        #[serde(default)]
        scale_with_actor_id: Option<String>,
        #[serde(default)]
        scale_stat: Option<String>,
        #[serde(default)]
        max_active_instances: Option<usize>,
        #[serde(default)]
        max_instances_messages: Vec<String>,
    },
    /// In-room character speech rendered in dialogue style and tracked in conversation memory.
    ActorSpeech(ActorSpeechEffect),
}

/// Payload for [`WorldHookEffect::SetStanceByTag`].
#[derive(Debug, Deserialize)]
pub(crate) struct SetStanceByTagEffect {
    pub tag: String,
    pub stance: ActorStance,
    #[serde(default)]
    pub from_stances: Vec<ActorStance>,
    #[serde(default)]
    pub follows_player: bool,
    #[serde(default)]
    pub messages: Vec<String>,
}

/// Payload for [`WorldHookEffect::ActorSpeech`].
#[derive(Debug, Deserialize)]
pub(crate) struct ActorSpeechEffect {
    pub actor_id: String,
    #[serde(default)]
    pub target_id: Option<String>,
    #[serde(default)]
    pub text: Option<String>,
    #[serde(default)]
    pub key: Option<String>,
    #[serde(default)]
    pub vars: Vec<(String, String)>,
}

impl WorldHookEffect {
    pub fn apply(
        &self,
        state: &mut WorldState,
        content: &ContentPack,
        input: &Value,
        mut lines: Option<&mut NarrativeLines>,
    ) -> Result<(), String> {
        if self.try_apply_actor_effect(state, content, input, lines.as_deref_mut())? {
            return Ok(());
        }
        self.apply_world_or_narrative_effect(state, content, input, lines)
    }

    fn try_apply_actor_effect(
        &self,
        state: &mut WorldState,
        content: &ContentPack,
        input: &Value,
        lines: Option<&mut NarrativeLines>,
    ) -> Result<bool, String> {
        match self {
            WorldHookEffect::AdjustPairStat {
                participant_a_id,
                participant_b_id,
                stat,
                delta,
            } => {
                WorldMutationApplier::new(state, content).apply(
                    &WorldMutation::AdjustPairStat {
                        participant_a_id: participant_a_id.clone(),
                        participant_b_id: participant_b_id.clone(),
                        stat: stat.clone(),
                        delta: *delta,
                    },
                )?;
            }
            WorldHookEffect::AdjustActorStat {
                actor_id,
                stat,
                delta,
            } => {
                WorldMutationApplier::new(state, content).apply(
                    &WorldMutation::AdjustActorStat {
                        actor_id: actor_id.clone(),
                        stat: stat.clone(),
                        delta: *delta,
                    },
                )?;
            }
            WorldHookEffect::ConvertActorToAlly {
                actor_id,
                follows_player,
                messages,
            } => {
                self.apply_convert_actor_to_ally(
                    state,
                    content,
                    actor_id,
                    *follows_player,
                    messages,
                    lines,
                );
            }
            WorldHookEffect::SetActorStance {
                actor_id,
                stance,
                follows_player,
                messages,
            } => {
                self.apply_set_actor_stance(
                    state,
                    content,
                    actor_id,
                    *stance,
                    *follows_player,
                    messages,
                    lines,
                );
            }
            WorldHookEffect::SetStanceByTag(effect) => {
                self.apply_set_stance_by_tag(state, content, effect, lines);
            }
            WorldHookEffect::SetPartyOrder { actor_id, order } => {
                state.set_authored_party_order(actor_id, order.clone());
            }
            WorldHookEffect::SetPartyOrderByTag { tag, order } => {
                state.set_party_order_by_tag(content, tag, order);
            }
            WorldHookEffect::AwakenAlliesInRoom {
                stage_id,
                none_message,
            } => {
                self.apply_awaken_allies_in_room(
                    state,
                    content,
                    input,
                    stage_id,
                    none_message,
                    lines,
                );
            }
            WorldHookEffect::GrantSkill { skill_id, actor_id } => {
                self.apply_grant_skill(state, content, skill_id, actor_id.as_deref())?;
            }
            WorldHookEffect::DefeatActorsByTag { tag } => {
                state.defeat_actors_by_tag(content, tag);
            }
            WorldHookEffect::SpawnActor { .. } => {
                self.apply_spawn_actor(state, content, lines);
            }
            _ => return Ok(false),
        }
        Ok(true)
    }

    fn apply_world_or_narrative_effect(
        &self,
        state: &mut WorldState,
        content: &ContentPack,
        input: &Value,
        lines: Option<&mut NarrativeLines>,
    ) -> Result<(), String> {
        match self {
            WorldHookEffect::MoveActors {
                actor_id,
                tag,
                stance,
                following_player,
                room_id,
            } => {
                self.apply_move_actors(
                    state,
                    content,
                    actor_id.as_deref(),
                    tag.as_deref(),
                    *stance,
                    *following_player,
                    room_id,
                    lines,
                );
            }
            WorldHookEffect::SetStoryVar {
                key,
                value,
                messages,
            } => {
                self.apply_set_story_var(state, content, key, value, messages, lines);
            }
            WorldHookEffect::AcquireItem {
                item_id,
                from_actor_id,
            } => {
                self.apply_acquire_item(state, content, item_id, from_actor_id.as_deref(), lines);
            }
            WorldHookEffect::NarrateMessage {
                key,
                vars,
                generate_commentary,
            } => {
                self.apply_narrate_message(content, input, key, vars, *generate_commentary, lines);
            }
            WorldHookEffect::ActorSpeech(effect) => {
                self.apply_actor_speech(state, content, effect, lines);
            }
            _ => {}
        }
        Ok(())
    }
}

pub(crate) fn deserialize_i32ish<'de, D>(deserializer: D) -> Result<i32, D::Error>
where
    D: Deserializer<'de>,
{
    let value = Value::deserialize(deserializer)?;
    match value {
        Value::Number(number) => number
            .as_i64()
            .ok_or_else(|| serde::de::Error::custom("delta must be an integer"))
            .and_then(|value| {
                i32::try_from(value).map_err(|_| serde::de::Error::custom("delta out of range"))
            }),
        Value::String(text) => text
            .parse::<i32>()
            .map_err(|_| serde::de::Error::custom("delta string must parse as i32")),
        other => Err(serde::de::Error::custom(format!(
            "delta must be an integer or integer string, got {other}"
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::test_fixtures::{minimal_test_pack, rebuild_test_pack_indexes};

    fn effect(value: serde_json::Value) -> WorldHookEffect {
        serde_json::from_value(value).expect("deserialize hook effect")
    }

    #[test]
    fn set_party_order_effect_drives_non_allied_ai_party_members() {
        let mut content = minimal_test_pack();
        content.settings.combat.health_stat_id = "stamina".to_string();
        content
            .actors
            .iter_mut()
            .find(|actor| actor.id == "casey")
            .expect("casey fixture")
            .tags = vec!["pawn".to_string()];
        rebuild_test_pack_indexes(&mut content);
        let mut state = WorldState::new(&content);
        state.set_stance("casey", ActorStance::Hostile);

        let single = effect(serde_json::json!({
            "kind": "set_party_order",
            "actor_id": "casey",
            "order": "deploy d7c1",
        }));
        single
            .apply(&mut state, &content, &serde_json::json!({}), None)
            .expect("apply single order");
        assert_eq!(
            state.party_order(&content, "casey"),
            Some("deploy d7c1".to_string())
        );

        let by_tag = effect(serde_json::json!({
            "kind": "set_party_order_by_tag",
            "tag": "pawn",
            "order": "advance",
        }));
        by_tag
            .apply(&mut state, &content, &serde_json::json!({}), None)
            .expect("apply order by tag");
        assert_eq!(
            state.party_order(&content, "casey"),
            Some("advance".to_string())
        );
    }

    #[test]
    fn move_actors_by_tag_and_alias_moves_actors() {
        let mut content = minimal_test_pack();
        content.settings.combat.health_stat_id = "stamina".to_string();
        content
            .actors
            .iter_mut()
            .find(|actor| actor.id == "casey")
            .expect("casey fixture")
            .tags = vec!["minion".to_string()];
        rebuild_test_pack_indexes(&mut content);
        let mut state = WorldState::new(&content);
        state.current_room_id = "room_b".to_string();
        state.set_actor_room("casey", "room_a");
        state.set_stance("casey", ActorStance::Allied);

        // move_actors by tag to "player"
        let move_tag = effect(serde_json::json!({
            "kind": "move_actors",
            "tag": "minion",
            "stance": "allied",
            "room_id": "player",
        }));
        move_tag
            .apply(&mut state, &content, &serde_json::json!({}), None)
            .expect("apply move_actors by tag");
        assert_eq!(state.actor_room_id("casey", ""), "room_b");

        // legacy alias "move_actor" for single actor to explicit room
        let move_single = effect(serde_json::json!({
            "kind": "move_actor",
            "actor_id": "casey",
            "room_id": "garden",
        }));
        move_single
            .apply(&mut state, &content, &serde_json::json!({}), None)
            .expect("apply move_actor alias");
        assert_eq!(state.actor_room_id("casey", ""), "garden");
    }
}
