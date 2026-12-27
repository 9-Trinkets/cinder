use crate::content::types::ActorCombatRole;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActorProfileBrief {
    pub id: String,
    pub description: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub combat_role: Option<ActorCombatRole>,
    #[serde(default)]
    pub merchant: bool,
}

pub(super) fn format_actor_profile_section(profiles: &[ActorProfileBrief]) -> String {
    if profiles.is_empty() {
        return "- No actor profiles are available.".to_string();
    }
    profiles
        .iter()
        .map(|profile| {
            let kind = profile
                .combat_role
                .map(ActorCombatRole::as_str)
                .or(profile.merchant.then_some("merchant"))
                .unwrap_or("noncombat");
            format!("- {} ({kind}): {}", profile.id, profile.description)
        })
        .collect::<Vec<_>>()
        .join("\n")
}
