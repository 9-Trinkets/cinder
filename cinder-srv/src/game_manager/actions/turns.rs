use cinder_core::engine::state::GamePhase;
use sqlx::PgPool;

use super::continue_ended_act;
use crate::game_manager::db::{PendingTranscriptEntry, narrative_role, parse_uuid};
use crate::game_manager::ui::build_ui_snapshot;
use crate::game_manager::{CommandResponse, consume_projector_sequence, with_runtime};

pub async fn run_command(
    pool: &PgPool,
    play_id: &str,
    player_id: &str,
    input: &str,
    display: Option<&str>,
) -> Result<CommandResponse, String> {
    let play_id = parse_uuid(play_id, "play id")?;
    let player_id = parse_uuid(player_id, "player id")?;
    let input_owned = input.to_string();
    let transcript_text = transcript_echo(input, display);
    with_runtime(
        pool,
        &play_id,
        &player_id,
        move |runtime, pack_id, transcript_lines| {
            // A command sent while a game-over already committed (e.g. a
            // queued action racing on the network) must not mutate the ended
            // play; return the ending snapshot as-is.
            if runtime
                .export_state()
                .map(|state| state.phase == GamePhase::GameEnded)
                .unwrap_or(false)
            {
                let ui_snapshot = build_ui_snapshot(runtime, pack_id, transcript_lines)?;
                let response = CommandResponse {
                    game_over: true,
                    ui_snapshot: Some(ui_snapshot),
                    ..Default::default()
                };
                return Ok((response, Vec::new()));
            }
            let mut outcome = runtime
                .run_turn(&input_owned)
                .map_err(|e| format!("turn error: {e}"))?;

            // Typed narrative lines for the player's turn. Ticks and act
            // rollover append extra lines to `narrative` that we also surface.
            let mut narrative = outcome.lines.clone();

            let menu_active = runtime
                .export_state()
                .map(|s| s.active_menu_id.is_some())
                .unwrap_or(false);

            if outcome.phase == GamePhase::Active
                && !menu_active
                && runtime.content().settings.player_actions_advance_time
            {
                match runtime.run_tick() {
                    Ok(tick) => {
                        narrative.extend(tick.lines);
                        if tick.phase != GamePhase::Active {
                            outcome.phase = tick.phase;
                        }
                    }
                    Err(e) => return Err(format!("tick error: {e}")),
                }
            }

            if outcome.phase == GamePhase::ActEnded {
                // The world carries on into the next act; only act-scoped
                // variables are cleared.
                continue_ended_act(runtime, &mut outcome, &mut narrative)?;
            }

            for line in &outcome.lines {
                if !line.text.trim().is_empty() {
                    let _ = runtime.push_transcript_line(&line.text);
                }
            }

            let paced = runtime.consume_pending_paced_reveal().unwrap_or(false);
            let movie = consume_projector_sequence(runtime, paced);
            let ui_snapshot = build_ui_snapshot(runtime, pack_id, transcript_lines)?;

            let is_game_over = outcome.phase != GamePhase::Active;
            let response = CommandResponse {
                lines: narrative.clone(),
                game_over: is_game_over,
                movie,
                ui_snapshot: Some(ui_snapshot),
                paced,
            };
            let transcript_entries = {
                let mut entries = Vec::new();
                if let Some(text) = &transcript_text {
                    entries.push(PendingTranscriptEntry {
                        role: "player".to_string(),
                        text: text.clone(),
                        speaker: None,
                        target: None,
                    });
                }
                for line in &narrative {
                    let trimmed = line.text.trim();
                    if !trimmed.is_empty() {
                        entries.push(PendingTranscriptEntry {
                            role: narrative_role(&line.kind).to_string(),
                            text: trimmed.to_string(),
                            speaker: line.speaker.clone(),
                            target: line.target.clone(),
                        });
                    }
                }
                if let Some(movie) = &response.movie {
                    for line in &movie.narrative_lines {
                        let trimmed = line.text.trim();
                        if !trimmed.is_empty() {
                            entries.push(PendingTranscriptEntry {
                                role: narrative_role(&line.kind).to_string(),
                                text: trimmed.to_string(),
                                speaker: line.speaker.clone(),
                                target: line.target.clone(),
                            });
                        }
                    }
                }
                entries
            };

            Ok((response, transcript_entries))
        },
    )
    .await
}

