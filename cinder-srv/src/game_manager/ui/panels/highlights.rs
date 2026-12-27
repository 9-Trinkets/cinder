//! Single registry of highlightable entity categories for transcript prose.
//!
//! Both current-room highlights (`interactable_labels`) and full-transcript
//! highlights (`transcript_highlight_labels`) iterate [`HighlightSource::ALL`]
//! so adding or removing a highlightable category is a one-place edit.

use cinder_core::content::types::ContentPack;
use cinder_core::engine::state::{WorldState, display_actor_name};

use super::super::{InventoryItem, LookOptionData};

/// Every category of entity name that can be highlighted in transcript prose.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum HighlightSource {
    /// Non-player actors (living & defeated, including pre-transformation names).
    Actors,
    /// Room features.
    Features,
    /// Open room exits.
    Exits,
    /// Room titles (visited rooms and destinations of open exits).
    RoomTitles,
    /// Pack items (carried, equipped, in room/features, consumed, sold).
    Items,
    /// Skills learned by the player.
    LearnedSkills,
    /// Armed permanent teleport anchors (platforms, towns, charted floors).
    TeleportAnchors,
    /// Pack currency label (e.g. `Gold`), when configured.
    Currency,
}

impl HighlightSource {
    /// Exhaustive ordered registry of enabled highlight categories.
    /// Add or remove a variant here to toggle it across the entire transcript.
    pub(crate) const ALL: &'static [HighlightSource] = &[
        HighlightSource::Actors,
        HighlightSource::Features,
        HighlightSource::Exits,
        HighlightSource::RoomTitles,
        HighlightSource::Items,
        HighlightSource::LearnedSkills,
        HighlightSource::TeleportAnchors,
        HighlightSource::Currency,
    ];
}

pub(crate) struct CurrentRoomHighlightInput<'a> {
    pub(crate) look_options: &'a [LookOptionData],
    pub(crate) exit_labels: &'a [String],
    pub(crate) current_room_items: &'a [InventoryItem],
}

/// Highlight labels for the active room (used on the latest room card and lines).
pub(crate) fn build_current_room_highlight_labels(
    content: &ContentPack,
    state: &WorldState,
    input: &CurrentRoomHighlightInput<'_>,
) -> Vec<String> {
    let mut labels = Vec::new();
    for &source in HighlightSource::ALL {
        collect_current_room(source, content, state, input, &mut labels);
    }
    dedup_sorted(labels)
}

/// Persistent highlight labels across the full transcript (all visited rooms).
pub(crate) fn build_transcript_highlight_labels(
    content: &ContentPack,
    state: &WorldState,
) -> Vec<String> {
    let mut labels = Vec::new();
    for &source in HighlightSource::ALL {
        collect_history(source, content, state, &mut labels);
    }
    dedup_sorted(labels)
}

fn collect_current_room(
    source: HighlightSource,
    content: &ContentPack,
    state: &WorldState,
    input: &CurrentRoomHighlightInput<'_>,
    out: &mut Vec<String>,
) {
    match source {
        HighlightSource::Actors => {
            out.extend(
                input
                    .look_options
                    .iter()
                    .filter(|opt| opt.id.starts_with("actor:"))
                    .map(|opt| opt.title.clone()),
            );
            collect_actors_in_room(content, state, &state.current_room_id, out);
        }
        HighlightSource::Features => {
            out.extend(
                input
                    .look_options
                    .iter()
                    .filter(|opt| opt.id.starts_with("feature:"))
                    .map(|opt| opt.title.clone()),
            );
        }
        HighlightSource::Exits => {
            out.extend(input.exit_labels.iter().cloned());
        }
        HighlightSource::RoomTitles => {
            collect_room_titles_for(content, state, &state.current_room_id, out);
        }
        HighlightSource::Items => {
            out.extend(
                input
                    .look_options
                    .iter()
                    .filter(|opt| opt.id.starts_with("item:"))
                    .map(|opt| opt.title.clone()),
            );
            out.extend(
                state
                    .inventory
                    .player_inventory
                    .keys()
                    .filter_map(|id| content.item(id).map(|item| item.label.clone())),
            );
            out.extend(
                input
                    .current_room_items
                    .iter()
                    .map(|item| item.label.clone()),
            );
        }
        HighlightSource::LearnedSkills => collect_learned_skills(content, state, out),
        HighlightSource::TeleportAnchors => collect_armed_teleports(content, state, out),
        HighlightSource::Currency => collect_currency(content, out),
    }
}

