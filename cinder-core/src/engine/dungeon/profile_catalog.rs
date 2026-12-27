use crate::content::types::{ActorCapability, ActorCombatRole};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActorProfileBrief {
    pub id: String,
    pub description: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub combat_role: Option<ActorCombatRole>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub capabilities: Vec<ActorCapability>,
}

pub(super) fn format_actor_profile_section(profiles: &[ActorProfileBrief]) -> String {
    if profiles.is_empty() {
        return "- No actor profiles are available.".to_string();
    }
    profiles
        .iter()
        .map(|profile| {
            let kind = profile.combat_role.map_or_else(
                || {
                    if profile.capabilities.is_empty() {
                        "noncombat".to_string()
                    } else {
                        profile
                            .capabilities
                            .iter()
                            .map(|capability| capability.as_str())
                            .collect::<Vec<_>>()
                            .join(", ")
                    }
                },
                |role| role.as_str().to_string(),
            );
            format!("- {} ({kind}): {}", profile.id, profile.description)
        })
        .collect::<Vec<_>>()
        .join("\n")
}
