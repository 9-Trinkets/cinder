use std::sync::Arc;

use axum::{
    body::{Body, to_bytes},
    http::{Request, StatusCode},
};
use cinder_core::engine::{
    campaign::{CampaignCharter, CampaignRequest},
    dialogue::{DialogueGenerator, ScriptedDialogueGenerator},
    dungeon::arc::{ArcPlan, ArcPlanningRequest},
    generation::structured::DraftError,
};
use serde_json::{Value, json};
use tower::ServiceExt;

use super::*;
use crate::{auth::create_token, config::Config, routes::AppState};

struct Designer(Result<CampaignCharter, String>, bool);

impl DialogueGenerator for Designer {
    fn generate(
        &self,
        _: &cinder_core::engine::dialogue::DialogueRequest,
    ) -> Result<String, String> {
        unreachable!()
    }

    fn clarify_menu_intent(
        &self,
        request: &cinder_core::engine::dialogue::MenuIntentRequest,
    ) -> Result<cinder_core::engine::dialogue::MenuIntentDecision, String> {
        ScriptedDialogueGenerator::default().clarify_menu_intent(request)
    }

    fn summarize_conversation_memory(
        &self,
        request: &cinder_core::engine::dialogue::ConversationMemorySummaryRequest,
    ) -> Result<String, String> {
        ScriptedDialogueGenerator::default().summarize_conversation_memory(request)
    }

    fn generate_campaign(
        &self,
        _: &CampaignRequest,
        _: Option<&str>,
    ) -> Result<CampaignCharter, DraftError> {
        self.0.clone().map_err(DraftError::Provider)
    }

