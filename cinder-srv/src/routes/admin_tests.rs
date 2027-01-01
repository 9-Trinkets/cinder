use axum::{
    body::{Body, to_bytes},
    http::Request,
};
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;

use super::*;
use crate::{auth::create_token, config::Config};

async fn get(app: &Router, path: &str, token: Option<&str>) -> Response {
    let mut request = Request::builder().uri(path);
    if let Some(token) = token {
        request = request.header(header::AUTHORIZATION, format!("Bearer {token}"));
    }
    app.clone()
        .oneshot(request.body(Body::empty()).unwrap())
        .await
        .unwrap()
}

async fn get_json(app: &Router, path: &str, token: &str) -> Value {
    let response = get(app, path, Some(token)).await;
    assert_eq!(response.status(), StatusCode::OK, "{path}");
    assert_eq!(response.headers()[header::CACHE_CONTROL], "no-store");
    let bytes = to_bytes(response.into_body(), 1_000_000).await.unwrap();
    serde_json::from_slice(&bytes).unwrap()
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "requires PostgreSQL DATABASE_URL with CREATE DATABASE access"]
async fn player_choices_counts_recorded_events_by_pack_and_job(pool: PgPool) {
    let mut config = Config::from_env();
    config.jwt_secret = "choices-test-key".into();
    let (admin, player) = seed(&pool).await;
    let admin_token = create_token(&admin.to_string(), config.jwt_secret.as_bytes()).unwrap();
    let player_token = create_token(&player.to_string(), config.jwt_secret.as_bytes()).unwrap();
    let state = Arc::new(AppState {
        pool: Arc::new(pool.clone()),
        config: Arc::new(config),
    });
    let app = routes(state.clone()).with_state(state);
    let path = "/api/admin/choices";
    assert_eq!(
        get(&app, path, None).await.status(),
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        get(&app, path, Some(&player_token)).await.status(),
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        get_json(&app, path, &admin_token).await,
        json!({"packs":[],"pack":null,"quests":[],"skills":[],"recruitment":[]})
    );

    let play = Uuid::new_v4();
    for (pack, payload) in [
        (
            "offers-only",
            json!({"type":"quest_assigned","quest_type":"memento","quest_id":"same","automatic":true}),
        ),
        (
            "lyra",
            json!({"type":"quest_assigned","quest_type":"memento","quest_id":"same","automatic":true}),
        ),
        (
            "lyra",
            json!({"type":"quest_completed","quest_type":"memento","quest_id":"same"}),
        ),
        (
            "lyra",
            json!({"type":"quest_completed","quest_type":"gathering","quest_id":"old"}),
        ),
        ("lyra", json!({"type":"skill_used","skill_id":"mend"})),
        ("lyra", json!({"type":"skill_used","skill_id":"mend"})),
        (
            "lyra",
            json!({"type":"npc_recruited","actor_id":"one","profile_ids":["public_rumor_listener","delver_cleric"]}),
        ),
        (
            "lyra",
            json!({"type":"npc_recruited","actor_id":"two","profile_ids":["delver_cleric"]}),
        ),
        (
            "lyra",
            json!({"type":"npc_recruited","actor_id":"three","profile_ids":[]}),
        ),
        (
            "retired-pack",
            json!({"type":"skill_used","skill_id":"mend"}),
        ),
        ("unrelated-pack", json!({"type":"other_event"})),
    ] {
        sqlx::query(
            "INSERT INTO gameplay_events (player_id, play_id, pack_id, operation_id, turn_number, payload)
             VALUES ($1, $2, $3, $4, 42, $5)",
        )
        .bind(player)
        .bind(play)
        .bind(pack)
        .bind(Uuid::new_v4())
        .bind(payload)
        .execute(&pool)
        .await
        .unwrap();
    }
    assert_eq!(
        get_json(&app, "/api/admin/choices?pack=lyra&locale=en", &admin_token).await,
        json!({
            "packs":["lyra","retired-pack"],"pack":"lyra",
            "quests":[{"id":"gathering","label":null,"count":1},{"id":"memento","label":null,"count":1}],
            "skills":[{"id":"mend","label":"Mend","count":2}],
            "recruitment":[{"id":"delver_cleric","label":null,"count":2},{"id":"","label":null,"count":1}]
        })
    );
    assert_eq!(
        get_json(&app, "/api/admin/choices?pack=retired-pack", &admin_token).await,
        json!({
            "packs":["lyra","retired-pack"],"pack":"retired-pack","quests":[],
            "skills":[{"id":"mend","label":null,"count":1}],"recruitment":[]
        })
    );
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "requires PostgreSQL DATABASE_URL with CREATE DATABASE access"]
async fn directory_filters_and_protects_saved_plays(pool: PgPool) {
    let mut config = Config::from_env();
    config.jwt_secret = "observatory-test-key".into();
    let (admin, player) = seed(&pool).await;
    let admin_token = create_token(&admin.to_string(), config.jwt_secret.as_bytes()).unwrap();
    let player_token = create_token(&player.to_string(), config.jwt_secret.as_bytes()).unwrap();
    let state = Arc::new(AppState {
        pool: Arc::new(pool.clone()),
        config: Arc::new(config),
    });
    let app = routes(state.clone()).with_state(state);
    let detail = format!("/api/admin/users/{player}");
    for path in ["/api/admin/users", "/api/admin/packs", &detail] {
        assert_eq!(
            get(&app, path, None).await.status(),
            StatusCode::UNAUTHORIZED
        );
        assert_eq!(
            get(&app, path, Some(&player_token)).await.status(),
            StatusCode::FORBIDDEN
        );
    }

    let packs = get_json(&app, "/api/admin/packs", &admin_token).await;
    assert_eq!(packs, json!(["pack-a", "pack-b"]));
    let all = get_json(&app, "/api/admin/users", &admin_token).await;
    assert_eq!(all["rows"].as_array().unwrap().len(), 2);
    let filtered = get_json(&app, "/api/admin/users?q=PLAYER&pack=pack-b", &admin_token).await;
    assert_eq!(filtered["rows"].as_array().unwrap().len(), 1);
    assert_eq!(filtered["rows"][0]["user"]["id"], player.to_string());
    assert_eq!(filtered["rows"][0]["play_count"], 1);
    assert!(filtered["rows"][0]["user"].get("password_hash").is_none());
    for path in [
        "/api/admin/users?q=ADMIN&pack=pack-b",
        "/api/admin/users?q=PLAYER&pack=pack-a",
    ] {
        assert_eq!(get_json(&app, path, &admin_token).await["rows"], json!([]));
    }
    let second = get_json(&app, "/api/admin/users?offset=1", &admin_token).await;
    assert_eq!(second["rows"].as_array().unwrap().len(), 1);
    assert_eq!(second["rows"][0]["user"]["id"], player.to_string());

    let plays = get_json(&app, &detail, &admin_token).await;
    assert_eq!(plays["user"]["id"], player.to_string());
    assert_eq!(plays["plays"]["rows"].as_array().unwrap().len(), 1);
    let play = &plays["plays"]["rows"][0];
    assert_eq!(play["pack_id"], "pack-b");
    assert_eq!(play["status"], "act_ended");
    assert!(play.get("state_json").is_none());
    let bookmarks = &plays["bookmarks"];
    assert_eq!(bookmarks["rows"].as_array().unwrap().len(), 25);
    assert_eq!(bookmarks["has_more"], true);
    assert_eq!(bookmarks["rows"][0]["label"], "Snapshot 26");
    assert_eq!(bookmarks["rows"][0]["pack_id"], "archived-pack");
    assert!(bookmarks["rows"][0].get("state_json").is_none());
    assert!(bookmarks["rows"][0].get("transcript_json").is_none());
    let older = get_json(&app, &format!("{detail}?bookmark_offset=25"), &admin_token).await;
    assert_eq!(older["plays"], plays["plays"]);
    assert_eq!(older["bookmarks"]["rows"].as_array().unwrap().len(), 1);
    assert_eq!(older["bookmarks"]["rows"][0]["label"], "Snapshot 1");
    assert_eq!(older["bookmarks"]["has_more"], false);
    let no_plays_on_page = get_json(&app, &format!("{detail}?offset=1"), &admin_token).await;
    assert_eq!(no_plays_on_page["plays"]["rows"], json!([]));
    assert_eq!(no_plays_on_page["bookmarks"], *bookmarks);

    sqlx::query("UPDATE players SET is_admin = false WHERE id = $1")
        .bind(admin)
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(
        get(&app, &detail, Some(&admin_token)).await.status(),
        StatusCode::FORBIDDEN
    );
}

