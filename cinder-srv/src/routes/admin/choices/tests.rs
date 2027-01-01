use axum::{
    Router,
    body::{Body, to_bytes},
    http::{Request, StatusCode},
};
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
use tower::ServiceExt;
use uuid::Uuid;

use super::*;
use crate::{auth::create_token, config::Config};

#[sqlx::test(migrations = "./migrations")]
#[ignore = "requires PostgreSQL DATABASE_URL with CREATE DATABASE access"]
async fn aggregates_real_offers_and_choices_across_saved_plays(pool: PgPool) {
    let mut config = Config::from_env();
    config.jwt_secret = "choices-test-key".into();
    let admin = account(&pool, "observer", true).await;
    let player = account(&pool, "reader", false).await;
    let other = account(&pool, "another", false).await;
    let token = |id: Uuid| create_token(&id.to_string(), config.jwt_secret.as_bytes()).unwrap();
    let (admin_token, player_token, other_token) = (token(admin), token(player), token(other));
    let (play, actor, _) = fixture(&pool, player, "Kara", false).await;
    let (other_play, other_actor, foe) = fixture(&pool, other, "Galen", true).await;
    let state = Arc::new(AppState {
        pool: Arc::new(pool.clone()),
        config: Arc::new(config),
    });
    let app = super::super::routes(state.clone())
        .merge(crate::routes::game::routes(state.clone()))
        .with_state(state);
    let dashboard = "/api/admin/choices?pack=lyra";
    assert_eq!(
        call(&app, dashboard, &player_token, None).await.0,
        StatusCode::FORBIDDEN
    );
    let initial = ok(&app, dashboard, &admin_token, None).await;
    assert_eq!(initial["quests"], json!({"label":"Quest types","rows":[]}));
    assert_eq!(initial["sections"][0]["options"], json!([]));
    let path = format!("/api/games/{play}/ui");
    let turn = ok(&app, &path, &player_token, None).await["turn_number"]
        .as_u64()
        .unwrap();
    recruit_offer(&app, play, &player_token, &actor, turn).await;
    recruit_offer(&app, other_play, &other_token, &other_actor, 42).await;
    recruit_offer(&app, other_play, &other_token, &other_actor, 42).await;
    command(
        &app,
        play,
        &player_token,
        &format!("do {actor}:recruit_to_party"),
    )
    .await;

    let turn = ok(&app, &path, &player_token, None).await["turn_number"]
        .as_u64()
        .unwrap();
    let skills = json!(["mend", "mend", "not-a-skill", "sanctuary_mend"]);
    offer(
        &app,
        play,
        &player_token,
        "skills",
        turn - 1,
        skills.clone(),
    )
    .await;
    assert_eq!(
        ok(&app, dashboard, &admin_token, None).await["sections"][0]["options"],
        json!([])
    );
    offer(&app, play, &player_token, "skills", turn, skills.clone()).await;
    offer(&app, play, &player_token, "skills", turn, skills).await;
    command(&app, play, &player_token, "cast mend").await;
    command(&app, play, &player_token, "cast mend").await;
    command(&app, play, &player_token, "cast nonexistent").await;
    offer(
        &app,
        other_play,
        &other_token,
        "skills",
        42,
        json!(["attack"]),
    )
    .await;
    command(
        &app,
        other_play,
        &other_token,
        &format!("attack {}", foe.unwrap()),
    )
    .await;

    let result = ok(&app, dashboard, &admin_token, None).await;
    let sections = &result["sections"];
    assert_eq!(
        sections[0]["options"],
        json!([
            {"group_id":"mend","label":"Mend","offered":1,"chosen":2,"matched":1},
            {"group_id":"strike","label":"Blade Strike","offered":1,"chosen":1,"matched":1}
        ])
    );
    assert_eq!(
        sections[1]["options"],
        json!([
            {"group_id":"delver_cleric","label":"Cleric","offered":2,"chosen":1,"matched":1}
        ])
    );

    sqlx::query(
        "INSERT INTO bookmarks (player_id, pack_id, play_id, state_json)
         SELECT player_id, pack_id, id, state_json FROM game_plays
         CROSS JOIN generate_series(1, 2) WHERE id = $1",
    )
    .bind(play)
    .execute(&pool)
    .await
    .unwrap();
    assert_eq!(
        &ok(&app, dashboard, &admin_token, None).await["sections"],
        sections
    );
    sqlx::query("UPDATE game_plays SET state_json = state_json - 'choices' WHERE id = $1")
        .bind(play)
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(
        &ok(&app, dashboard, &admin_token, None).await["sections"],
        sections
    );
    sqlx::query(
        "INSERT INTO bookmarks (player_id, pack_id, state_json)
         SELECT player_id, 'bookmark-only', state_json FROM bookmarks WHERE play_id = $1 LIMIT 1",
    )
    .bind(play)
    .execute(&pool)
    .await
    .unwrap();
    let archived = ok(
        &app,
        "/api/admin/choices?pack=bookmark-only",
        &admin_token,
        None,
    )
    .await;
    assert_eq!(
        archived["sections"][0]["options"],
        json!([{"group_id":"delver_cleric","label":"Cleric","offered":1,"chosen":1,"matched":1}])
    );
    assert_eq!(
        archived["sections"][1]["options"],
        json!([{"group_id":"mend","label":"Mend","offered":1,"chosen":2,"matched":1}])
    );

    let other_pack = "/api/admin/choices?pack=isla";
    assert_eq!(
        ok(&app, other_pack, &admin_token, None).await,
        json!({"quests":null,"sections":[]})
    );
    sqlx::query("INSERT INTO game_plays (player_id, pack_id, state_json) VALUES ($1, 'isla', $2)")
        .bind(player)
        .bind(json!({"choices":{"exploration_style":{"quiet":{
            "group_id":"quiet","label":"Quiet approach","offered":3,"chosen":1,"matched":1
        }}}}))
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(
        ok(&app, other_pack, &admin_token, None).await["sections"],
        json!([{
            "id":"exploration_style","label":"exploration_style","empty":null,"options":[
                {"group_id":"quiet","label":"Quiet approach","offered":3,"chosen":1,"matched":1}
            ]
        }])
    );
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "requires PostgreSQL DATABASE_URL with CREATE DATABASE access"]
async fn counts_quests_across_plays_and_bookmarks_without_recounting_linked_quests(pool: PgPool) {
    let mut config = Config::from_env();
    config.jwt_secret = "quest-count-test-key".into();
    let admin = account(&pool, "observer", true).await;
    let first = account(&pool, "first", false).await;
    let second = account(&pool, "second", false).await;
    let token = create_token(&admin.to_string(), config.jwt_secret.as_bytes()).unwrap();
    let saved = |quests: Vec<Value>| json!({"generated_world":{"quests":quests}});
    let quest = |id, status, kind| json!({"id":id,"status":status,"objective":{"kind":kind}});
    let completed = quest("shared", "completed", "investigate_site");
    let first_save = saved(vec![
        completed.clone(),
        completed.clone(),
        quest("active", "active", "investigate_site"),
        quest("failed", "failed", "investigate_site"),
        quest("posted", "posted", "investigate_site"),
        quest("bounty", "completed", "avenge_foe"),
        quest("posted-only", "posted", "gather_items"),
    ]);
    for (owner, pack, state) in [
        (first, "lyra", first_save),
        (second, "lyra", saved(vec![completed.clone()])),
        (first, "isla", saved(vec![completed])),
    ] {
        sqlx::query("INSERT INTO game_plays (player_id, pack_id, state_json) VALUES ($1, $2, $3)")
            .bind(owner)
            .bind(pack)
            .bind(state)
            .execute(&pool)
            .await
            .unwrap();
    }
    let bookmark = saved(vec![
        quest("shared", "active", "investigate_site"),
        quest("active", "completed", "investigate_site"),
        quest("archived", "active", "avenge_foe"),
        quest("unassigned", "posted", "gather_items"),
    ]);
    sqlx::query(
        "INSERT INTO bookmarks (player_id, pack_id, play_id, state_json)
         SELECT player_id, pack_id, id, $2 FROM game_plays
         CROSS JOIN generate_series(1, 2) WHERE player_id = $1 AND pack_id = 'lyra'",
    )
    .bind(first)
    .bind(bookmark)
    .execute(&pool)
    .await
    .unwrap();
    for (pack, state) in [
        (
            "lyra",
            saved(vec![quest("shared", "active", "investigate_site")]),
        ),
        (
            "bookmark-only",
            saved(vec![quest("archived", "completed", "gather_items")]),
        ),
    ] {
        sqlx::query("INSERT INTO bookmarks (player_id, pack_id, state_json) VALUES ($1, $2, $3)")
            .bind(first)
            .bind(pack)
            .bind(state)
            .execute(&pool)
            .await
            .unwrap();
    }
    let state = Arc::new(AppState {
        pool: Arc::new(pool),
        config: Arc::new(config),
    });
    let app = super::super::routes(state.clone()).with_state(state);
    assert_eq!(
        ok(&app, "/api/admin/choices?pack=lyra", &token, None).await["quests"]["rows"],
        json!([
            {"id":"investigate_site","label":"Investigation","offered":5,"completed":3},
            {"id":"avenge_foe","label":"Bounty","offered":2,"completed":1}
        ])
    );
    assert_eq!(
        ok(&app, "/api/admin/choices/packs", &token, None).await,
        json!(["bookmark-only", "isla", "lyra"])
    );
    assert_eq!(
        ok(&app, "/api/admin/choices?pack=bookmark-only", &token, None).await["quests"]["rows"],
        json!([{"id":"gather_items","label":"gather_items","offered":1,"completed":1}])
    );
}

