use cinder_core::engine::{runtime::CinderRuntime, state::WorldState};

pub(super) fn assert_invite_not_recorded(runtime: &CinderRuntime, actor_id: &str) {
    runtime
        .run_turn(&format!("do {actor_id}:recruit_to_party"))
        .unwrap();
    assert!(runtime.export_state().unwrap().opportunities.is_empty());
}

pub(super) fn assert_recruitment_recorded(
    runtime: &CinderRuntime,
    state: &WorldState,
    actor_id: &str,
) {
    let recruits: Vec<_> = state.opportunities.records().collect();
    assert_eq!(recruits.len(), 1);
    let recruit = recruits[0];
    assert_eq!(recruit.source, "party_recruitment");
    assert_eq!(recruit.id, actor_id);
    assert_eq!(
        recruit.label,
        runtime.content().actor(actor_id).unwrap().name
    );
    assert_eq!(recruit.presented_turn, None);
    assert_eq!(recruit.selection.as_ref().unwrap().code, "invited");
    assert_eq!(recruit.outcome.as_ref().unwrap().code, "recruited");
}
