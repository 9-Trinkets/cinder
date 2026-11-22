use crate::content::types::{FeatureRecyclerDefinition, ItemDefinition, RoomFeatureDefinition};
use crate::engine::runtime::{CinderRuntime, PanelOption};
use crate::engine::state::WorldState;

pub(crate) fn recycler_panel_options(
    runtime: &CinderRuntime,
    state: &WorldState,
    feature: &RoomFeatureDefinition,
    recycler: Option<&FeatureRecyclerDefinition>,
    verb: &str,
) -> Vec<PanelOption> {
    let accepted_tags = recycler.map(|r| r.accepted_tags.as_slice()).unwrap_or(&[]);
    let mut carried_items = carried_recyclable_items(runtime, state, accepted_tags);
    carried_items.sort_by(|a, b| a.0.cmp(&b.0));

    let mut options = Vec::new();
    let batch_interaction_id = recycler
        .map(|r| r.batch_interaction_id.as_str())
        .unwrap_or("burn_all_husks");

    if carried_items.len() > 1 {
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
    for (item_id, item) in carried_items {
        let title = if let Some(template) = recycler.and_then(|r| r.item_label_template.as_deref())
        {
            template.replace("{item}", &item.label)
        } else {
            format!("{action_verb} {} into {}", item.label, feature.label)
        };
        let interaction_id = resolve_recycle_interaction_id(state, feature, item, &item_id);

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
) -> Vec<(String, &'a ItemDefinition)> {
    let mut carried = Vec::new();
    for (item_id, count) in &state.inventory.player_inventory {
        if *count == 0 {
            continue;
        }
        if let Some(item) = runtime.content.item(item_id) {
            if is_recyclable(item, accepted_tags) {
                for _ in 0..*count {
                    carried.push((item_id.clone(), item));
                }
            }
        }
    }
    carried
}

fn is_recyclable(item: &ItemDefinition, accepted_tags: &[String]) -> bool {
    item.recycle_xp.is_some()
        || item.tags.iter().any(|t| {
            accepted_tags.iter().any(|at| at == t)
                || t == "husk"
                || t == "burnable"
                || t == "bio_waste"
        })
        || item.id.starts_with("husk")
        || item.id.contains("husk")
        || item.label.to_ascii_lowercase().contains("husk")
}

fn resolve_recycle_interaction_id(
    state: &WorldState,
    feature: &RoomFeatureDefinition,
    item: &ItemDefinition,
    item_id: &str,
) -> String {
    // For Soma quest backwards compatibility:
    if item.tags.iter().any(|t| t == "slime_mite_husk_1") {
        "burn_mite_husk_1".to_string()
    } else if item.tags.iter().any(|t| t == "slime_mite_husk_2") {
        "burn_mite_husk_2".to_string()
    } else if item.tags.iter().any(|t| t == "slime_stalker_husk_1") {
        "burn_stalker_husk_1".to_string()
    } else if item_id == "slime_mite_husk"
        && state.story_vars.get("mission_0_completed") != Some(&"true".to_string())
    {
        if state.story_vars.get("mission_0_first_husk_burned") != Some(&"true".to_string()) {
            "burn_morning_mite_husk_1".to_string()
        } else {
            "burn_morning_mite_husk_2".to_string()
        }
    } else {
        let archetype = husk_archetype(item);
        let candidate_interaction = format!("burn_{archetype}_husk");
        if feature
            .interactions
            .iter()
            .any(|i| i.id == candidate_interaction)
        {
            format!("{candidate_interaction}:{item_id}")
        } else {
            format!("recycle:{item_id}")
        }
    }
}

fn husk_archetype(item: &ItemDefinition) -> &'static str {
    if item
        .tags
        .iter()
        .any(|t| t == "slime_stalker_husk" || t == "slime_stalker")
        || item.id.contains("stalker")
    {
        "stalker"
    } else if item.tags.iter().any(|t| t == "frost_crawler_husk") || item.id.contains("crawler") {
        "crawler"
    } else if item.tags.iter().any(|t| t == "chitin_burrower_husk") || item.id.contains("burrower")
    {
        "burrower"
    } else if item.tags.iter().any(|t| t == "spore_hulk_husk") || item.id.contains("hulk") {
        "hulk"
    } else if item.tags.iter().any(|t| t == "thorn_strider_husk") || item.id.contains("strider") {
        "strider"
    } else {
        "mite"
    }
}
