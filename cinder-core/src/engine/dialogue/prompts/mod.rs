use super::{
    CommsDispatchRequest, ConversationMemorySummaryRequest, DialogueRequest, MenuIntentRequest,
    TransitionCommentaryRequest,
};
use crate::engine::state::{ConversationMemoryKind, ConversationMemoryLine};

pub(crate) fn build_scene_brief_dialogue_prompt(request: &DialogueRequest) -> String {
    let text = &request.system_text;
    let mut prompt_sections = vec![
        format!(
            "{character_label}\n{character}",
            character_label = text.dialogue_section_character,
            character = format_bullets(&request.character_notes, &text.dialogue_no_character_facts),
        ),
        format!(
            "{setting_label}\n{setting}",
            setting_label = text.dialogue_section_setting,
            setting = format_bullets(&request.setting_notes, &text.dialogue_no_setting_facts),
        ),
    ];

    if !request.canonical_facts.is_empty() {
        prompt_sections.push(format!(
            "Canonical Facts\nThese facts are authoritative. Do not contradict them, but do not claim firsthand knowledge the character would not have.\n{}",
            format_bullets(&request.canonical_facts, ""),
        ));
    }

    prompt_sections.extend([
        format!(
            "{current_beat_label}\n{current_beat}",
            current_beat_label = text.dialogue_section_current_beat,
            current_beat = format_bullets(
                &request.current_beat_notes,
                &text.dialogue_no_current_beat_facts,
            ),
        ),
        format!(
            "{subtext_label}\n{subtext}",
            subtext_label = text.dialogue_section_subtext,
            subtext = format_bullets(&request.subtext_notes, &text.dialogue_no_subtext_facts),
        ),
        format!(
            "{behavior_examples_label}\n{behavior_examples}",
            behavior_examples_label = text.dialogue_section_behavior_examples,
            behavior_examples = format_bullets(
                &request.behavior_examples,
                &text.dialogue_no_behavior_examples,
            ),
        ),
    ]);

    if request.include_conversation_summary_section {
        prompt_sections.push(format!(
            "{memory_summary_label}\n{memory_summary}",
            memory_summary_label = text.conversation_memory_summary_label,
            memory_summary = format_optional_summary(
                request.recent_memory_summary.as_deref(),
                &text.conversation_memory_summary_empty,
            ),
        ));
    }

    prompt_sections.push(format!(
        "{recent_memory_label}\n{recent_memory}",
        recent_memory_label = text.dialogue_section_recent_memory,
        recent_memory =
            format_dialogue_memory(request, &request.system_text.dialogue_no_recent_memory),
    ));

    if request.include_latest_line_section {
        let other_person_message = request
            .other_person_message
            .clone()
            .unwrap_or_else(|| text.dialogue_no_direct_question.clone());
        prompt_sections.push(format!(
            "{latest_line_label}\n{other_person_message}",
            latest_line_label = render_prompt_template(
                &text.dialogue_latest_line_label,
                &[("other_person_name", request.other_person_name.as_str())],
            ),
            other_person_message = sanitize_statement(&other_person_message),
        ));
    }

    prompt_sections.push(format!(
        "{response_label}\n{response}",
        response_label = text.dialogue_section_response,
        response = format_bullets(&request.response_notes, &text.dialogue_response_fallback),
    ));

    format!("{}\n", prompt_sections.join("\n\n"))
}

pub(crate) fn build_menu_intent_prompt(request: &MenuIntentRequest) -> String {
    let text = &request.system_text;
    let other_person_message = request
        .other_person_message
        .clone()
        .unwrap_or_else(|| text.menu_no_direct_request.clone());
    format!(
        "{menu_title}\n- {menu_id_label}: {menu_id}\n- {offered_by_label}: {actor_name}\n- {intent_guidance_label}: {intent_guidance}\n- {options_label}: {options}\n\n{setting_label}\n{setting}\n\n{current_beat_label}\n{current_beat}\n\n{recent_memory_label}\n{recent_memory}\n\n{latest_line_label}\n\"\"\"\n{other_person_name}: {other_person_message}\n\"\"\"\n\n{decision_label}\n{decision_instruction}",
        menu_title = text.menu_section_title,
        menu_id_label = text.menu_id_label,
        menu_id = request.menu_id,
        offered_by_label = text.menu_offered_by_label,
        actor_name = request.actor_name,
        intent_guidance_label = text.menu_intent_guidance_label,
        intent_guidance = sanitize_statement(&request.intent_guidance),
        options_label = text.menu_available_options_label,
        options = if request.option_titles.is_empty() {
            text.menu_no_authored_options.clone()
        } else if request.locale == "zh-TW" {
            request.option_titles.join("、")
        } else {
            request.option_titles.join(", ")
        },
        setting_label = text.menu_section_setting,
        setting = format_bullets(&request.setting_notes, &text.dialogue_no_setting_facts),
        current_beat_label = text.menu_section_current_beat,
        current_beat = format_bullets(
            &request.current_beat_notes,
            &text.dialogue_no_current_beat_facts,
        ),
        recent_memory_label = text.menu_section_recent_memory,
        recent_memory = format_memory(
            &request.recent_memory,
            &request.system_text.dialogue_no_recent_memory,
            Some(request.actor_name.as_str()),
        ),
        latest_line_label = render_prompt_template(
            &text.menu_latest_line_label,
            &[("other_person_name", request.other_person_name.as_str())],
        ),
        other_person_name = request.other_person_name,
        other_person_message = sanitize_statement(&other_person_message),
        decision_label = text.menu_decision_label,
        decision_instruction = text.menu_decision_instruction,
    )
}

