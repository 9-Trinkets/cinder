//! The state of room features that can be operated: a lamp that is off, dim or
//! bright, a valve that is closed or open.

use super::WorldState;
use crate::content::types::ContentPack;

/// Key a feature's state is stored under.
pub(super) fn feature_state_key(room_id: &str, feature_id: &str) -> String {
    format!("{room_id}::{feature_id}")
}

impl WorldState {
    /// The state a feature is in now: what has been set, or the state it starts
    /// in. `None` for a feature that does not exist or has no states.
    pub fn feature_state(
        &self,
        content: &ContentPack,
        room_id: &str,
        feature_id: &str,
    ) -> Option<String> {
        let feature = content.feature(room_id, feature_id)?;
        if feature.states.is_empty() {
            return None;
        }
        Some(
            self.feature_states
                .get(&feature_state_key(room_id, feature_id))
                .cloned()
                .unwrap_or_else(|| feature.initial_state().to_string()),
        )
    }

    /// Puts a feature in a state. Does nothing for a feature that is unknown, has
    /// no states, or does not declare this one.
    pub fn set_feature_state(
        &mut self,
        content: &ContentPack,
        room_id: &str,
        feature_id: &str,
        state: &str,
    ) -> bool {
        let Some(feature) = content.feature(room_id, feature_id) else {
            return false;
        };
        if !feature.states.iter().any(|declared| declared == state) {
            return false;
        }
        self.feature_states
            .insert(feature_state_key(room_id, feature_id), state.to_string());
        true
    }

    fn resolve_integrity_target<'a>(
        content: &'a ContentPack,
        room_id: &'a str,
        feature_id: &'a str,
    ) -> (&'a str, &'a str) {
        if let Some(feature) = content.feature(room_id, feature_id)
            && !feature.shared_integrity_feature.is_empty()
            && let Some((target_room, target_feat)) =
                feature.shared_integrity_feature.split_once('/')
        {
            (target_room, target_feat)
        } else {
            (room_id, feature_id)
        }
    }

    /// The current structural integrity of a feature, resolving shared targets if declared.
    pub fn feature_integrity(&self, content: &ContentPack, room_id: &str, feature_id: &str) -> i32 {
        let (target_room, target_feat) =
            Self::resolve_integrity_target(content, room_id, feature_id);
        let key = feature_state_key(target_room, target_feat);
        if let Some(val) = self.feature_integrity.get(&key) {
            *val
        } else {
            content
                .feature(target_room, target_feat)
                .and_then(|f| f.integrity.or(f.max_integrity))
                .unwrap_or(0)
        }
    }

    /// Adjusts the structural integrity of a feature, clamped between 0 and max integrity.
    pub fn adjust_feature_integrity(
        &mut self,
        content: &ContentPack,
        room_id: &str,
        feature_id: &str,
        delta: i32,
    ) -> i32 {
        let (target_room, target_feat) =
            Self::resolve_integrity_target(content, room_id, feature_id);
        let feat = content.feature(target_room, target_feat);
        let max_integrity = feat
            .and_then(|f| f.max_integrity.or(f.integrity))
            .unwrap_or(100);
        let initial = feat.and_then(|f| f.integrity).unwrap_or(max_integrity);
        let key = feature_state_key(target_room, target_feat);
        let current = self.feature_integrity.entry(key).or_insert(initial);
        *current = (*current + delta).clamp(0, max_integrity);
        *current
    }

    /// Sets the structural integrity of a feature directly.
    pub fn set_feature_integrity(
        &mut self,
        content: &ContentPack,
        room_id: &str,
        feature_id: &str,
        integrity: i32,
    ) {
        let (target_room, target_feat) =
            Self::resolve_integrity_target(content, room_id, feature_id);
        let key = feature_state_key(target_room, target_feat);
        self.feature_integrity.insert(key, integrity);
    }
}
