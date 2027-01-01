use axum::{
    body::{Body, to_bytes},
    http::Request,
};
use cinder_core::engine::{campaign::CampaignCharter, state::WorldState};
use serde_json::{Value, json};
use tower::ServiceExt;

use super::*;
use crate::{auth::create_token, config::Config};

#[test]
fn quests_snapshot_lists_completed_arc_beats_only_as_completions() {
    let pack = cinder_core::content::loader::load_named_pack("lyra", Some("en")).unwrap();
    let mut state = WorldState::new(&pack);
    state.generated_world.active_arc = Some(serde_json::from_value(json!({
        "ordinal": 2, "resolved": false, "quest_ids": ["placed", "active"],
        "plan": {
            "title": "The Survey", "lore_ids": ["old-city"],
            "beats": [
                {"quest_type":"investigate_site","title":"A Mark","target":"Marker","objective":"Study it.","discovery":"It names a surveyor."},
                {"quest_type":"retrieve_memento","title":"A Plate","target":"Plate","objective":"Find it.","discovery":"It aligns with the mark."},
                {"quest_type":"investigate_site","title":"An Arch","target":"Arch","objective":"Study it.","discovery":"It opens into a square."}
            ],
            "finale": {
                "kind":"unlock_location","room_title":"Lost Square","room_description":"An empty square.",
                "anticipation":"The plate turns.","revelation":"A wall opens."
            }
        }
    })).unwrap());
    state.generated_world.quests = serde_json::from_value(json!([
        {
            "id":"placed","title":"A Mark","arc_title":"The Survey","chain_step":1,
            "patron_name":"Guild","story":"Study it.","target_floor":5,
            "status":"completed","objective":{"kind":"investigate_site","sites":[]}
        },
        {
            "id":"active","title":"A Plate","arc_title":"The Survey","chain_step":2,
            "patron_name":"Guild","story":"Find it.","target_floor":6,
            "status":"active","objective":{"kind":"investigate_site","sites":[]}
        }
    ]))
    .unwrap();
    state.generated_world.chronicle.facts = serde_json::from_value(json!([
        {"id":"placed_discovery","statement":"It names a surveyor.","visibility":"public","introduced_on_floor":5}
    ])).unwrap();
    let mut projection =
        serde_json::to_value(snapshot::SavedState::from_fixture(&state).project(Section::Quests))
            .unwrap();
    assert_eq!(projection["authored_available"], false);
    assert_eq!(projection["rows"].as_array().unwrap().len(), 1);
    assert_eq!(projection["rows"][0]["id"], "placed");
    assert_eq!(projection["rows"][0]["arc_title"], "The Survey");
    assert_eq!(projection["rows"][0]["chain_step"], 1);
    assert_eq!(
        projection["rows"][0]["recorded_outcome"],
        "It names a surveyor."
    );
    let arc = projection["planned_arc"].take();
    assert_eq!(arc["ordinal"], 2);
    assert_eq!(arc["finale_location"], "Lost Square");
    assert_eq!(arc["completed"], 1);
    assert_eq!(arc["total"], 3);
    assert_eq!(arc["beats"].as_array().unwrap().len(), 2);
    assert_eq!(arc["beats"][0]["step"], 2);
    assert_eq!(arc["beats"][0]["status"], "active");
    assert_eq!(arc["beats"][0]["floor"], 6);
    assert_eq!(arc["beats"][0]["quest_type"], "retrieve_memento");
    assert_eq!(arc["beats"][1]["step"], 3);
    assert_eq!(arc["beats"][1]["status"], "planned");
    assert_eq!(arc["beats"][1]["floor"], Value::Null);
}

