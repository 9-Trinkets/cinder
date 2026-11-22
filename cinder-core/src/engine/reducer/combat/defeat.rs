use crate::content::types::{
    ContentPack, ItemStorageTarget, LevelDefinition, XpDistributionMode, XpRecipientMode,
};
use crate::engine::hook_ids;
use crate::engine::hooks::apply_narrating_world_hook_effects;
use crate::engine::narrative::NarrativeLines;
use crate::engine::reducer::observation::render_story_text;
use crate::engine::reducer::summaries::summarize_actor_names;
use crate::engine::state::{ActorRelationship, GamePhase, WorldState, display_actor_name};
use serde_json::json;
use std::collections::BTreeMap;

use super::{VEC_EMPTY_TAGS, actor_display_name};
use crate::engine::reducer::handlers::push_message;

/// Runs the shared defeat sequence for an actor whose health reached zero.
pub(in crate::engine::reducer) fn defeat_actor(
    state: &mut WorldState,
    content: &ContentPack,
    actor_id: &str,
    room_id: &str,
    lines: &mut NarrativeLines,
) {
    let actor_room = state.actor_current_room_id(content, actor_id).to_string();
    let death_room = if !actor_room.is_empty() {
        actor_room.as_str()
    } else {
        room_id
    };
    let actor_name = actor_display_name(state, content, actor_id);
    let is_civilian = state.actor(content, actor_id).is_some_and(|actor| {
        actor
            .tags
            .iter()
            .any(|tag| tag == "civilian" || tag == "offering")
    });
    let is_allied = state.stance(actor_id) == crate::engine::state::ActorStance::Allied;
    if (death_room == state.current_room_id || room_id == state.current_room_id)
        && !is_civilian
        && !is_allied
        && let Some(line) =
            content.render_message("combat.actor_defeated", &[("actor", actor_name.as_str())])
    {
        lines.narration(line);
    }
    spawn_defeat_drops(state, content, actor_id, death_room, lines);
    apply_narrating_world_hook_effects(
        state,
        content,
        hook_ids::ACTOR_DEFEATED,
        json!({
            "actor_id": actor_id,
            "actor_name": actor_name,
            "room_id": death_room,
            "tags": state
                .actor(content, actor_id)
                .map(|actor| &actor.tags)
                .unwrap_or(&VEC_EMPTY_TAGS),
            "story_vars": state.story_vars.to_map(),
        }),
        lines,
    )
    .unwrap_or_else(|error| eprintln!("[cinder] hook warning (actor.defeated): {error}"));
    award_defeat_xp(state, content, actor_id, lines);
    crate::engine::reducer::protection::handle_protected_actor_defeat(
        state,
        content,
        actor_id,
        &actor_name,
        lines,
    );
    let followers = state.followers_of(content, actor_id);
    let health_stat_id = if content.settings.combat.health_stat_id.is_empty() {
        "hp"
    } else {
        &content.settings.combat.health_stat_id
    };
    let living_followers: Vec<String> = followers
        .into_iter()
        .filter(|id| {
            !state.actor_is_defeated(id, health_stat_id) && !state.actor_is_offstage(content, id)
        })
        .collect();
    if let Some((new_leader, rest)) = living_followers.split_first() {
        if let Some(order) = state.party_order(content, actor_id) {
            state
                .relations
                .party_orders
                .insert(new_leader.clone(), order);
        }
        if let Some(party) = state.party_of_actor(actor_id) {
            let party_id = party.id.clone();
            if let Some(p) = state.parties.get_mut(&party_id) {
                p.leader = Some(new_leader.clone());
            }
        }
        state.set_followed_actor(new_leader, None);
        for follower_id in rest {
            state.set_followed_actor(follower_id, Some(new_leader));
        }
    }
    state.set_followed_actor(actor_id, None);
    state.set_relationship(actor_id, ActorRelationship::default());
}