pub(crate) fn build_conversation_memory_summary_prompt(
    request: &ConversationMemorySummaryRequest,
) -> String {
    let text = &request.system_text;
    let template = &text.conversation_memory_summary_prompt_template;
    render_prompt_template(
        template,
        &[
            ("participant_a_name", request.participant_a_name.as_str()),
            ("participant_b_name", request.participant_b_name.as_str()),
            (
                "existing_summary",
                request
                    .existing_summary
                    .as_deref()
                    .filter(|summary| !summary.is_empty())
                    .unwrap_or("(none)"),
            ),
            (
                "recent_lines",
                &format_memory(
                    &request.recent_lines,
                    &text.conversation_memory_summary_empty,
                    None,
                ),
            ),
        ],
    )
}

pub(crate) fn build_transition_commentary_prompt(request: &TransitionCommentaryRequest) -> String {
    let text = &request.system_text;
    let template = &text.transition_commentary_prompt_template;
    let transcript = format_bullets(
        &request.recent_transcript,
        &text.transition_commentary_empty_transcript,
    );
    let party = if request.party_members.is_empty() {
        "(None)".to_string()
    } else {
        request.party_members.join(", ")
    };
    render_prompt_template(
        template,
        &[
            ("completed_area_name", request.completed_area_name.as_str()),
            (
                "destination_area_name",
                request.destination_area_name.as_str(),
            ),
            ("party_members", &party),
            (
                "previous_area_summaries",
                &format_bullets(
                    &request.previous_area_summaries,
                    &text.transition_commentary_no_previous,
                ),
            ),
            ("completed_area_transcript", &transcript),
            ("fallback_text", request.fallback_text.as_str()),
        ],
    )
}

pub(crate) fn dialogue_system_prompt(request: &DialogueRequest) -> &str {
    request.system_text.dialogue_system_prompt.as_str()
}

pub(crate) fn menu_intent_system_prompt(request: &MenuIntentRequest) -> &str {
    request.system_text.menu_intent_system_prompt.as_str()
}

pub(crate) fn conversation_memory_summarizer_system_prompt(
    request: &ConversationMemorySummaryRequest,
) -> &str {
    request
        .system_text
        .conversation_memory_summarizer_system_prompt
        .as_str()
}

pub(crate) fn transition_commentary_system_prompt(request: &TransitionCommentaryRequest) -> &str {
    if !request
        .system_text
        .transition_commentary_system_prompt
        .is_empty()
    {
        request
            .system_text
            .transition_commentary_system_prompt
            .as_str()
    } else {
        "You write in-character transition commentary for a game. Respond only with valid JSON."
    }
}

pub(crate) fn sanitize_statement(statement: &str) -> String {
    statement
        .replace('|', "/")
        .replace('\n', " ")
        .trim()
        .to_string()
}

pub(super) fn format_bullets(lines: &[String], empty_message: &str) -> String {
    if lines.is_empty() {
        return format!("- {empty_message}");
    }
    lines
        .iter()
        .map(|line| format!("- {}", sanitize_statement(line)))
        .collect::<Vec<_>>()
        .join("\n")
}

