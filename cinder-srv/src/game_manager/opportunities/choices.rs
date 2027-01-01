use std::collections::BTreeSet;

use cinder_core::{
    content::types::{ContentPack, SkillDefinition},
    engine::{
        dungeon::quests::QuestStatus,
        opportunities::{
            choice_options,
            choices::{ChoiceOption, Decision},
        },
        state::{GamePhase, WorldState},
    },
};

use crate::game_manager::{
    build_runtime_impl,
    ui::{PanelOptionData, UiSnapshot, build_ui_snapshot},
};

pub(super) fn record(
    state: &mut WorldState,
    pack: (&str, ContentPack),
    saved: &str,
    panel: &str,
    turn: u32,
    ids: &[String],
) -> Result<bool, String> {
    if turn != state.clock.turn_number || state.phase != GamePhase::Active || ids.is_empty() {
        return Ok(false);
    }
    let runtime = build_runtime_impl(pack.1, saved)?;
    let ui = build_ui_snapshot(&runtime, pack.0, &[])?;
    let Some(options) = ui
        .panel_options
        .get(panel)
        .filter(|_| reachable(&ui, panel))
    else {
        return Ok(false);
    };
    let ids: BTreeSet<_> = ids.iter().map(String::as_str).collect();
    let mut ledger = std::mem::take(&mut state.choices);
    let mut recorded = false;
    for option in options
        .iter()
        .filter(|option| !option.disabled && ids.contains(option.id.as_str()))
    {
        if let Some((choice, decision)) = resolve(state, runtime.content(), &ui, option, turn) {
            recorded |= ledger.offer(choice, decision);
        }
    }
    state.choices = ledger;
    Ok(recorded)
}

fn reachable(ui: &UiSnapshot, target: &str) -> bool {
    let mut remaining: Vec<_> = ui
        .action_bar_actions
        .iter()
        .filter(|action| action.cooldown_remaining.unwrap_or(0) == 0)
        .filter_map(|action| action.panel.as_deref())
        .chain(
            ui.overflow_actions
                .iter()
                .map(|action| action.panel.as_str()),
        )
        .collect();
    let mut seen = BTreeSet::new();
    while let Some(panel) = remaining.pop() {
        if panel == target {
            return true;
        }
        if seen.insert(panel)
            && let Some(options) = ui.panel_options.get(panel)
        {
            remaining.extend(
                options
                    .iter()
                    .filter(|option| !option.disabled)
                    .filter_map(|option| option.panel.as_deref()),
            );
        }
    }
    false
}

fn resolve<'a>(
    state: &'a WorldState,
    content: &'a ContentPack,
    ui: &UiSnapshot,
    option: &PanelOptionData,
    turn: u32,
) -> Option<(ChoiceOption<'a>, Decision)> {
    if let Some(skill) = offered_skill(content, option) {
        return Some((choice_options::skill(skill), Decision::Turn(turn)));
    }

    if let Some(actor_id) = option.id.strip_suffix(":recruit_to_party") {
        let actor = state.actor(content, actor_id)?;
        if !cinder_core::engine::dungeon::has_recruitment_offer(content, state, actor) {
            return None;
        }
        return Some((choice_options::recruit(content, actor), Decision::Once));
    }
    let id = if let Some((_, id)) = option.id.split_once(":accept_quest_") {
        id
    } else {
        let (feature, id) = option.id.strip_prefix("quest:")?.split_once(':')?;
        let accept = format!("{feature}:accept_quest_{id}");
        if !ui
            .panel_options
            .get(option.panel.as_deref()?)?
            .iter()
            .any(|child| child.id == accept && !child.disabled)
        {
            return None;
        }
        id
    };
    let quest = state
        .generated_world
        .quests
        .iter()
        .find(|quest| quest.id == id && quest.status == QuestStatus::Posted)?;
    Some((choice_options::quest(quest), Decision::Once))
}

fn offered_skill<'a>(
    content: &'a ContentPack,
    option: &PanelOptionData,
) -> Option<&'a SkillDefinition> {
    let id = Some(option.id.as_str());
    let cast_target = option
        .panel
        .as_deref()
        .and_then(|panel| panel.strip_prefix("cast-target:"));
    let cast_command = option
        .command
        .as_deref()
        .and_then(|command| command.strip_prefix("cast "))
        .and_then(|args| args.split_whitespace().next());
    if cast_target == id || cast_command == id {
        return content
            .skill(&option.id)
            .filter(|skill| skill.is_castable());
    }
    let action = content.command(&option.id)?;
    let panel = action.ui.panel_key(&action.id);
    if (panel.is_some() && panel == option.panel.as_deref()) || option.command.is_some() {
        return content.skill(&action.skill_id);
    }
    None
}