/// Awards the defeated actor's full XP independently to each party member and
/// applies the recipient's own level table.
fn award_defeat_xp(
    state: &mut WorldState,
    content: &ContentPack,
    defeated_actor_id: &str,
    lines: &mut NarrativeLines,
) {
    let Some(xp) = state
        .actor(content, defeated_actor_id)
        .map(|actor| actor.xp_drop)
    else {
        return;
    };
    let player_actor_id = &content.settings.combat.player_actor_id;
    if xp == 0 || content.level_table(player_actor_id).is_empty() {
        return;
    }
    let targets = xp_recipients(state, content);
    let awards = distribute_xp(
        xp,
        targets.len(),
        content.settings.combat.xp_distribution.mode,
    );
    let mut leveled: Vec<(String, u32)> = Vec::new();
    let mut unlocked_skills: Vec<(String, String)> = Vec::new();
    for (target, award) in targets.into_iter().zip(awards) {
        if award == 0 {
            continue;
        }
        let mut accrued = state
            .combat
            .actor_xp
            .get(&target)
            .copied()
            .unwrap_or(0)
            .saturating_add(award);
        let mut level = state
            .combat
            .actor_level
            .get(&target)
            .copied()
            .unwrap_or(1)
            .max(1);
        let mut gained = 0;
        while let Some(definition) = content.level_definition(&target, level) {
            if accrued < definition.exp_required {
                break;
            }
            accrued -= definition.exp_required;
            level += 1;
            gained += 1;
            // Apply growth while the new level (and thus the new natural max
            // for health) is already recorded, so the health clamp cannot eat
            // the level's own +hp growth.
            *state.combat.actor_level.entry(target.clone()).or_insert(1) = level;
            for (stat, delta) in &definition.stat_changes {
                if let Err(error) = state.adjust_actor_stat(content, &target, stat, *delta) {
                    eprintln!("[cinder] level stat error ({target}/{stat}): {error}");
                }
            }
            grant_level_unlocks(state, &target, definition, &mut unlocked_skills);
        }
        state.combat.actor_xp.insert(target.clone(), accrued);
        *state.combat.actor_level.entry(target.clone()).or_insert(1) = level;
        if gained > 0 {
            state.recheck_actor_skill_levels(&target);
            leveled.push((target, level));
        }
    }
    let mut follower_levels = BTreeMap::<u32, Vec<String>>::new();
    for (actor_id, new_level) in leveled {
        let name = content
            .actor(&actor_id)
            .map(|actor| display_actor_name(state, actor))
            .unwrap_or_else(|| actor_id.clone());
        if actor_id == *player_actor_id {
            let level = new_level.to_string();
            push_message(
                lines,
                content,
                "combat.level_up",
                &[("actor_name", name.as_str()), ("level", level.as_str())],
            );
        } else {
            follower_levels.entry(new_level).or_default().push(name);
        }
    }
    for (new_level, actor_names) in follower_levels {
        let count = actor_names.len();
        let key = if count >= 4 && content.messages.contains_key("combat.party_level_up_large") {
            Some("combat.party_level_up_large")
        } else if count > 1 && content.messages.contains_key("combat.party_level_up_group") {
            Some("combat.party_level_up_group")
        } else {
            None
        };
        if let Some(key) = key {
            let actors = summarize_actor_names(content, &actor_names).unwrap_or_default();
            let count = count.to_string();
            let level = new_level.to_string();
            push_message(
                lines,
                content,
                key,
                &[
                    ("actors", actors.as_str()),
                    ("count", count.as_str()),
                    ("level", level.as_str()),
                ],
            );
        } else {
            for actor_name in actor_names {
                let level = new_level.to_string();
                push_message(
                    lines,
                    content,
                    "combat.level_up",
                    &[
                        ("actor_name", actor_name.as_str()),
                        ("level", level.as_str()),
                    ],
                );
            }
        }
    }
    narrate_unlocked_skills(state, content, player_actor_id, unlocked_skills, lines);
}