    fn plan_quest_arc(
        &self,
        _: &ArcPlanningRequest,
        _: Option<&str>,
    ) -> Result<ArcPlan, DraftError> {
        if !self.1 {
            return Err(DraftError::InvalidResponse("invalid fixture arc".into()));
        }
        Ok(serde_json::from_value(json!({
            "title": "The Lost Road",
            "central_question": "Where did the Guild's missing road lead?",
            "lore_ids": ["fact_6"],
            "beats": [
                {"quest_type":"investigate_site","title":"A Survey Mark","target":"Marker","objective":"Study it.","discovery":"It names the Civic Seal."},
                {"quest_type":"retrieve_memento","title":"The Route Plate","target":"Plate","objective":"Recover it.","discovery":"It aligns with the mark."},
                {"quest_type":"investigate_site","title":"The Threshold","target":"Arch","objective":"Study it.","discovery":"It leads to a square."}
            ],
            "finale": {
                "kind":"unlock_location","room_title":"Lost Square","room_description":"An old square.",
                "anticipation":"The plate turns.","revelation":"The Civic Seal once marked the city's borders.",
                "artifact":{"name":"Civic Seal","description":"An engraved bronze seal.","template":"trade_good"}
            }
        })).unwrap())
    }
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "requires PostgreSQL DATABASE_URL with CREATE DATABASE access"]
async fn campaign_failures_and_successful_retry_reconcile_in_dashboard(pool: PgPool) {
    let admin = account(&pool, "ops", true).await;
    let player = account(&pool, "player", false).await;
    let group = Uuid::new_v4();
    let player_id = player.to_string();
    let mut invalid = charter();
    invalid.cast[1].name = invalid.cast[0].name.clone();
    for (draft, success) in [
        (
            Err("role 'campaign_designer' timed out after 18s: private fixture text".into()),
            false,
        ),
        (Ok(invalid), false),
        (Ok(charter()), false),
        (Ok(charter()), true),
    ] {
        let result = create_play_with(
            &pool,
            &player_id,
            "lyra",
            Some("en"),
            Some(group),
            move |pack, seed| {
                CinderRuntime::new_game_with_dialogue_generator(
                    pack,
                    Arc::new(Designer(draft, success)),
                    seed,
                )
                .map_err(|error| error.to_string())
            },
        )
        .await;
        assert_eq!(result.is_ok(), success, "{:?}", result.err());
        let plays: i64 = sqlx::query_scalar("SELECT count(*) FROM game_plays")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(plays, i64::from(success));
    }
    let saved: Value = sqlx::query_scalar("SELECT state_json FROM game_plays")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(
        saved["generated_world"]["active_arc"]["plan"]["title"],
        "The Lost Road"
    );
    create_play_with(&pool, &player_id, "ella", Some("en"), None, |pack, seed| {
        let dialogue = Arc::new(ScriptedDialogueGenerator::default());
        CinderRuntime::new_game_with_dialogue_generator(pack, dialogue, seed)
            .map_err(|error| error.to_string())
    })
    .await
    .unwrap();
    let mut config = Config::from_env();
    config.jwt_secret = "generation-test-only".into();
    let state = Arc::new(AppState {
        config: Arc::new(config),
        pool: Arc::new(pool),
    });
    let app = crate::routes::admin::routes(state.clone()).with_state(state.clone());
    let path =
        format!("/api/admin/generation?pack=lyra&operation=campaign&group={group}&owner={player}");
    let fetch = |account: Uuid, path: String| {
        let token = create_token(&account.to_string(), state.config.jwt_secret.as_bytes()).unwrap();
        app.clone().oneshot(
            Request::builder()
                .uri(path)
                .header("authorization", format!("Bearer {token}"))
                .body(Body::empty())
                .unwrap(),
        )
    };
    assert_eq!(
        fetch(player, path.clone()).await.unwrap().status(),
        StatusCode::FORBIDDEN
    );
    let parse = |response: axum::response::Response| async move {
        assert_eq!(response.status(), StatusCode::OK);
        serde_json::from_slice::<Value>(&to_bytes(response.into_body(), 1_000_000).await.unwrap())
            .unwrap()
    };
    let dashboard = parse(fetch(admin, path.clone()).await.unwrap()).await;
    assert_eq!(dashboard["metrics"]["total"], 4);
    assert_eq!(dashboard["metrics"]["succeeded"], 1);
    assert_eq!(dashboard["metrics"]["failed"], 3);
    assert_eq!(
        dashboard["observed"],
        json!([{"pack_id":"lyra","operation":"campaign"}])
    );
    assert!(!dashboard.to_string().contains("private fixture text"));
    let rows = dashboard["attempts"]["rows"].as_array().unwrap();
    assert_eq!(rows.len(), 4);
    assert_eq!(rows[0]["play_exists"], true);
    assert_eq!(rows[1]["reason"], "campaign.invalid_arc_draft");
    assert_eq!(rows[2]["reason"], "campaign.invalid_cast");
    assert_eq!(rows[3]["failure_category"], "timeout");
    assert!(rows[1..].iter().all(|row| row["play_id"].is_null()));
    assert_ne!(rows[0]["id"], rows[1]["id"]);
    assert_ne!(rows[0]["id"], rows[2]["id"]);
    assert_ne!(rows[1]["id"], rows[2]["id"]);
    let filtered = parse(
        fetch(
            admin,
            format!("{path}&outcome=failed&reason=provider_timeout"),
        )
        .await
        .unwrap(),
    )
    .await;
    assert_eq!(filtered["metrics"]["total"], 1);
    assert_eq!(filtered["attempts"]["rows"][0]["id"], rows[3]["id"]);
}

async fn account(pool: &PgPool, username: &str, admin: bool) -> Uuid {
    sqlx::query_scalar(
        "INSERT INTO players (username, password_hash, is_admin)
        VALUES ($1, 'fixture', $2) RETURNING id",
    )
    .bind(username)
    .bind(admin)
    .fetch_one(pool)
    .await
    .unwrap()
}

fn charter() -> CampaignCharter {
    let lore = [
        "people",
        "deity",
        "faith",
        "realm",
        "organization",
        "history",
        "dungeon",
        "creature",
        "dungeon",
    ];
    let cast = ["Aern", "Vess", "Trehn"].map(|name| {
        json!({
            "id": name.to_lowercase(), "name": name, "role": "Guide", "goal": "Find the gate",
            "connection": "Serves the Guild",
        })
    });
    let arcs = ["oath", "guild", "gate"].map(|name| {
        json!({
            "id": name, "title": name, "premise": "A missing expedition returns.",
        })
    });
    serde_json::from_value(json!({
        "title": "Recorded charter", "opening": "The Guild opens.",
        "lore": lore.into_iter().enumerate().map(|(n, kind)| json!({
            "id": format!("fact_{n}"), "kind": kind, "statement": "The Guild remembers.",
            "topics": ["guild"], "visibility": if n == 8 { "gm_only" } else { "public" },
        })).collect::<Vec<_>>(),
        "cast": cast,
        "arcs": arcs,
    }))
    .unwrap()
}