async fn seed(pool: &PgPool) -> (Uuid, Uuid) {
    let admin = sqlx::query_scalar(
        "INSERT INTO players (username, password_hash, is_admin)
         VALUES ('Admin Reader', 'not-a-real-hash', true) RETURNING id",
    )
    .fetch_one(pool)
    .await
    .unwrap();
    let player = sqlx::query_scalar(
        "INSERT INTO players (username, password_hash)
         VALUES ('Player Reader', 'not-a-real-hash') RETURNING id",
    )
    .fetch_one(pool)
    .await
    .unwrap();
    sqlx::query(
        r#"INSERT INTO game_plays (player_id, pack_id, state_json)
           VALUES ($1, 'pack-a', '{"phase":"active"}'),
                  ($2, 'pack-b', '{"phase":"act_ended","hidden":"not in the summary"}')"#,
    )
    .bind(admin)
    .bind(player)
    .execute(pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO game_plays (id, player_id, pack_id) VALUES
         ('11111111-1111-4111-8111-111111111111', $1, 'archived-pack')",
    )
    .bind(player)
    .execute(pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO bookmarks (player_id, pack_id, play_id, label, state_json, transcript_json, created_at)
         SELECT $1::uuid, 'archived-pack', '11111111-1111-4111-8111-111111111111'::uuid,
                'Snapshot ' || n, '{\"secret\":true}', '[\"private\"]', now() + n * interval '1 second'
         FROM generate_series(1, 26) AS n
         UNION ALL SELECT $2, 'pack-a', NULL, 'Other account', '{}'::jsonb, '[]'::jsonb, now()",
    )
    .bind(player)
    .bind(admin)
    .execute(pool)
    .await
    .unwrap();
    sqlx::query("DELETE FROM game_plays WHERE id = '11111111-1111-4111-8111-111111111111'")
        .execute(pool)
        .await
        .unwrap();
    (admin, player)
}