async fn account(pool: &PgPool, name: &str, admin: bool) -> Uuid {
    sqlx::query_scalar("INSERT INTO players (username, password_hash, is_admin) VALUES ($1, 'fixture', $2) RETURNING id")
        .bind(name).bind(admin).fetch_one(pool).await.unwrap()
}

async fn fixture(
    pool: &PgPool,
    owner: Uuid,
    name: &str,
    with_foe: bool,
) -> (Uuid, String, Option<String>) {
    let pack = loader::load_named_pack("lyra", Some("en")).unwrap();
    let skeleton = build_floor_skeleton(1, 21);
    let dungeon = pack.settings.dungeon.as_ref().unwrap();
    let request = DungeonFloorRequest::from_skeleton(&skeleton, 1, "en", "Lyra", Vec::new())
        .with_fallback_content(
            dungeon.fallback_themes.clone(),
            dungeon.fallback_aid_choice.clone(),
        );
    let mut spec = fallback_floor_spec(&request).unwrap();
    spec.npc.name = name.into();
    spec.npc.profiles = vec!["delver_cleric".into()];
    let mut floor = materialize_floor(&skeleton, &spec, &pack);
    let actor = floor
        .actors
        .iter()
        .find(|actor| !actor.attackable)
        .unwrap()
        .clone();
    let foe = with_foe.then(|| {
        let foe = floor
            .actors
            .iter_mut()
            .find(|actor| actor.attackable)
            .unwrap();
        foe.room_id.clone_from(&actor.room_id);
        foe.id.clone()
    });
    let mut state = WorldState::new(&pack);
    register_generated_floor(&mut state, &pack, floor);
    state.current_room_id = actor.room_id.clone();
    let player = &pack.settings.combat.player_actor_id;
    state.set_actor_room(player, &actor.room_id);
    state.grant_actor_skill(player, "mend");
    state.grant_actor_skill(player, "sanctuary_mend");
    state.adjust_actor_stat(&pack, player, "mp", 100).unwrap();
    state.clock.turn_number = 42;
    let play = sqlx::query_scalar("INSERT INTO game_plays (player_id, pack_id, state_json) VALUES ($1, 'lyra', $2) RETURNING id")
        .bind(owner).bind(serde_json::to_value(state).unwrap()).fetch_one(pool).await.unwrap();
    (play, actor.id, foe)
}