async fn request(app: &Router, path: &str, token: &str) -> axum::response::Response {
    app.clone()
        .oneshot(
            Request::builder()
                .uri(path)
                .header("authorization", format!("Bearer {token}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap()
}

async fn get(app: &Router, path: &str, token: &str) -> Value {
    let response = request(app, path, token).await;
    assert_eq!(response.status(), StatusCode::OK, "{path}");
    assert_eq!(response.headers()["cache-control"], "no-store");
    serde_json::from_slice(&to_bytes(response.into_body(), 1_000_000).await.unwrap()).unwrap()
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "requires PostgreSQL DATABASE_URL with CREATE DATABASE access"]
async fn inspects_real_pack_saves_with_separate_permission_and_audit(pool: PgPool) {
    let mut config = Config::from_env();
    config.jwt_secret = "inspector-test-key".into();
    let admin = account(&pool, "observer", true).await;
    let player = account(&pool, "reader", false).await;
    let admin_token = create_token(&admin.to_string(), config.jwt_secret.as_bytes()).unwrap();
    let player_token = create_token(&player.to_string(), config.jwt_secret.as_bytes()).unwrap();
    let lyra = save(&pool, player, "lyra").await;
    let isla = save(&pool, player, "isla").await;
    let state = Arc::new(AppState {
        pool: Arc::new(pool.clone()),
        config: Arc::new(config),
    });
    let app = super::super::routes(state.clone()).with_state(state);
    let play_path = format!("/api/admin/users/{player}/plays/{lyra}");
    let static_path = format!("/api/admin/users/{player}/plays/{isla}");

    assert_eq!(
        get(&app, &play_path, &admin_token).await["can_inspect"],
        false
    );
    assert_eq!(
        request(&app, &play_path, &player_token).await.status(),
        StatusCode::FORBIDDEN
    );
    sqlx::query(
        "INSERT INTO transcript_entries (play_id, turn_number, role, text, speaker)
        SELECT $1, n, 'speech', 'Saved line ' || n, 'Guide' FROM generate_series(1, 26) AS n",
    )
    .bind(lyra)
    .execute(&pool)
    .await
    .unwrap();
    for section in ["transcript", "campaign", "quests", "world", "memory"] {
        assert_eq!(
            request(&app, &format!("{play_path}/{section}"), &admin_token)
                .await
                .status(),
            StatusCode::FORBIDDEN
        );
    }
    assert!(audit(&pool).await.is_empty());

    sqlx::query("UPDATE players SET can_inspect_plays = true WHERE id = $1")
        .bind(admin)
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(
        request(
            &app,
            &format!("/api/admin/users/{admin}/plays/{lyra}/transcript"),
            &admin_token
        )
        .await
        .status(),
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        request(&app, &format!("{play_path}/transcript"), &player_token)
            .await
            .status(),
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        get(&app, &play_path, &admin_token).await["campaign_applicable"],
        true
    );
    assert_eq!(
        get(&app, &static_path, &admin_token).await["campaign_applicable"],
        false
    );

    let transcript = get(&app, &format!("{play_path}/transcript"), &admin_token).await;
    assert_eq!(transcript["rows"][0]["speaker"], "Guide");
    assert_eq!(transcript["rows"][0]["text"], "Saved line 26");
    assert_eq!(transcript["has_more"], true);
    let older = get(
        &app,
        &format!("{play_path}/transcript?offset=25"),
        &admin_token,
    )
    .await;
    assert_eq!(older["rows"][0]["text"], "Saved line 1");
    let charter = get(&app, &format!("{play_path}/campaign"), &admin_token).await;
    assert_eq!(charter["charter"]["title"], "Saved charter");
    assert_eq!(charter["charter"]["lore"][0]["visibility"], "gm_only");
    let quests = get(&app, &format!("{play_path}/quests"), &admin_token).await;
    assert_eq!(quests["rows"].as_array().unwrap().len(), 1);
    assert_eq!(
        quests["rows"][0]["recorded_outcome"],
        "The guild recovered the record."
    );
    let authored = get(&app, &format!("{static_path}/quests"), &admin_token).await;
    assert_eq!(authored["rows"][0]["id"], "read-notes");
    assert_eq!(authored["rows"][0]["recorded_outcome"], Value::Null);
    assert!(authored["rows"][0]["authored_note"].is_string());
    let world = get(&app, &format!("{static_path}/world"), &admin_token).await;
    assert_eq!(world["snapshot"]["turn"], 42);
    assert_eq!(world["snapshot"]["explored_floors"], json!([]));
    let actors = world["snapshot"]["actors"].as_array().unwrap();
    assert!(actors.iter().any(
        |actor| actor["is_player"] == true && actor["room_id"] == world["snapshot"]["room_id"]
    ));
    assert_eq!(
        get(&app, &format!("{static_path}/transcript"), &admin_token).await["rows"],
        json!([])
    );
    let memory = get(&app, &format!("{play_path}/memory"), &admin_token).await;
    let snapshot = &memory["snapshot"];
    assert_eq!(
        snapshot["conversations"]["guide::player"]["summary"],
        "They discussed the record."
    );
    assert_eq!(
        snapshot["conversations"]["guide::player"]["lines"][0]["text"],
        "The record is safe."
    );
    assert_eq!(
        snapshot["conversations"]["courier::guide"]["lines"],
        json!([])
    );
    assert_eq!(
        snapshot["personal_memories"]["guide"],
        json!(["Received the record."])
    );
    assert_eq!(snapshot["rumors"], json!(["A document was found."]));
    assert_eq!(snapshot["facts"][0]["visibility"], "gm_only");
    assert_eq!(snapshot["facts"][1]["visibility"], "public");
    assert_eq!(snapshot["deeds"], json!(["Recovered the record."]));
    let empty = get(&app, &format!("{static_path}/memory"), &admin_token).await;
    assert_eq!(empty["snapshot"]["conversations"], json!({}));
    assert_eq!(empty["snapshot"]["rumors"], json!([]));
    assert_eq!(
        audit(&pool).await,
        [
            (admin, player, lyra, "transcript".into()),
            (admin, player, lyra, "transcript".into()),
            (admin, player, lyra, "campaign".into()),
            (admin, player, lyra, "quests".into()),
            (admin, player, isla, "quests".into()),
            (admin, player, isla, "world".into()),
            (admin, player, isla, "transcript".into()),
            (admin, player, lyra, "memory".into()),
            (admin, player, isla, "memory".into()),
        ]
    );
    sqlx::query("UPDATE players SET can_inspect_plays = false WHERE id = $1")
        .bind(admin)
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(
        request(&app, &format!("{play_path}/transcript"), &admin_token)
            .await
            .status(),
        StatusCode::FORBIDDEN,
    );
}

async fn audit(pool: &PgPool) -> Vec<(Uuid, Uuid, Uuid, String)> {
    sqlx::query_as("SELECT inspector_id, owner_id, play_id, section FROM observatory_inspection_audit ORDER BY id")
        .fetch_all(pool).await.unwrap()
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "requires PostgreSQL DATABASE_URL with CREATE DATABASE access"]
async fn inspects_bookmark_snapshot_without_restoring_its_play(pool: PgPool) {
    let mut config = Config::from_env();
    config.jwt_secret = "bookmark-inspector-test-key".into();
    let admin = account(&pool, "observer", true).await;
    let owner = account(&pool, "reader", false).await;
    let token = create_token(&admin.to_string(), config.jwt_secret.as_bytes()).unwrap();
    let owner_token = create_token(&owner.to_string(), config.jwt_secret.as_bytes()).unwrap();
    let play = save(&pool, owner, "lyra").await;
    let bookmark: Uuid = sqlx::query_scalar(
        "INSERT INTO bookmarks (player_id, play_id, pack_id, label, state_json, transcript_json)
         SELECT player_id, id, pack_id, 'At the guild', state_json,
             (SELECT jsonb_agg(jsonb_build_object('turn_number', 42, 'role', 'speech',
                  'text', 'Bookmarked line ' || n, 'speaker', 'Guide') ORDER BY n)
              FROM generate_series(1, 26) AS n)
         FROM game_plays WHERE id = $1 RETURNING id",
    )
    .bind(play)
    .fetch_one(&pool)
    .await
    .unwrap();
    sqlx::query("DELETE FROM game_plays WHERE id = $1")
        .bind(play)
        .execute(&pool)
        .await
        .unwrap();

    let state = Arc::new(AppState {
        pool: Arc::new(pool.clone()),
        config: Arc::new(config),
    });
    let app = super::super::routes(state.clone()).with_state(state);
    let path = format!("/api/admin/users/{owner}/bookmarks/{bookmark}");
    let transcript = format!("{path}/transcript");
    assert_eq!(
        get(&app, &path, &token).await["play"]["bookmark_label"],
        "At the guild"
    );
    assert_eq!(
        request(&app, &transcript, &token).await.status(),
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        request(&app, &transcript, &owner_token).await.status(),
        StatusCode::FORBIDDEN
    );
    sqlx::query("UPDATE players SET can_inspect_plays = true WHERE id = $1")
        .bind(admin)
        .execute(&pool)
        .await
        .unwrap();
    let wrong_owner = format!("/api/admin/users/{admin}/bookmarks/{bookmark}/memory");
    assert_eq!(
        request(&app, &wrong_owner, &token).await.status(),
        StatusCode::NOT_FOUND
    );

    let page = get(&app, &transcript, &token).await;
    assert_eq!(page["has_more"], true);
    assert_eq!(page["rows"][0]["text"], "Bookmarked line 26");
    assert_eq!(page["rows"][0]["speaker"], "Guide");
    let older = get(&app, &format!("{transcript}?offset=25"), &token).await;
    assert_eq!(older["has_more"], false);
    assert_eq!(older["rows"][0]["text"], "Bookmarked line 1");
    assert_eq!(
        get(&app, &format!("{path}/world"), &token).await["snapshot"]["turn"],
        42
    );
    assert_eq!(
        get(&app, &format!("{path}/campaign"), &token).await["charter"]["title"],
        "Saved charter"
    );
    assert_eq!(
        get(&app, &format!("{path}/quests"), &token).await["rows"][0]["id"],
        "record"
    );
    let memory = get(&app, &format!("{path}/memory"), &token).await;
    assert_eq!(
        memory["snapshot"]["rumors"],
        json!(["A document was found."])
    );
    assert_eq!(
        memory["snapshot"]["conversations"]["guide::player"]["lines"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    let audit: Vec<(Uuid, Uuid, Option<Uuid>, Uuid, String)> = sqlx::query_as(
        "SELECT inspector_id, owner_id, play_id, bookmark_id, section
         FROM observatory_inspection_audit ORDER BY id",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(
        audit,
        [
            "transcript",
            "transcript",
            "world",
            "campaign",
            "quests",
            "memory"
        ]
        .map(|section| (admin, owner, None, bookmark, section.into()))
    );
    let plays: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM game_plays")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(plays, 0);
}

async fn account(pool: &PgPool, name: &str, admin: bool) -> Uuid {
    sqlx::query_scalar(
        "INSERT INTO players (username, password_hash, is_admin)
        VALUES ($1, 'fixture', $2) RETURNING id",
    )
    .bind(name)
    .bind(admin)
    .fetch_one(pool)
    .await
    .unwrap()
}

async fn save(pool: &PgPool, owner: Uuid, pack_id: &str) -> Uuid {
    let pack = loader::load_named_pack(pack_id, Some("en")).unwrap();
    let mut state = WorldState::new(&pack);
    state.clock.turn_number = 42;
    if pack_id == "isla" {
        state.active_objective_stage_ids.clear();
        state.completed_stage_ids.insert("stage-read-notes".into());
    }
    if pack_id == "lyra" {
        state.set_conversation_summary("guide", "player", "They discussed the record.".into());
        state.set_conversation_summary("courier", "guide", "They met at the guild.".into());
        state.push_conversation_line("guide", "player", serde_json::from_value(json!({
            "turn_number": 42, "speaker_id": "guide", "speaker_name": "Guide", "text": "The record is safe."
        })).unwrap());
        let chronicle = &mut state.generated_world.chronicle;
        chronicle.record_personal_memory("guide", "Received the record.");
        chronicle.record_rumor("A document was found.");
        chronicle.record_deed("Recovered the record.");
        chronicle.facts = serde_json::from_value(json!([
            {"id": "cause", "statement": "The keeper hid it.", "visibility": "gm_only", "introduced_on_floor": 1},
            {"id": "location", "statement": "The record is at the guild.", "visibility": "public", "introduced_on_floor": 1}
        ])).unwrap();
        state.generated_world.campaign = Some(
            serde_json::from_value::<CampaignCharter>(json!({
                "title": "Saved charter", "opening": "An old guild.", "cast": [], "arcs": [],
                "lore": [{ "id":"old-city", "kind":"history", "statement":"Lost cities remain.",
                    "topics": ["cities"], "visibility": "gm_only" }]
            }))
            .unwrap(),
        );
        let quest = json!({
            "id":"record", "title":"Record recovery", "patron_name":"Guild", "story":"Recover the record.",
            "target_floor":1, "status":"completed", "objective":{"kind":"investigate_site","sites":[]},
            "lore":{"fact_id":"record","statement":"The guild recovered the record."}
        });
        state
            .generated_world
            .quests
            .push(serde_json::from_value(quest).unwrap());
    }
    sqlx::query_scalar(
        "INSERT INTO game_plays (player_id, pack_id, state_json)
        VALUES ($1, $2, $3::jsonb) RETURNING id",
    )
    .bind(owner)
    .bind(pack_id)
    .bind(serde_json::to_string(&state).unwrap())
    .fetch_one(pool)
    .await
    .unwrap()
}
