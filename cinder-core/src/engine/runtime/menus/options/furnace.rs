use crate::content::types::ItemDefinition;
use crate::engine::runtime::{CinderRuntime, PanelOption};
use crate::engine::state::WorldState;

pub(crate) fn furnace_burn_options(
    runtime: &CinderRuntime,
    state: &WorldState,
    verb: &str,
) -> Vec<PanelOption> {
    let mut carried_husks = carried_husks(runtime, state);
    carried_husks.sort_by(|a, b| a.0.cmp(&b.0));

    let mut options = Vec::new();
    if carried_husks.len() > 1 {
        options.push(PanelOption {
            id: "reclamation_furnace:burn_all_husks".to_string(),
            title: format!(
                "Feed all husks into furnace ({} husks)",
                carried_husks.len()
            ),
            command: format!("{verb} reclamation_furnace:burn_all_husks"),
            menu_text: String::new(),
            group: None,
        });
    }

    for (item_id, item) in carried_husks {
        let archetype = husk_archetype(item);
        let title = format!("Feed {} into furnace", item.label);
        let interaction_id = furnace_interaction_id(state, item, &item_id, archetype);

        options.push(PanelOption {
            id: format!("reclamation_furnace:{interaction_id}"),
            title,
            command: format!("{verb} reclamation_furnace:{interaction_id}"),
            menu_text: String::new(),
            group: None,
        });
    }

    options
}

fn carried_husks<'a>(
    runtime: &'a CinderRuntime,
    state: &WorldState,
) -> Vec<(String, &'a ItemDefinition)> {
    let mut carried = Vec::new();
    for (item_id, count) in &state.inventory.player_inventory {
        if *count == 0 {
            continue;
        }
        if let Some(item) = runtime.content.item(item_id) {
            if is_husk_item(item) {
                for _ in 0..*count {
                    carried.push((item_id.clone(), item));
                }
            }
        }
    }
    carried
}

fn is_husk_item(item: &ItemDefinition) -> bool {
    item.tags.iter().any(|t| {
        t == "husk" || t == "slime_mite_husk" || t == "slime_stalker_husk" || t == "burnable"
    }) || item.id.starts_with("husk")
        || item.label.to_ascii_lowercase().contains("husk")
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

fn furnace_interaction_id(
    state: &WorldState,
    item: &ItemDefinition,
    item_id: &str,
    archetype: &str,
) -> String {
    if item.tags.iter().any(|t| t == "slime_mite_husk_1") {
        "burn_mite_husk_1".to_string()
    } else if item.tags.iter().any(|t| t == "slime_mite_husk_2") {
        "burn_mite_husk_2".to_string()
    } else if item.tags.iter().any(|t| t == "slime_stalker_husk_1") {
        "burn_stalker_husk_1".to_string()
    } else if archetype == "mite"
        && item_id == "slime_mite_husk"
        && state.story_vars.get("mission_0_completed") != Some(&"true".to_string())
    {
        if state.story_vars.get("mission_0_first_husk_burned") != Some(&"true".to_string()) {
            "burn_morning_mite_husk_1".to_string()
        } else {
            "burn_morning_mite_husk_2".to_string()
        }
    } else {
        format!("burn_{archetype}_husk:{item_id}")
    }
}
