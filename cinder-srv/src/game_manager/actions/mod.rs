#[cfg(test)]
mod generation_tests;
mod turns;
pub use turns::{cancel_floor_generation, generate_floor, run_command, run_realtime_tick};

use cinder_core::content::{loader, types::ContentPack};
use cinder_core::engine::narrative::NarrativeLine;
use cinder_core::engine::runtime::CinderRuntime;
use cinder_core::engine::state::{GamePhase, TurnOutcome};
use sqlx::PgPool;
use uuid::Uuid;

use super::db::{
    MAX_PLAY_WRITE_RETRIES, PendingTranscriptEntry, insert_transcript_entries, load_play_row,
    load_play_row_unlocked, narrative_role, parse_uuid,
};
use super::gameplay_events::track_event;
use super::ui::build_ui_snapshot;
use super::{CommandResponse, build_runtime_impl};

/// Reads a player's account-level display-language preference, if set.
pub async fn load_player_preferred_locale(
    pool: &PgPool,
    player_id: &Uuid,
) -> Result<Option<String>, String> {
    let preferred = sqlx::query_scalar::<_, Option<String>>(
        "SELECT preferred_locale FROM players WHERE id = $1",
    )
    .bind(player_id)
    .fetch_optional(pool)
    .await
    .map_err(|e| format!("db error: {e}"))?;
    Ok(preferred
        .flatten()
        .filter(|locale| !locale.trim().is_empty()))
}

type CreatedPlay = (String, String, String, Vec<NarrativeLine>, bool);

pub async fn create_play(
    pool: &PgPool,
    player_id: &str,
    pack_id: &str,
    locale: Option<&str>,
    operation_id: Option<Uuid>,
) -> Result<CreatedPlay, String> {
    create_play_with(
        pool,
        player_id,
        pack_id,
        locale,
        operation_id,
        |content, seed| {
            CinderRuntime::new_game(content, seed)
                .map_err(|error| format!("failed to create runtime: {error}"))
        },
    )
    .await
}

async fn create_play_with(
    pool: &PgPool,
    player_id: &str,
    pack_id: &str,
    locale: Option<&str>,
    operation_id: Option<Uuid>,
    build: impl FnOnce(ContentPack, u64) -> Result<CinderRuntime, String> + Send + 'static,
) -> Result<CreatedPlay, String> {
    use super::generation::{Disposition, record};
    let player_id = parse_uuid(player_id, "player id")?;
    let requested = locale
        .map(str::trim)
        .filter(|locale| !locale.is_empty())
        .map(str::to_string);
    let effective_locale = match requested {
        Some(locale) => Some(locale),
        None => load_player_preferred_locale(pool, &player_id).await?,
    };
    let content = loader::load_named_pack(pack_id, effective_locale.as_deref())
        .map_err(|e| format!("failed to load pack '{pack_id}': {e}"))?;

    let title = content.opening.title.clone();
    let intro_paced = content.opening.paced;
    let locale = content.locale.clone();
    let system_lines = content.opening.system_lines.clone();

    let play_id = Uuid::new_v4();
    let operation_id = operation_id.unwrap_or(play_id);
    let seed = (play_id.as_u128() >> 64) as u64;
    let (runtime, attempts) = tokio::task::spawn_blocking(move || {
        cinder_core::engine::generation::collect(|| build(content, seed))
    })
    .await
    .map_err(|e| format!("opening generation task failed: {e}"))?;

    let persisted =
        async {
            let runtime = runtime?;
            runtime
                .capture_gameplay_events()
                .map_err(|e| format!("event capture error: {e}"))?;
            let intro_text = runtime
                .current_intro_text()
                .map_err(|e| format!("intro text error: {e}"))?;
            let intro_lines = runtime
                .current_intro_lines()
                .map_err(|e| format!("intro lines error: {e}"))?;
            for line in &intro_lines {
                let _ = runtime.push_transcript_line(&line.text);
            }

            for system_line in &system_lines {
                let _ = runtime.push_transcript_line(system_line);
            }
            let scripted_lines = runtime
                .drain_scripted_sequences()
                .map_err(|e| format!("opening sequence error: {e}"))?;
            for line in scripted_lines.iter() {
                let _ = runtime.push_transcript_line(&line.text);
            }
            let initial_state_json = serde_json::to_string(
                &runtime
                    .export_state()
                    .map_err(|e| format!("state export error: {e}"))?,
            )
            .map_err(|e| format!("serialization error: {e}"))?;

            let mut tx = pool
                .begin()
                .await
                .map_err(|e| format!("db begin error: {e}"))?;

            sqlx::query(
                "INSERT INTO game_plays (id, player_id, pack_id, locale, state_json)
         VALUES ($1, $2, $3, $4, $5::jsonb)",
            )
            .bind(play_id)
            .bind(player_id)
            .bind(pack_id)
            .bind(&locale)
            .bind(&initial_state_json)
            .execute(&mut *tx)
            .await
            .map_err(|e| format!("db insert error: {e}"))?;
            let mut transcript_entries: Vec<PendingTranscriptEntry> = intro_lines
                .iter()
                .map(|line| PendingTranscriptEntry {
                    role: narrative_role(&line.kind).to_string(),
                    text: line.text.clone(),
                    speaker: line.speaker.clone(),
                    target: line.target.clone(),
                })
                .collect();
            transcript_entries.extend(system_lines.iter().map(|system_line| {
                PendingTranscriptEntry {
                    role: "system".to_string(),
                    text: system_line.clone(),
                    speaker: None,
                    target: None,
                }
            }));
            transcript_entries.extend(scripted_lines.iter().map(|line| PendingTranscriptEntry {
                role: narrative_role(&line.kind).to_string(),
                text: line.text.clone(),
                speaker: line.speaker.clone(),
                target: line.target.clone(),
            }));
            insert_transcript_entries(&mut tx, &play_id, 0, &transcript_entries).await?;
            for event in runtime
                .take_gameplay_events()
                .map_err(|e| format!("event collection error: {e}"))?
            {
                track_event(&mut tx, player_id, play_id, pack_id, operation_id, &event).await?;
            }
            tx.commit()
                .await
                .map_err(|e| format!("db commit error: {e}"))?;

            Ok::<_, String>((
                play_id.to_string(),
                title,
                intro_text,
                intro_lines,
                intro_paced,
            ))
        }
        .await;
    let committed = persisted.is_ok();
    record(
        pool,
        player_id,
        pack_id,
        committed.then_some(play_id),
        operation_id,
        attempts,
        if committed {
            Disposition::Committed
        } else {
            Disposition::NotCommitted
        },
    )
    .await;
    persisted
}