pub(crate) fn format_memory(
    memory: &[ConversationMemoryLine],
    empty_message: &str,
    viewer_name: Option<&str>,
) -> String {
    if memory.is_empty() {
        return format!("- {empty_message}");
    }

    memory
        .iter()
        .map(|line| match line.kind {
            ConversationMemoryKind::Speech => {
                let marker = match line.target_label.as_deref() {
                    Some("room") => "[to everyone] ".to_string(),
                    Some(target) if viewer_name.is_some_and(|viewer| viewer == target) => {
                        "[to you] ".to_string()
                    }
                    Some(target) => format!("[to {}] ", sanitize_statement(target)),
                    None => String::new(),
                };
                format!(
                    "{marker}{}: {}",
                    line.speaker_name,
                    sanitize_statement(&line.text)
                )
            }
            ConversationMemoryKind::Action => {
                let marker = match line.target_label.as_deref() {
                    Some("room") | None => "[action] ".to_string(),
                    Some(target) => format!("[action to {}] ", sanitize_statement(target)),
                };
                format!("{marker}{}", sanitize_statement(&line.text))
            }
        })
        .map(|line| format!("- {line}"))
        .collect::<Vec<_>>()
        .join("\n")
}

fn format_optional_summary(summary: Option<&str>, empty_message: &str) -> String {
    summary
        .filter(|summary| !summary.is_empty())
        .map(|summary| format!("- {}", sanitize_statement(summary)))
        .unwrap_or_else(|| format!("- {}", empty_message))
}

fn format_dialogue_memory(request: &DialogueRequest, empty_message: &str) -> String {
    if request.recent_memory.is_empty() {
        return format!("- {empty_message}");
    }

    request
        .recent_memory
        .iter()
        .map(|line| match line.kind {
            ConversationMemoryKind::Speech => {
                let speaker = if line.speaker_id == request.actor_id {
                    "You".to_string()
                } else if line.speaker_id == request.other_person_id {
                    request.other_person_name.clone()
                } else {
                    line.speaker_name.clone()
                };
                format!("{speaker} said {}", sanitize_statement(&line.text))
            }
            ConversationMemoryKind::Action => sanitize_statement(&line.text),
        })
        .map(|line| format!("- {line}"))
        .collect::<Vec<_>>()
        .join("\n")
}

pub(super) fn render_prompt_template(template: &str, replacements: &[(&str, &str)]) -> String {
    let mut rendered = template.to_string();
    for (key, value) in replacements {
        rendered = rendered.replace(&format!("{{{key}}}"), value);
    }
    rendered
}

pub(crate) fn comms_dispatch_system_prompt(_request: &CommsDispatchRequest) -> &'static str {
    "You are generating a short, in-character tactical radio dispatch from an allied companion engaged in combat in an offscreen room. Speak in the character's unique voice and personality, but as spoken radio chatter during active battle. The dispatch must be 1 to 2 short sentences strictly focused on the immediate combat situation. Report tactical status clearly (enemies, defenses, casualties, or area control). Do not greet the player, do not mention inventory or offer items, do not give side quests, and do not use meta-commentary. Output ONLY spoken dialogue: NEVER include sound effects, stage directions, action tags, asterisks (*...*), or descriptions of mechanical noises. Do not prefix the line with your character's name."
}

pub(crate) fn build_comms_dispatch_prompt(request: &CommsDispatchRequest) -> String {
    let milestone_desc = match request.milestone {
        crate::engine::narrative::CommsMilestone::Contact => {
            "Initial contact: enemies have engaged our position."
        }
        crate::engine::narrative::CommsMilestone::LowHealth => {
            "Critical condition: party members taking heavy damage, vitals low."
        }
        crate::engine::narrative::CommsMilestone::AllyDown => {
            "Casualty report: a companion has fallen in battle."
        }
        crate::engine::narrative::CommsMilestone::AreaCleared => {
            "Victory: all hostile forces in the area have been neutralized."
        }
        crate::engine::narrative::CommsMilestone::PeriodicStatus => {
            "Status update: battle is ongoing, holding the position."
        }
    };
    let allies = if request.ally_names.is_empty() {
        "None".to_string()
    } else {
        request.ally_names.join(", ")
    };
    let character = format_bullets(&request.character_notes, "(No character notes)");
    let response_notes = format_bullets(&request.response_notes, "(No response notes)");
    let subtext_notes = format_bullets(&request.subtext_notes, "(No subtext notes)");

    format!(
        "## Character Persona\n{}\n\n## Voice & Demeanor\n{}\n\n## Subtext & Motives\n{}\n\n## Tactical Situation\n- Location: {}\n- Tactical Milestone: {}\n- Hostiles Remaining: {}\n- Allies Present: {}\n- Standard Dispatch Fallback: \"{}\"\n\nGenerate a 1-2 sentence in-character tactical dispatch over the comms radio. Speak the message directly as spoken dialogue over the radio. Do not include action tags, sound effects (*rumble*, *hiss*, etc.), or item offers.",
        character,
        response_notes,
        subtext_notes,
        request.room_name,
        milestone_desc,
        request.enemies_remaining,
        allies,
        request.fallback_text
    )
}
