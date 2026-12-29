use super::PlayerCommand;
use crate::content::types::{ActionVerbKind, PartyOrderKind};

impl ActionVerbKind {
    pub(crate) fn resolve_command(
        &self,
        action_id: &str,
        remainder: Option<&str>,
    ) -> PlayerCommand {
        match self {
            ActionVerbKind::Take => VerbGrammar::parse_take(remainder),
            ActionVerbKind::Give => VerbGrammar::parse_give(remainder),
            ActionVerbKind::Drop => PlayerCommand::Drop {
                target: remainder.unwrap_or_default().to_string(),
            },
            ActionVerbKind::Equip => PlayerCommand::Equip {
                target: remainder.unwrap_or_default().to_string(),
            },
            ActionVerbKind::Unequip => PlayerCommand::Unequip {
                target: remainder.unwrap_or_default().to_string(),
            },
            ActionVerbKind::Use => PlayerCommand::Use {
                target: remainder.unwrap_or_default().to_string(),
            },
            ActionVerbKind::Authored => PlayerCommand::Authored {
                command_id: action_id.to_string(),
                input: remainder.map(str::to_string),
            },
        }
    }
}

/// Natural language preposition grammar parsing for item commands.
struct VerbGrammar;

impl VerbGrammar {
    fn parse_take(remainder: Option<&str>) -> PlayerCommand {
        let Some(remainder) = remainder.map(str::trim).filter(|s| !s.is_empty()) else {
            return PlayerCommand::Take {
                target: String::new(),
            };
        };

        if let Some(target) = remainder.strip_prefix("off ") {
            return PlayerCommand::Unequip {
                target: target.trim().to_string(),
            };
        }

        let lower = remainder.to_ascii_lowercase();
        if let Some(idx) = lower.find(" from ") {
            let item_target = remainder[..idx].trim().to_string();
            let actor_reference = remainder[idx + " from ".len()..].trim().to_string();
            if !item_target.is_empty() && !actor_reference.is_empty() {
                return PlayerCommand::TakeFromPartyMember {
                    item_target,
                    actor_reference,
                };
            }
        }

        PlayerCommand::Take {
            target: remainder.to_string(),
        }
    }

    fn parse_give(remainder: Option<&str>) -> PlayerCommand {
        let Some(remainder) = remainder.map(str::trim).filter(|s| !s.is_empty()) else {
            return PlayerCommand::GiveToPartyMember {
                item_target: String::new(),
                actor_reference: String::new(),
            };
        };

        let lower = remainder.to_ascii_lowercase();
        if let Some(to_idx) = lower.rfind(" to ") {
            let before_to = remainder[..to_idx].trim();
            let before_to_lower = lower[..to_idx].trim();
            let to_actor = remainder[to_idx + " to ".len()..].trim().to_string();
            if let Some(from_idx) = before_to_lower.rfind(" from ") {
                let item_target = before_to[..from_idx].trim().to_string();
                let from_actor = before_to[from_idx + " from ".len()..].trim().to_string();
                if !item_target.is_empty() && !from_actor.is_empty() && !to_actor.is_empty() {
                    return PlayerCommand::TransferBetweenPartyMembers {
                        item_target,
                        from_actor_reference: from_actor,
                        to_actor_reference: to_actor,
                    };
                }
            }
            PlayerCommand::GiveToPartyMember {
                item_target: before_to.to_string(),
                actor_reference: to_actor,
            }
        } else {
            PlayerCommand::GiveToPartyMember {
                item_target: remainder.to_string(),
                actor_reference: String::new(),
            }
        }
    }
}

/// A pack-defined party directive assigned to a member (`order <member>
/// <directive>`). Any single-word directive id is accepted; whether it does
/// anything reflects the pack's `OrderIs` combat rules.
pub(super) fn party_order_phrase(trimmed: &str) -> Option<(String, PartyOrderKind)> {
    if !trimmed.to_ascii_lowercase().starts_with("order ") {
        return None;
    }
    let remainder = trimmed["order ".len()..].trim();
    let lower = remainder.to_ascii_lowercase();
    if let Some(pos) = lower.find(" deploy") {
        if pos > 0 && lower.as_bytes()[pos] == b' ' {
            let actor_reference = remainder[..pos].trim();
            let after_deploy = remainder[pos + " deploy".len()..].trim();
            let order = if after_deploy.is_empty() {
                "deploy".to_string()
            } else {
                format!("deploy {after_deploy}")
            };
            if !actor_reference.is_empty() {
                return Some((actor_reference.to_string(), order));
            }
        }
    }
    let (actor_reference, order) = remainder.rsplit_once(' ')?;
    let order = order.trim().to_ascii_lowercase();
    if order.is_empty() {
        return None;
    }
    let actor_reference = actor_reference.trim();
    (!actor_reference.is_empty()).then(|| (actor_reference.to_string(), order))
}

pub(super) fn parse_follow_command(trimmed: &str) -> Option<PlayerCommand> {
    let lower = trimmed.to_ascii_lowercase();
    if lower == "unfollow" || lower == "stop following" || lower == "follow" {
        return Some(PlayerCommand::Follow { target: None });
    }
    let rest = lower
        .strip_prefix("follow:")
        .or_else(|| lower.strip_prefix("follow "))?;
    let rest_trimmed = rest.trim();
    if rest_trimmed.is_empty() || rest_trimmed == "none" || rest_trimmed == "nobody" {
        return Some(PlayerCommand::Follow { target: None });
    }
    let target = trimmed[(trimmed.len() - rest.len())..].trim();
    Some(PlayerCommand::Follow {
        target: Some(target.to_string()),
    })
}
