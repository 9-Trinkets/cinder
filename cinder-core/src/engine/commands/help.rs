use crate::content::types::{ActionSurface, ContentPack};
use std::collections::BTreeMap;

pub(crate) fn player_command_help_text(content: &ContentPack) -> String {
    player_command_help_lines(content).join("\n")
}

pub(crate) fn player_command_suggestions(content: &ContentPack) -> String {
    let mut suggestions = player_command_examples(content);
    suggestions.push("help".to_string());
    suggestions.push("quit".to_string());
    suggestions.join(", ")
}

fn player_command_help_lines(content: &ContentPack) -> Vec<String> {
    let mut groups: BTreeMap<String, Vec<String>> = BTreeMap::new();

    if let Some(party) = content
        .settings
        .player_party()
        .filter(|party| !party.initial_orders.is_empty())
    {
        let directives = party.directives();
        let usage = if directives.is_empty() {
            "<directive>".to_string()
        } else {
            directives.join("|")
        };
        groups
            .entry("general".to_string())
            .or_default()
            .push(format!("- order <party member> {usage}"));
    }

    for action in content
        .actions
        .iter()
        .filter(|a| a.player_enabled && !a.phrases.is_empty())
    {
        let Some(metadata) = &action.player_command else {
            continue;
        };
        if metadata.usage.is_empty() {
            continue;
        }
        let group = if action.group.is_empty() {
            "general"
        } else {
            action.group.as_str()
        };
        let line = format!("- {}", metadata.usage);
        groups.entry(group.to_string()).or_default().push(line);
    }
    let order = [
        "observe",
        "observation",
        "move",
        "movement",
        "interact",
        "interaction",
        "social",
        "conversation",
        "combat",
        "territory",
        "items",
        "support",
        "book",
        "service",
        "act",
        "general",
    ];
    let mut lines = Vec::new();
    let mut ordered_groups: Vec<(String, Vec<String>)> = Vec::new();
    for group in order {
        if let Some(entries) = groups.remove(group) {
            ordered_groups.push((group.to_string(), entries));
        }
    }
    ordered_groups.extend(groups);
    for (group, entries) in ordered_groups {
        if !lines.is_empty() {
            lines.push(String::new());
        }
        let label = content
            .render_message(&format!("help.group.{group}"), &[])
            .or_else(|| content.render_message("help.group.general", &[]))
            .unwrap_or(group);
        lines.push(format!("— {} —", label));
        for line in entries {
            if !lines.contains(&line) {
                lines.push(line);
            }
        }
    }
    lines
}

fn player_command_examples(content: &ContentPack) -> Vec<String> {
    let mut examples = Vec::new();
    collect_primary_examples(content, &mut examples);
    if examples.is_empty() {
        collect_fallback_examples(content, &mut examples);
    }
    examples
}

fn collect_primary_examples(content: &ContentPack, examples: &mut Vec<String>) {
    for action in content.actions.iter() {
        if !action.player_enabled
            || action.phrases.is_empty()
            || !action.ui.has_surface(ActionSurface::Bar)
            || !action.available.when.is_empty()
        {
            continue;
        }
        if let Some(metadata) = &action.player_command {
            if !metadata.example.is_empty() && !examples.contains(&metadata.example) {
                examples.push(metadata.example.clone());
            }
        }
    }
}

fn collect_fallback_examples(content: &ContentPack, examples: &mut Vec<String>) {
    for action in content
        .actions
        .iter()
        .filter(|a| a.player_enabled && !a.phrases.is_empty())
        .take(4)
    {
        if let Some(metadata) = &action.player_command {
            if !metadata.example.is_empty() && !examples.contains(&metadata.example) {
                examples.push(metadata.example.clone());
            }
        }
    }
}