async fn recruit_offer(app: &Router, play: Uuid, token: &str, actor: &str, turn: u64) {
    offer(
        app,
        play,
        token,
        &format!("interact-actor:{actor}"),
        turn,
        json!([format!("{actor}:recruit_to_party")]),
    )
    .await;
}

async fn offer(app: &Router, play: Uuid, token: &str, panel: &str, turn: u64, ids: Value) {
    ok(
        app,
        &format!("/api/games/{play}/opportunities/presentation"),
        token,
        Some(json!({"surface":"player_choices","panel":panel,"turn":turn,"ids":ids})),
    )
    .await;
}

async fn command(app: &Router, play: Uuid, token: &str, input: &str) {
    ok(
        app,
        &format!("/api/games/{play}/command"),
        token,
        Some(json!({"input":input})),
    )
    .await;
}

async fn ok(app: &Router, path: &str, token: &str, body: Option<Value>) -> Value {
    let (status, body) = call(app, path, token, body).await;
    assert_eq!(status, StatusCode::OK, "{path}: {body}");
    serde_json::from_str(&body).unwrap()
}

async fn call(app: &Router, path: &str, token: &str, body: Option<Value>) -> (StatusCode, String) {
    let response = app
        .clone()
        .oneshot(
            Request::builder()
                .method(if body.is_some() { "POST" } else { "GET" })
                .uri(path)
                .header("authorization", format!("Bearer {token}"))
                .header("content-type", "application/json")
                .body(
                    body.map(|value| Body::from(value.to_string()))
                        .unwrap_or_else(Body::empty),
                )
                .unwrap(),
        )
        .await
        .unwrap();
    let status = response.status();
    let body = to_bytes(response.into_body(), 1_000_000).await.unwrap();
    (status, String::from_utf8(body.to_vec()).unwrap())
}
