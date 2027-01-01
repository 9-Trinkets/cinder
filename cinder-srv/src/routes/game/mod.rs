mod account;
mod bookmarks;
mod opportunities;
mod plays;
mod ws;

use account::{get_me, list_packs, update_me};
use bookmarks::{
    create_bookmark_handler, delete_bookmark_handler, list_pack_bookmarks_handler,
    list_play_bookmarks_handler, resume_bookmark_handler,
};
use plays::{
    cancel_transition_handler, create_play, delete_play_handler, generate_floor_handler,
    list_plays, play_ui, run_command, run_tick, set_locale_handler, transcript_handler,
};
use ws::ws_tick_handler;

use axum::{
    Router,
    http::StatusCode,
    middleware,
    routing::{delete, get, post},
};
use std::sync::Arc;

use crate::auth::auth_middleware;

use super::AppState;

pub(super) fn internal<E: ToString>(e: E) -> (StatusCode, String) {
    (StatusCode::INTERNAL_SERVER_ERROR, e.to_string())
}

pub(super) fn now_unix_secs() -> String {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs()
        .to_string()
}

pub fn routes(state: Arc<AppState>) -> Router<Arc<AppState>> {
    let auth_routes = Router::new()
        .route("/api/me", get(get_me).put(update_me))
        .route("/api/packs", get(list_packs))
        .route(
            "/api/packs/{pack_id}/bookmarks",
            get(list_pack_bookmarks_handler),
        )
        .route("/api/games", get(list_plays).post(create_play))
        .route("/api/games/{id}/command", post(run_command))
        .route(
            "/api/games/{id}/opportunities/presentation",
            post(opportunities::present),
        )
        .route("/api/games/{id}/tick", post(run_tick))
        .route(
            "/api/games/{id}/generate-floor",
            post(generate_floor_handler),
        )
        .route(
            "/api/games/{id}/cancel-transition",
            post(cancel_transition_handler),
        )
        .route("/api/games/{id}/ui", get(play_ui))
        .route("/api/games/{id}/transcript", get(transcript_handler))
        .route("/api/games/{id}/locale", post(set_locale_handler))
        .route(
            "/api/games/{id}/bookmarks",
            get(list_play_bookmarks_handler).post(create_bookmark_handler),
        )
        .route("/api/bookmarks/{id}/resume", post(resume_bookmark_handler))
        .route("/api/bookmarks/{id}", delete(delete_bookmark_handler))
        .route("/api/games/{id}", delete(delete_play_handler))
        .route_layer(middleware::from_fn_with_state(
            state.clone(),
            auth_middleware,
        ));

    let ws_routes = Router::new()
        .route("/api/games/{id}/ws", get(ws_tick_handler))
        .with_state(state);

    auth_routes.merge(ws_routes)
}
