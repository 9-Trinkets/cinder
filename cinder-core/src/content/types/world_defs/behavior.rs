use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

/// Actor movement behavior declared in `behavior.json`. Attacks and support
/// are defined as autonomous uses in `skills.json`; movement hold rules remain
/// here because they constrain navigation rather than execute a skill.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct BehaviorDefinition {
    #[serde(default)]
    pub defaults: BehaviorActorDefinition,
    #[serde(default)]
    pub actors: BTreeMap<String, BehaviorActorDefinition>,
}

impl BehaviorDefinition {
    /// Default movement hold rule for packs that do not author a custom
    /// `behavior.json`: living hostile actors in the player's room hold still.
    pub fn default_hostile_hold() -> Self {
        Self {
            defaults: BehaviorActorDefinition {
                hold: Some(serde_json::json!({
                    "rule": "effect_table",
                    "rule_config": {
                        "cases_path": "rules",
                        "next_on_match": "complete",
                        "next_on_default": "complete",
                        "default_payload_template": { "effects": [] }
                    },
                    "input_overlay": {
                        "rules": [
                            {
                                "conditions": [
                                    { "path": "actor.stance", "operator": "equal", "value": "hostile" },
                                    { "path": "actor.alive", "operator": "equal", "value": true },
                                    { "path": "world.in_player_room", "operator": "equal", "value": true }
                                ],
                                "payload_template": { "kind": "hold" }
                            }
                        ]
                    }
                })),
            },
            actors: BTreeMap::new(),
        }
    }
}

/// The hold rule for one actor (or for the pack default). Per-actor entries
/// override the correspondingly-named field of the default; a field left
/// `null` inherits the default.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct BehaviorActorDefinition {
    /// `effect_table` rule returning `[{ "kind": "hold" }]` when the actor must
    /// stay put (blocking movement), or `[]` when it is free to move.
    #[serde(default)]
    pub hold: Option<Value>,
}

impl BehaviorActorDefinition {
    pub fn resolved_with_default(
        &self,
        default: &BehaviorActorDefinition,
    ) -> BehaviorActorDefinition {
        BehaviorActorDefinition {
            hold: self.hold.clone().or_else(|| default.hold.clone()),
        }
    }
}