fn collect_history(
    source: HighlightSource,
    content: &ContentPack,
    state: &WorldState,
    out: &mut Vec<String>,
) {
    let player_id = &content.settings.combat.player_actor_id;
    match source {
        HighlightSource::Actors => collect_all_actors(content, state, out),
        HighlightSource::Features => collect_visited_features(content, state, player_id, out),
        HighlightSource::Exits => collect_visited_exits(content, state, player_id, out),
        HighlightSource::RoomTitles => collect_visited_room_titles(content, state, player_id, out),
        HighlightSource::Items => {
            out.extend(
                content
                    .items
                    .iter()
                    .filter(|item| !item.label.is_empty())
                    .map(|item| item.label.clone()),
            );
        }
        HighlightSource::LearnedSkills => collect_learned_skills(content, state, out),
        HighlightSource::TeleportAnchors => collect_armed_teleports(content, state, out),
        HighlightSource::Currency => collect_currency(content, out),
    }
}

fn collect_actors_in_room(
    content: &ContentPack,
    state: &WorldState,
    room_id: &str,
    out: &mut Vec<String>,
) {
    for actor in state
        .actors(content)
        .filter(|a| !content.is_player_actor(&a.id))
    {
        let current_room = state.actor_room_id(&actor.id, &actor.room_id);
        if current_room == room_id || actor.room_id == room_id {
            push_actor_names(state, actor, out);
        }
    }
}

fn collect_all_actors(content: &ContentPack, state: &WorldState, out: &mut Vec<String>) {
    for actor in state
        .actors(content)
        .filter(|a| !content.is_player_actor(&a.id))
    {
        push_actor_names(state, actor, out);
    }
}

fn push_actor_names(
    state: &WorldState,
    actor: &cinder_core::content::types::ActorDefinition,
    out: &mut Vec<String>,
) {
    let display = display_actor_name(state, actor);
    if !display.is_empty() {
        out.push(display);
    }
    if !actor.name.is_empty() {
        out.push(actor.name.clone());
    }
}

fn collect_visited_features(
    content: &ContentPack,
    state: &WorldState,
    player_id: &str,
    out: &mut Vec<String>,
) {
    for room in content
        .rooms
        .iter()
        .filter(|r| state.actor_has_visited_room(player_id, &r.id))
    {
        out.extend(
            room.features
                .iter()
                .filter(|f| !f.label.is_empty())
                .map(|f| f.label.clone()),
        );
    }
}

fn collect_visited_exits(
    content: &ContentPack,
    state: &WorldState,
    player_id: &str,
    out: &mut Vec<String>,
) {
    for room in content
        .rooms
        .iter()
        .filter(|r| state.actor_has_visited_room(player_id, &r.id))
    {
        out.extend(
            room.exits
                .iter()
                .filter(|e| !e.label.is_empty() && content.exit_is_open(state, &room.id, e))
                .map(|e| e.label.clone()),
        );
    }
}

fn collect_visited_room_titles(
    content: &ContentPack,
    state: &WorldState,
    player_id: &str,
    out: &mut Vec<String>,
) {
    for room in content
        .rooms
        .iter()
        .filter(|r| state.actor_has_visited_room(player_id, &r.id))
    {
        collect_room_titles_for(content, state, &room.id, out);
    }
}

fn collect_room_titles_for(
    content: &ContentPack,
    state: &WorldState,
    room_id: &str,
    out: &mut Vec<String>,
) {
    let Some(room) = content.room(room_id) else {
        return;
    };
    if !room.title.is_empty() {
        out.push(room.title.clone());
    }
    for exit in &room.exits {
        if content.exit_is_open(state, room_id, exit)
            && let Some(dest) = content.room(&exit.room_id)
            && !dest.title.is_empty()
        {
            out.push(dest.title.clone());
        }
    }
}

fn collect_learned_skills(content: &ContentPack, state: &WorldState, out: &mut Vec<String>) {
    let player_id = &content.settings.combat.player_actor_id;
    out.extend(
        state
            .combat
            .actor_skills
            .get(player_id)
            .into_iter()
            .flatten()
            .filter_map(|id| content.skill(id))
            .filter(|skill| !skill.label.is_empty())
            .map(|skill| skill.label.clone()),
    );
}

fn collect_armed_teleports(content: &ContentPack, state: &WorldState, out: &mut Vec<String>) {
    for anchor in &content.teleports.permanent_anchors {
        if content.teleport_anchor_is_armed(state, anchor) && !anchor.title.is_empty() {
            out.push(anchor.title.clone());
        }
    }
}

fn collect_currency(content: &ContentPack, out: &mut Vec<String>) {
    if let Some(currency) = &content.settings.currency
        && !currency.label.is_empty()
    {
        out.push(currency.label.clone());
    }
}