pub fn apply_actor_xp_award(
    state: &mut WorldState,
    content: &ContentPack,
    target: &str,
    award: u32,
    player_actor_id: &str,
    lines: &mut NarrativeLines,
) {
    if award == 0 {
        return;
    }
    let mut accrued = state
        .combat
        .actor_xp
        .get(target)
        .copied()
        .unwrap_or(0)
        .saturating_add(award);
    let mut level = state
        .combat
        .actor_level
        .get(target)
        .copied()
        .unwrap_or(1)
        .max(1);
    let mut gained = 0;
    let mut unlocked_skills: Vec<(String, String)> = Vec::new();
    while let Some(definition) = content.level_definition(target, level) {
        if accrued < definition.exp_required {
            break;
        }
        accrued -= definition.exp_required;
        level += 1;
        gained += 1;
        *state
            .combat
            .actor_level
            .entry(target.to_string())
            .or_insert(1) = level;
        for (stat, delta) in &definition.stat_changes {
            if let Err(error) = state.adjust_actor_stat(content, target, stat, *delta) {
                eprintln!("[cinder] level stat error ({target}/{stat}): {error}");
            }
        }
        grant_level_unlocks(state, target, definition, &mut unlocked_skills);
    }
    state.combat.actor_xp.insert(target.to_string(), accrued);
    *state
        .combat
        .actor_level
        .entry(target.to_string())
        .or_insert(1) = level;
    if gained > 0 {
        state.recheck_actor_skill_levels(target);
        let name = content
            .actor(target)
            .map(|actor| display_actor_name(state, actor))
            .unwrap_or_else(|| target.to_string());
        let level_str = level.to_string();
        push_message(
            lines,
            content,
            "combat.level_up",
            &[("actor_name", name.as_str()), ("level", level_str.as_str())],
        );
        narrate_unlocked_skills(state, content, player_actor_id, unlocked_skills, lines);
        if target == player_actor_id {
            check_and_dispatch_supply_drops(state, content, level, lines);
        }
    }
}

pub(crate) fn check_and_dispatch_supply_drops(
    state: &mut WorldState,
    content: &ContentPack,
    player_level: u32,
    lines: &mut NarrativeLines,
) {
    let completed_wave: usize = state
        .story_vars
        .get(&format!(
            "{}_wave_completed",
            content.settings.title.to_lowercase()
        ))
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);

    for drop in &content.supply_drops {
        let rank_met = drop.min_rank > 0 && player_level >= drop.min_rank;
        let wave_met = drop.min_wave.is_some_and(|w| completed_wave >= w);
        if rank_met || wave_met {
            let var_key = format!("supply_drop_dispatched:{}", drop.id);
            if state.story_vars.get(&var_key).is_some() {
                continue;
            }
            state.story_vars.set_unchecked(&var_key, "true");
            if !drop.crate_feature_id.is_empty() && !drop.room_id.is_empty() {
                state.set_feature_state(content, &drop.room_id, &drop.crate_feature_id, "dropped");
            }
            if let Some(announcement) = &drop.announcement {
                if !announcement.speaker.is_empty() {
                    lines.push(crate::engine::narrative::NarrativeLine::speech(
                        announcement.speaker.clone(),
                        None,
                        announcement.text.clone(),
                    ));
                } else {
                    lines.narration(announcement.text.clone());
                }
            }
        }
    }
}

fn grant_level_unlocks(
    state: &mut WorldState,
    actor_id: &str,
    definition: &LevelDefinition,
    unlocked_skills: &mut Vec<(String, String)>,
) {
    for skill_id in &definition.unlocks {
        if state.grant_actor_skill(actor_id, skill_id) {
            unlocked_skills.push((actor_id.to_string(), skill_id.clone()));
        }
    }
}