pub async fn set_locale(
    pool: &PgPool,
    play_id: &str,
    player_id: &str,
    locale: &str,
) -> Result<CommandResponse, String> {
    let play_id = parse_uuid(play_id, "play id")?;
    let player_id = parse_uuid(player_id, "player id")?;
    let locale = locale.to_string();

    for _attempt in 0..MAX_PLAY_WRITE_RETRIES {
        let (pack_id, previous_locale, state_json) =
            load_play_row_unlocked(pool, &play_id, &player_id).await?;
        let target_locale = locale.clone();
        let base_pack_id = pack_id.clone();
        let base_state_json = state_json.clone();
        let base_locale = previous_locale.clone();
        let (changed_text, is_game_over, ui_snapshot, new_state_json) =
            tokio::task::spawn_blocking(move || {
                let localized_pack = loader::load_pack_from_dir_with_locale(
                    &loader::pack_dir(&pack_id),
                    Some(&target_locale),
                )
                .map_err(|e| format!("failed to load locale '{target_locale}': {e}"))?;
                let language_name = localized_pack.ui_text.language_name.clone();
                let runtime = build_runtime_impl(localized_pack, &state_json)?;
                runtime
                    .relocalize_story_vars()
                    .map_err(|e| format!("relocalize error: {e}"))?;
                let changed_text = runtime.content().render_template(
                    &runtime.content().ui_text.language_changed_text,
                    &[("language_name", language_name.as_str())],
                );
                let ui_snapshot = build_ui_snapshot(&runtime, &pack_id, &[])?;
                let new_state = runtime
                    .export_state()
                    .map_err(|e| format!("state export error: {e}"))?;
                let is_game_over = new_state.phase != GamePhase::Active;
                let new_state_json = serde_json::to_string(&new_state)
                    .map_err(|e| format!("serialization error: {e}"))?;

                Ok::<_, String>((changed_text, is_game_over, ui_snapshot, new_state_json))
            })
            .await
            .map_err(|e| format!("blocking task panicked: {e:?}"))??;

        let mut tx = pool
            .begin()
            .await
            .map_err(|e| format!("db begin error: {e}"))?;
        let (current_pack_id, current_locale, current_state_json) =
            load_play_row(&mut tx, &play_id, &player_id, true).await?;
        if current_pack_id != base_pack_id
            || current_locale != base_locale
            || current_state_json != base_state_json
        {
            tx.rollback()
                .await
                .map_err(|e| format!("db rollback error: {e}"))?;
            continue;
        }

        sqlx::query(
            "UPDATE game_plays SET locale = $1, state_json = $2::jsonb, updated_at = NOW() WHERE id = $3 AND player_id = $4",
        )
        .bind(&locale)
        .bind(&new_state_json)
        .bind(play_id)
        .bind(player_id)
        .execute(&mut *tx)
        .await
        .map_err(|e| format!("db update error: {e}"))?;
        sqlx::query("UPDATE players SET preferred_locale = $1 WHERE id = $2")
            .bind(&locale)
            .bind(player_id)
            .execute(&mut *tx)
            .await
            .map_err(|e| format!("db update error: {e}"))?;
        tx.commit()
            .await
            .map_err(|e| format!("db commit error: {e}"))?;

        return Ok(CommandResponse {
            lines: vec![NarrativeLine::system(changed_text)],
            game_over: is_game_over,
            ui_snapshot: Some(ui_snapshot),
            ..Default::default()
        });
    }

    Err("play changed too frequently; please retry".to_string())
}

