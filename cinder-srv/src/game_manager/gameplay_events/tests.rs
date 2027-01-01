use cinder_core::{
    content::loader,
    engine::{
        dungeon::{
            DungeonFloorRequest, build_floor_skeleton, fallback_floor_spec, materialize_floor,
            register_generated_floor,
        },
        state::WorldState,
    },
};
use serde_json::{Value, json};
use sqlx::PgPool;

use uuid::Uuid;

use crate::game_manager::{create_bookmark, resume_bookmark, run_command};

#[sqlx::test(migrations = "./migrations")]
#[ignore = "requires PostgreSQL DATABASE_URL with CREATE DATABASE access"]
async fn records_committed_choices_once_and_keeps_history_across_bookmark_restore(pool: PgPool) {
    let (player, play, recruit) = fixture(&pool).await;
    let player_id = player.to_string();
    let play_id = play.to_string();
    let bookmark = create_bookmark(&pool, &play_id, &player_id, None)
        .await
        .unwrap();
    assert!(events(&pool, play).await.is_empty());

    sqlx::query(
        "ALTER TABLE gameplay_events ADD CONSTRAINT reject_skill_event CHECK (event_type <> 'skill_used')",
    )
        .execute(&pool)
        .await
        .unwrap();
    let before = save(&pool, play).await;
    let error = run_command(&pool, &play_id, &player_id, "cast mend", None)
        .await
        .err()
        .expect("failed event insert should fail the command");
    assert!(error.contains("gameplay event insert error"), "{error}");
    assert_eq!(save(&pool, play).await, before);
    assert!(events(&pool, play).await.is_empty());
    sqlx::query("ALTER TABLE gameplay_events DROP CONSTRAINT reject_skill_event")
        .execute(&pool)
        .await
        .unwrap();

    let invite = format!("do {recruit}:recruit_to_party");
    for command in ["cast nonexistent", "cast mend", &invite, &invite] {
        run_command(&pool, &play_id, &player_id, command, None)
            .await
            .unwrap();
    }
    let first = events(&pool, play).await;
    let skill = json!({"type":"skill_used","skill_id":"mend"});
    assert_eq!(first.len(), 2);
    assert_eq!(first[0].3, skill);
    assert_eq!(
        first[1].3,
        json!({"type":"npc_recruited","actor_id":recruit,"profile_ids":["delver_cleric"]})
    );
    let saved = save(&pool, play).await;
    assert!(saved.get("gameplay_events").is_none());
    assert!(saved.get("choices").is_none());

    let resumed = resume_bookmark(&pool, &bookmark.id, &player_id)
        .await
        .unwrap();
    assert_eq!(resumed.play_id, play_id);
    assert_eq!(events(&pool, play).await, first);
    for command in ["cast nonexistent", "cast mend"] {
        run_command(&pool, &play_id, &player_id, command, None)
            .await
            .unwrap();
    }
    let replayed = events(&pool, play).await;
    assert_eq!(&replayed[..2], first.as_slice());
    assert_eq!(replayed.len(), 3);
    assert_ne!(replayed[2].0, first[0].0);
    assert_ne!(replayed[2].1, first[0].1);
    assert_eq!(replayed[2].2, first[0].2);
    assert_eq!(replayed[2].3, skill);

    sqlx::query("DELETE FROM game_plays WHERE id = $1")
        .bind(play)
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(events(&pool, play).await, replayed);
}

async fn events(pool: &PgPool, play: Uuid) -> Vec<(i64, Uuid, i64, Value)> {
    sqlx::query_as(
        "SELECT id, operation_id, turn_number, payload FROM gameplay_events
         WHERE play_id = $1 ORDER BY id",
    )
    .bind(play)
    .fetch_all(pool)
    .await
    .unwrap()
}

async fn save(pool: &PgPool, play: Uuid) -> Value {
    sqlx::query_scalar("SELECT state_json FROM game_plays WHERE id = $1")
        .bind(play)
        .fetch_one(pool)
        .await
        .unwrap()
}

async fn fixture(pool: &PgPool) -> (Uuid, Uuid, String) {
    let player = sqlx::query_scalar(
        "INSERT INTO players (username, password_hash) VALUES ('fixture', 'fixture') RETURNING id",
    )
    .fetch_one(pool)
    .await
    .unwrap();
    let pack = loader::load_named_pack("lyra", Some("en")).unwrap();
    let dungeon = pack.settings.dungeon.as_ref().unwrap();
    let skeleton = build_floor_skeleton(1, 21);
    let request = DungeonFloorRequest::from_skeleton(&skeleton, 1, "en", "Lyra", Vec::new())
        .with_fallback_content(
            dungeon.fallback_themes.clone(),
            dungeon.fallback_aid_choice.clone(),
        );
    let mut spec = fallback_floor_spec(&request).unwrap();
    spec.npc.profiles = vec!["delver_cleric".into()];
    let floor = materialize_floor(&skeleton, &spec, &pack);
    let actor = floor.actors.iter().find(|actor| !actor.attackable).unwrap();
    let (recruit, room_id) = (actor.id.clone(), actor.room_id.clone());
    let mut state = WorldState::new(&pack);
    register_generated_floor(&mut state, &pack, floor);
    state.current_room_id.clone_from(&room_id);
    let actor = &pack.settings.combat.player_actor_id;
    state.set_actor_room(actor, &room_id);
    state.grant_actor_skill(actor, "mend");
    state.adjust_actor_stat(&pack, actor, "mp", 100).unwrap();
    let mut stored = serde_json::to_value(state).unwrap();
    stored["choices"] = json!({"legacy":{"counter":10}});
    let play = sqlx::query_scalar(
        "INSERT INTO game_plays (player_id, pack_id, state_json)
         VALUES ($1, 'lyra', $2) RETURNING id",
    )
    .bind(player)
    .bind(stored)
    .fetch_one(pool)
    .await
    .unwrap();
    (player, play, recruit)
}
