use crate::content::types::ContentPack;
use crate::engine::narrative::NarrativeLines;
use crate::engine::state::{GamePhase, WorldState};

/// Evaluates whether Soma's cognitive dissonance has broken.
/// Requires all three clues:
/// 1. `clue_husk_found`: Inspected an alien husk residue
/// 2. `clue_bot_found`: Overheard Pip comforting a wounded Bumble
/// 3. `clue_diary_found`: Inspected or taken Elena's family diary
///
/// When all three hold and Soma has not yet awakened:
/// - Sets `soma_awakened = "true"`
/// - Emits the awakening signal
/// - Narrates the visor CRT collapse and the horrific reality reveal
pub fn evaluate_soma_awakening(
    state: &mut WorldState,
    content: &ContentPack,
    lines: &mut NarrativeLines,
) {
    if state.phase != GamePhase::Active {
        return;
    }
    if state.story_vars.get("soma_awakened").is_some() {
        return;
    }

    let husk_found = state
        .story_vars
        .get("clue_husk_found")
        .is_some_and(|v| v == "true");
    let bot_found = state
        .story_vars
        .get("clue_bot_found")
        .is_some_and(|v| v == "true");
    let diary_found = state
        .story_vars
        .get("clue_diary_found")
        .is_some_and(|v| v == "true");

    if husk_found && bot_found && diary_found {
        state.story_vars.set_unchecked("soma_awakened", "true");
        lines.extend_lines(
            crate::engine::reducer::beat_advance::advance_objective_for_signal(
                state,
                content,
                "soma_awakened",
            ),
        );

        if let Some(glitch) = content.render_message("soma.awakening_glitch", &[]) {
            lines.narration(glitch);
        }
        if let Some(reveal) = content.render_message("soma.awakening_realization", &[]) {
            lines.narration(reveal);
        }
    }
}