fn narrate_unlocked_skills(
    state: &WorldState,
    content: &ContentPack,
    player_actor_id: &str,
    unlocked_skills: Vec<(String, String)>,
    lines: &mut NarrativeLines,
) {
    for (actor_id, skill_id) in unlocked_skills {
        let skill_label = content
            .skill(&skill_id)
            .map(|s| s.label.as_str())
            .unwrap_or(skill_id.as_str());
        let actor_name = content
            .actor(&actor_id)
            .map(|actor| display_actor_name(state, actor))
            .unwrap_or_else(|| actor_id.clone());
        if actor_id == player_actor_id {
            push_message(
                lines,
                content,
                "combat.player_skill_unlocked",
                &[("skill_label", skill_label), ("skill", &skill_id)],
            );
        } else {
            push_message(
                lines,
                content,
                "combat.skill_unlocked",
                &[
                    ("actor_name", actor_name.as_str()),
                    ("skill_label", skill_label),
                    ("skill", &skill_id),
                ],
            );
        }
    }
}

fn spawn_defeat_drops(
    state: &mut WorldState,
    content: &ContentPack,
    actor_id: &str,
    room_id: &str,
    lines: &mut NarrativeLines,
) {
    let resolved = state.drain_actor_inventory(actor_id);
    if resolved.is_empty() {
        return;
    }
    let mut dropped_labels = Vec::new();
    for (item_id, count) in &resolved {
        for _ in 0..*count {
            state.add_item_to_storage(item_id, ItemStorageTarget::CurrentRoom, room_id);
        }
        if let Some(item) = content.item(item_id) {
            dropped_labels.push(if *count > 1 {
                format!("{} x{count}", item.label)
            } else {
                item.label.clone()
            });
        }
    }
    if dropped_labels.is_empty() {
        return;
    }
    if room_id == state.current_room_id {
        let actor_name = actor_display_name(state, content, actor_id);
        if let Some(line) = content.render_message(
            "combat.defeat_drop",
            &[
                ("actor", actor_name.as_str()),
                ("items", content.join_list(&dropped_labels).as_str()),
                ("room", room_id),
            ],
        ) {
            lines.narration(line);
        }
    }
}

pub(in crate::engine::reducer) fn defeat_player_if_dead(
    state: &mut WorldState,
    content: &ContentPack,
    lines: &mut NarrativeLines,
) {
    if state.phase != GamePhase::Active {
        return;
    }
    let combat = &content.settings.combat;
    if !content.stats.actor.contains_key(&combat.health_stat_id) {
        return;
    }
    if state.effective_actor_stat(content, &combat.player_actor_id, &combat.health_stat_id) > 0 {
        return;
    }
    lines.narration(render_story_text(&combat.player_defeat_text, state));
    state.phase = GamePhase::GameEnded;
}

fn xp_recipients(state: &WorldState, content: &ContentPack) -> Vec<String> {
    let player_actor_id = &content.settings.combat.player_actor_id;
    let mut recipients = vec![player_actor_id.clone()];
    if content.settings.combat.xp_distribution.recipients == XpRecipientMode::PlayerAndFollowers {
        let mut followers = state
            .relations
            .relationships
            .iter()
            .filter(|(actor_id, relationship)| {
                actor_id.as_str() != player_actor_id && relationship.follows_player
            })
            .map(|(actor_id, _)| actor_id.clone())
            .collect::<Vec<_>>();
        followers.sort();
        recipients.extend(followers);
    }
    recipients
}

fn distribute_xp(xp: u32, recipient_count: usize, mode: XpDistributionMode) -> Vec<u32> {
    if recipient_count == 0 {
        return Vec::new();
    }
    match mode {
        XpDistributionMode::FullEach => vec![xp; recipient_count],
        XpDistributionMode::SplitEvenly => {
            let count = recipient_count as u32;
            let base = xp / count;
            let remainder = xp % count;
            (0..recipient_count)
                .map(|index| base + u32::from((index as u32) < remainder))
                .collect()
        }
    }
}
