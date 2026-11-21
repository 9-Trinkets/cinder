use crate::content::types::{ContentPack, ItemKind};
use crate::engine::events::WorldEvent;
use crate::engine::state::WorldState;
use crate::engine::turn_runner::types::PlannedTurn;

use super::matching::matching_items;

pub(crate) fn plan_use_command(
    content: &ContentPack,
    planner_state: &WorldState,
    target: &str,
    planned: &mut PlannedTurn,
) -> bool {
    let target = target.trim();
    if target.is_empty() {
        planned.events.push(WorldEvent::ActionRejected {
            message: content
                .render_message("error.use_empty", &[])
                .unwrap_or_else(|| "What do you want to use?".to_string()),
        });
        return false;
    }
    let candidates = matching_items(content, target);
    let held = candidates
        .iter()
        .copied()
        .filter(|item| planner_state.has_item(&item.id))
        .collect::<Vec<_>>();
    if held.len() > 1 {
        planned.events.push(WorldEvent::ActionRejected {
            message: content
                .render_message("error.use_ambiguous", &[("target", target)])
                .unwrap_or_else(|| format!("Which item do you mean by '{target}'?")),
        });
        return false;
    }
    if let Some(item) = held.first().copied() {
        if item.use_hook.is_empty() {
            let is_key = item.kind == ItemKind::Key;
            let message = if is_key {
                content
                    .render_message("error.use_no_unlock", &[("item", item.label.as_str())])
                    .unwrap_or_else(|| {
                        format!("There is nothing to unlock here with the {}.", item.label)
                    })
            } else {
                content
                    .render_message("error.use_cannot", &[("item", item.label.as_str())])
                    .unwrap_or_else(|| format!("You cannot use the {}.", item.label))
            };
            planned.events.push(WorldEvent::ActionRejected { message });
            return false;
        }
        planned.events.push(WorldEvent::PlayerUsedItem {
            item_id: item.id.clone(),
        });
        return true;
    }
    if let Some(item) = candidates.first() {
        planned.events.push(WorldEvent::ActionRejected {
            message: content
                .render_message("error.use_not_carrying", &[("item", item.label.as_str())])
                .unwrap_or_else(|| format!("You are not carrying the {}.", item.label)),
        });
    } else {
        planned.events.push(WorldEvent::ActionRejected {
            message: content
                .render_message("error.use_not_have", &[("target", target)])
                .unwrap_or_else(|| format!("You don't have '{target}'.")),
        });
    }
    false
}
