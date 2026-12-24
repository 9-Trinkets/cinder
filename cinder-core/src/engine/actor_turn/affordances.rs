use crate::content::types::{ActionDefinition, ContentPack};
use crate::engine::dialogue::ActorTurnAffordanceOption;
use std::error::Error;

#[derive(Debug, Clone)]
pub(crate) struct ActorAffordanceCandidate {
    pub(crate) order: usize,
    pub(crate) visible_by_default: bool,
    pub(crate) option: ActorTurnAffordanceOption,
}

impl ActorAffordanceCandidate {
    pub(crate) fn new(action: &ActionDefinition, option: ActorTurnAffordanceOption) -> Self {
        Self {
            order: action.ui.sort_order,
            visible_by_default: action.npc.as_ref().is_none_or(|n| n.visible_by_default),
            option,
        }
    }
}

pub(crate) fn require_actor_affordance_for_command_id<'a>(
    content: &'a ContentPack,
    command_id: &str,
) -> Result<&'a ActionDefinition, Box<dyn Error>> {
    content
        .actions
        .iter()
        .find(|action| action.id == command_id && action.npc.is_some())
        .ok_or_else(|| {
            Box::new(std::io::Error::other(format!(
                "missing actor affordance for command '{command_id}'"
            ))) as Box<dyn Error>
        })
}