fn dedup_sorted(mut labels: Vec<String>) -> Vec<String> {
    labels.retain(|s| !s.trim().is_empty());
    labels.sort();
    labels.dedup();
    labels
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game_manager::ui::build_ui_snapshot;
    use cinder_core::content::types::{
        Condition, CurrencySettingsDefinition, ItemDefinition, RoomFeatureDefinition,
        SkillCastDefinition, SkillDefinition, TeleportAnchorDefinition,
    };
    use cinder_core::engine::runtime::CinderRuntime;
    use cinder_core::engine::test_fixtures::{minimal_test_pack, rebuild_test_pack_indexes};

    #[test]
    fn highlight_registry_covers_every_highlight_source_category() {
        let mut pack = minimal_test_pack();
        pack.settings.combat.player_actor_id = "player".to_string();
        pack.settings.currency = Some(CurrencySettingsDefinition {
            stat_id: "gold".to_string(),
            label: "Gold".to_string(),
            sell_rate_percent: 50,
        });
        pack.rooms[0].features.push(RoomFeatureDefinition {
            id: "hearth".to_string(),
            label: "Warm Hearth".to_string(),
            ..Default::default()
        });
        pack.rooms[1].features.push(RoomFeatureDefinition {
            id: "vault".to_string(),
            label: "Hidden Vault".to_string(),
            ..Default::default()
        });
        pack.actors
            .push(cinder_core::content::types::ActorDefinition {
                id: "seraphine".to_string(),
                name: "Seraphine".to_string(),
                room_id: "kitchen".to_string(),
                ..Default::default()
            });
        pack.items.push(ItemDefinition {
            id: "magic_stone".to_string(),
            label: "Magic Stone".to_string(),
            ..Default::default()
        });
        pack.skills.skills.extend([
            SkillDefinition {
                id: "charm".to_string(),
                label: "Charm".to_string(),
                ..Default::default()
            },
            SkillDefinition {
                id: "siphon_slash".to_string(),
                label: "Siphon Slash".to_string(),
                cast: Some(SkillCastDefinition::default()),
                ..Default::default()
            },
            SkillDefinition {
                id: "starfall_slash".to_string(),
                label: "Starfall Slash".to_string(),
                cast: Some(SkillCastDefinition::default()),
                ..Default::default()
            },
        ]);
        pack.teleports.permanent_anchors.extend([
            TeleportAnchorDefinition {
                room_id: "kitchen".to_string(),
                when: vec![Condition::StoryVar("plat_armed".to_string())],
                title: "Frost Courtyard".to_string(),
                ..Default::default()
            },
            TeleportAnchorDefinition {
                room_id: "kitchen".to_string(),
                when: vec![Condition::StoryVar("unarmed_plat".to_string())],
                title: "Locked Spire".to_string(),
                ..Default::default()
            },
        ]);
        rebuild_test_pack_indexes(&mut pack);

        let mut state = WorldState::new(&pack);
        state.story_vars.set_unchecked("plat_armed", "true");
        state.grant_actor_skill("player", "charm");
        state.grant_actor_skill("player", "siphon_slash");
        // Rename Blair to test that both pre- and post-transformation names are highlighted.
        state
            .actors
            .actor_name_overrides
            .insert("blair".to_string(), "Awakened Blair".to_string());

        let runtime = CinderRuntime::with_dialogue_generator(
            pack,
            state,
            std::sync::Arc::new(cinder_core::engine::dialogue::ScriptedDialogueGenerator::new()),
        )
        .expect("runtime");
        let snapshot = build_ui_snapshot(&runtime, "test", &[]).expect("snapshot");

        for expected in [
            "Awakened Blair",  // Actors (transformed)
            "Blair",           // Actors (pre-transformation)
            "Seraphine",       // Actors (mentioned before visiting their room)
            "Warm Hearth",     // Features
            "Lounge",          // RoomTitles (visited)
            "Kitchen",         // RoomTitles (open exit destination)
            "Magic Stone",     // Items
            "Siphon Slash",    // LearnedSkills (castable)
            "Charm",           // LearnedSkills (non-castable)
            "Frost Courtyard", // TeleportAnchors (armed)
            "Gold",            // Currency
        ] {
            assert!(
                snapshot
                    .transcript_highlight_labels
                    .iter()
                    .any(|l| l == expected),
                "expected '{expected}' in transcript_highlight_labels: {:?}",
                snapshot.transcript_highlight_labels
            );
        }
        for exit in &runtime.content().rooms[0].exits {
            assert!(
                snapshot.transcript_highlight_labels.contains(&exit.label),
                "expected visited exit '{}' in transcript_highlight_labels",
                exit.label
            );
        }

        for excluded in ["Hidden Vault", "Starfall Slash", "Locked Spire"] {
            assert!(
                !snapshot
                    .transcript_highlight_labels
                    .iter()
                    .any(|l| l == excluded),
                "unexpected '{excluded}' in transcript_highlight_labels"
            );
        }
    }
}