/// Carries the game on into the next act. The lines that act opens with belong
/// to this response, so they go to the player's screen and the stored transcript
/// as well as the outcome.
pub(super) fn continue_ended_act(
    runtime: &CinderRuntime,
    outcome: &mut TurnOutcome,
    narrative: &mut Vec<NarrativeLine>,
) -> Result<(), String> {
    let lines = runtime
        .continue_after_act()
        .map_err(|e| format!("act continuation error: {e}"))?;
    narrative.extend(lines.iter().cloned());
    outcome.lines.extend(lines);
    outcome.phase = GamePhase::Active;
    Ok(())
}

#[cfg(test)]
mod act_tests {
    use super::continue_ended_act;
    use cinder_core::content::types::{
        ActorRelocationDefinition, AdvanceSignal, BeatDefinition, PackMessage,
    };
    use cinder_core::engine::narrative::NarrativeLineKind;
    use cinder_core::engine::runtime::CinderRuntime;
    use cinder_core::engine::state::{GamePhase, WorldState};
    use cinder_core::engine::test_fixtures::{minimal_test_pack, rebuild_test_pack_indexes};

    #[test]
    fn the_next_acts_opening_reaches_the_response_and_the_transcript() {
        let mut pack = minimal_test_pack();
        pack.beats.initial_stage_ids = vec!["act1-start".to_string()];
        pack.beats.stages = vec![
            BeatDefinition {
                id: "act1-start".to_string(),
                advance_signals: vec![AdvanceSignal::Simple("room_entered:kitchen".to_string())],
                next_stage_ids: vec!["act1-end".to_string()],
                ..Default::default()
            },
            BeatDefinition {
                id: "act1-end".to_string(),
                end_act: true,
                advance_signals: vec![AdvanceSignal::Simple("act_continued".to_string())],
                next_stage_ids: vec!["act2-open".to_string()],
                ..Default::default()
            },
            BeatDefinition {
                id: "act2-open".to_string(),
                actor_relocations: vec![ActorRelocationDefinition {
                    actor_id: "player".to_string(),
                    to_room_id: "lounge".to_string(),
                }],
                narrative_lines: vec![PackMessage::Narration(
                    "Weeks later, early February arrives.".to_string(),
                )],
                ..Default::default()
            },
        ];
        rebuild_test_pack_indexes(&mut pack);

        let state = WorldState::new(&pack);
        let runtime = CinderRuntime::from_state(pack, state, false).expect("runtime");
        let mut outcome = runtime.run_turn("go kitchen").expect("go kitchen");
        assert_eq!(outcome.phase, GamePhase::ActEnded);
        let mut narrative = outcome.lines.clone();

        continue_ended_act(&runtime, &mut outcome, &mut narrative).expect("continues");

        assert_eq!(outcome.phase, GamePhase::Active);
        let heading = narrative
            .iter()
            .position(|line| line.kind == NarrativeLineKind::Heading && line.text == "Lounge")
            .expect("the new act says where the player is");
        let shown: Vec<&str> = narrative.iter().map(|line| line.text.as_str()).collect();
        let opening = shown
            .iter()
            .position(|text| text.contains("early February"))
            .expect("the new act's opening is shown");
        assert!(heading < opening, "{shown:?}");
        assert_eq!(
            narrative.len(),
            outcome.lines.len(),
            "what is shown and what is stored are the same lines"
        );
    }
}