pub async fn run_realtime_tick(
    pool: &PgPool,
    play_id: &str,
    player_id: &str,
) -> Result<CommandResponse, String> {
    run_realtime_tick_with_status(pool, play_id, player_id, |_| {}).await
}

pub async fn run_realtime_tick_with_status<F>(
    pool: &PgPool,
    play_id: &str,
    player_id: &str,
    on_speaker: F,
) -> Result<CommandResponse, String>
where
    F: Fn(&str) + Send + Sync + 'static,
{
    let play_id = parse_uuid(play_id, "play id")?;
    let player_id = parse_uuid(player_id, "player id")?;
    with_runtime(
        pool,
        &play_id,
        &player_id,
        move |runtime, pack_id, transcript_lines| {
            if let Some(speaker) = runtime.peek_upcoming_conversational_speaker() {
                on_speaker(&speaker);
            }
            let mut outcome = runtime.run_tick().map_err(|e| format!("tick error: {e}"))?;
            if outcome.phase == GamePhase::ActEnded {
                // The world carries on into the next act; only act-scoped
                // variables are cleared.
                let lines = runtime
                    .continue_after_act()
                    .map_err(|e| format!("act continuation error: {e}"))?;
                outcome.lines.extend(lines);
                outcome.phase = GamePhase::Active;
            }
            let paced = runtime.consume_pending_paced_reveal().unwrap_or(false);
            let movie = consume_projector_sequence(runtime, paced);
            let ui_snapshot = build_ui_snapshot(runtime, pack_id, transcript_lines)?;
            let is_game_over = outcome.phase != GamePhase::Active;
            let response = CommandResponse {
                lines: outcome.lines.clone(),
                game_over: is_game_over,
                movie,
                ui_snapshot: Some(ui_snapshot),
                paced,
            };
            let transcript_entries: Vec<PendingTranscriptEntry> = response
                .lines
                .iter()
                .filter(|line| !line.text.trim().is_empty())
                .map(|line| PendingTranscriptEntry {
                    role: narrative_role(&line.kind).to_string(),
                    text: line.text.trim().to_string(),
                    speaker: line.speaker.clone(),
                    target: line.target.clone(),
                })
                .collect();
            Ok((response, transcript_entries))
        },
    )
    .await
}

/// The line stored for the player's own input. A readable `display` replaces
/// the raw command; an explicitly empty `display` means the content already
/// shows what the player said, so no echo is stored.
fn transcript_echo(input: &str, display: Option<&str>) -> Option<String> {
    match display.map(str::trim) {
        Some("") => None,
        Some(text) if text.chars().count() <= 200 => Some(text.to_string()),
        _ => Some(input.to_string()),
    }
}

/// Splits text on blank lines into trimmed, non-empty paragraphs.
#[cfg(test)]
fn split_paragraphs(text: &str) -> Vec<String> {
    text.split("\n\n")
        .map(str::trim)
        .filter(|paragraph| !paragraph.is_empty())
        .map(str::to_string)
        .collect()
}

#[cfg(test)]
mod paragraph_tests {
    use super::{split_paragraphs, transcript_echo};

    #[test]
    fn echo_uses_display_unless_it_is_explicitly_empty() {
        assert_eq!(transcript_echo("2", None).as_deref(), Some("2"));
        assert_eq!(
            transcript_echo("2", Some("Look at Hal")).as_deref(),
            Some("Look at Hal")
        );
        assert_eq!(transcript_echo("2", Some("   ")), None);
        let long = "x".repeat(201);
        assert_eq!(transcript_echo("2", Some(&long)).as_deref(), Some("2"));
    }

    #[test]
    fn paragraphs_split_on_blank_lines_and_drop_empties() {
        assert_eq!(
            split_paragraphs("One.\n\n  Two.  \n\n\n\nThree."),
            vec!["One.", "Two.", "Three."]
        );
        assert_eq!(split_paragraphs("Solo."), vec!["Solo."]);
        assert!(split_paragraphs("  \n\n ").is_empty());
    }
}
