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

            let pending_transition = runtime.pending_transition_info().ok().flatten();
            if outcome.phase == GamePhase::Active
                && !menu_active
                && pending_transition.is_none()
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
            let pending_transition = ui_snapshot.pending_transition.clone();

            let is_game_over = outcome.phase != GamePhase::Active;
            let response = CommandResponse {
                lines: narrative.clone(),
                game_over: is_game_over,
                movie,
                ui_snapshot: Some(ui_snapshot),
                paced,
                pending_transition,
            };
            let transcript_entries = build_transcript_entries(
                transcript_text.as_deref(),
                &narrative,
                response
                    .movie
                    .as_ref()
                    .map(|m| m.narrative_lines.as_slice())
                    .unwrap_or(&[]),
            );

            Ok((response, transcript_entries))
        },
    )
    .await
}

fn build_transcript_entries(
    player_echo: Option<&str>,
    narrative: &[cinder_core::engine::narrative::NarrativeLine],
    movie_lines: &[cinder_core::engine::narrative::NarrativeLine],
) -> Vec<PendingTranscriptEntry> {
    let mut entries = Vec::new();
    if let Some(text) = player_echo {
        entries.push(PendingTranscriptEntry {
            role: "player".to_string(),
            text: text.to_string(),
            speaker: None,
            target: None,
        });
    }
    for line in narrative.iter().chain(movie_lines.iter()) {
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
    entries
}

pub async fn run_realtime_tick(
    pool: &PgPool,
    play_id: &str,
    player_id: &str,
) -> Result<CommandResponse, String> {
    let play_id = parse_uuid(play_id, "play id")?;
    let player_id = parse_uuid(player_id, "player id")?;
    with_runtime(
        pool,
        &play_id,
        &player_id,
        move |runtime, pack_id, transcript_lines| {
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
            let movie_lines = movie
                .as_ref()
                .map(|m| m.narrative_lines.clone())
                .unwrap_or_default();
            let pending_transition = ui_snapshot.pending_transition.clone();
            let response = CommandResponse {
                lines: outcome.lines.clone(),
                game_over: is_game_over,
                movie,
                ui_snapshot: Some(ui_snapshot),
                paced,
                pending_transition,
            };
            let transcript_entries: Vec<PendingTranscriptEntry> = response
                .lines
                .iter()
                .chain(movie_lines.iter())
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

/// Generates a pending uncharted dungeon floor outside any DB lock, persists
/// the resulting floor overlay + arrival narration, and returns a standard
/// `CommandResponse`. Idempotent when the requested floor already exists.
pub async fn generate_floor(
    pool: &PgPool,
    play_id: &str,
    player_id: &str,
    operation_id: Option<uuid::Uuid>,
) -> Result<CommandResponse, String> {
    let play_id = parse_uuid(play_id, "play id")?;
    let player_id = parse_uuid(player_id, "player id")?;
    crate::game_manager::with_runtime_group(
        pool,
        &play_id,
        &player_id,
        operation_id,
        move |runtime, pack_id, transcript_lines| {
            let outcome = runtime
                .generate_pending_floor()
                .map_err(|e| format!("floor generation error: {e}"))?;
            for line in &outcome.lines {
                if !line.text.trim().is_empty() {
                    let _ = runtime.push_transcript_line(&line.text);
                }
            }
            let ui_snapshot = build_ui_snapshot(runtime, pack_id, transcript_lines)?;
            let pending_transition = ui_snapshot.pending_transition.clone();
            let response = CommandResponse {
                lines: outcome.lines.clone(),
                game_over: outcome.phase != GamePhase::Active,
                movie: None,
                ui_snapshot: Some(ui_snapshot),
                paced: false,
                pending_transition,
            };
            let entries = build_transcript_entries(None, &outcome.lines, &[]);
            Ok((response, entries))
        },
    )
    .await
}

/// Cancels a pending uncharted floor transition, returning the player to their
/// previous room cleanly.
pub async fn cancel_floor_generation(
    pool: &PgPool,
    play_id: &str,
    player_id: &str,
) -> Result<CommandResponse, String> {
    let play_id = parse_uuid(play_id, "play id")?;
    let player_id = parse_uuid(player_id, "player id")?;
    with_runtime(
        pool,
        &play_id,
        &player_id,
        move |runtime, pack_id, transcript_lines| {
            let phase = runtime
                .cancel_pending_floor_generation()
                .map_err(|e| format!("cancel transition error: {e}"))?;
            let ui_snapshot = build_ui_snapshot(runtime, pack_id, transcript_lines)?;
            let response = CommandResponse {
                lines: Vec::new(),
                game_over: phase != GamePhase::Active,
                movie: None,
                ui_snapshot: Some(ui_snapshot),
                paced: false,
                pending_transition: None,
            };
            Ok((response, Vec::new()))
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

#[cfg(test)]
mod echo_tests {
    use super::transcript_echo;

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
}
