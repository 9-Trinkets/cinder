use crate::content::types::{
    Condition, ContentPack, FeatureRecyclerDefinition, ItemDefinition, RoomFeatureDefinition,
};
use crate::engine::conditions::{ConditionContext, all_hold};
use crate::engine::runtime::{CinderRuntime, PanelOption};
use crate::engine::state::WorldState;

/// Returns true when a static feature interaction is superseded by the dynamic
/// recycler menu options (either the batch recycle action, a `recycle*` action,
/// or a per-item interaction gated on carrying a recyclable item/tag).
pub(crate) fn is_recycler_managed_interaction(
    content: &ContentPack,
    feature: &RoomFeatureDefinition,
    recycler: Option<&FeatureRecyclerDefinition>,
    interaction_id: &str,
) -> bool {
    let batch_id = recycler
        .map(|r| r.batch_interaction_id.as_str())
        .unwrap_or("recycle_all");
    if interaction_id == batch_id || interaction_id.starts_with("recycle") {
        return true;
    }
    let accepted_tags = recycler.map(|r| r.accepted_tags.as_slice()).unwrap_or(&[]);
    feature
        .interactions
        .iter()
        .find(|i| i.id == interaction_id)
        .is_some_and(|interaction| {
            interaction.when.iter().any(|cond| match cond {
                Condition::Carries(req) => {
                    accepted_tags.iter().any(|tag| tag == req)
                        || content
                            .item(req)
                            .is_some_and(|item| is_recyclable(item, accepted_tags))
                }
                _ => false,
            })
        })
}

pub(crate) fn recycler_panel_options(
    runtime: &CinderRuntime,
    state: &WorldState,
    feature: &RoomFeatureDefinition,
    recycler: Option<&FeatureRecyclerDefinition>,
    verb: &str,
) -> Vec<PanelOption> {
    let accepted_tags = recycler.map(|r| r.accepted_tags.as_slice()).unwrap_or(&[]);
    let (total_count, mut carried_items) = carried_recyclable_items(runtime, state, accepted_tags);
    carried_items.sort_by(|a, b| a.0.cmp(&b.0));

    let mut options = Vec::new();
    let batch_interaction_id = recycler
        .map(|r| r.batch_interaction_id.as_str())
        .unwrap_or("recycle_all");

    if total_count > 1 {
        let batch_title = recycler
            .and_then(|r| r.batch_label.clone())
            .unwrap_or_else(|| format!("Recycle all items in {}", feature.label));
        options.push(PanelOption {
            id: format!("{}:{batch_interaction_id}", feature.id),
            title: batch_title,
            command: format!("{verb} {}:{batch_interaction_id}", feature.id),
            menu_text: String::new(),
            group: None,
        });
    }

    let action_verb = recycler.map(|r| r.verb.as_str()).unwrap_or("Feed");
    let mut seen_individual = std::collections::HashSet::new();
    for (item_id, item) in carried_items {
        let title = if let Some(template) = recycler.and_then(|r| r.item_label_template.as_deref())
        {
            template.replace("{item}", &item.label)
        } else {
            format!("{action_verb} {} into {}", item.label, feature.label)
        };
        let interaction_id =
            resolve_recycle_interaction_id(runtime, state, feature, item, &item_id);

        if !seen_individual.insert((title.clone(), interaction_id.clone())) {
            continue;
        }

        options.push(PanelOption {
            id: format!("{}:{interaction_id}", feature.id),
            title,
            command: format!("{verb} {}:{interaction_id}", feature.id),
            menu_text: String::new(),
            group: None,
        });
    }

    options
}

fn carried_recyclable_items<'a>(
    runtime: &'a CinderRuntime,
    state: &WorldState,
    accepted_tags: &[String],
) -> (u32, Vec<(String, &'a ItemDefinition)>) {
    let mut total_count = 0;
    let mut carried = Vec::new();
    for (item_id, count) in &state.inventory.player_inventory {
        if *count == 0 {
            continue;
        }
        if let Some(item) = runtime.content.item(item_id) {
            if is_recyclable(item, accepted_tags) {
                total_count += *count;
                carried.push((item_id.clone(), item));
            }
        }
    }
    (total_count, carried)
}

fn is_recyclable(item: &ItemDefinition, accepted_tags: &[String]) -> bool {
    item.recycle_xp.is_some()
        || !item.conditional_recycle_xp.is_empty()
        || item
            .tags
            .iter()
            .any(|t| accepted_tags.iter().any(|at| at == t))
}

fn resolve_recycle_interaction_id(
    runtime: &CinderRuntime,
    state: &WorldState,
    feature: &RoomFeatureDefinition,
    item: &ItemDefinition,
    item_id: &str,
) -> String {
    let ctx = ConditionContext::new(&runtime.content, state, &state.current_room_id);
    for interaction in &feature.interactions {
        let matches_item = interaction.when.iter().any(|c| match c {
            crate::content::types::Condition::Carries(req) => {
                req == item_id
                    || req == &item.id
                    || item.tags.iter().any(|t| t == req)
                    || item.aliases.iter().any(|a| a == req)
            }
            _ => false,
        });
        if matches_item && all_hold(&interaction.when, &ctx) {
            return interaction.id.clone();
        }
    }

    format!("recycle:{item_id}")
}
