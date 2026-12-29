use super::ContentPack;
use crate::content::types::{
    FeatureDescription, MapDefinition, RoomDefinition, RoomExitDefinition, RoomFeatureDefinition,
    TeleportAnchorDefinition,
};
use crate::engine::state::WorldState;

/// A resolved teleport destination returned by [`ContentPack::resolve_teleport_target`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedTeleportTarget {
    pub room_id: String,
    pub is_permanent: bool,
    pub floor_number: Option<u32>,
}

impl ContentPack {
    pub fn map_for_room(&self, room_id: &str) -> Option<&MapDefinition> {
        self.maps
            .iter()
            .find(|map| map.rooms.iter().any(|room| room.room_id == room_id))
    }

    /// The floor a room belongs to (e.g. "1F", "2F", "B1"), checking the room definition first
    /// and falling back to the room's map definition.
    pub fn room_floor(&self, room_id: &str) -> Option<&str> {
        if let Some(room) = self.room(room_id) {
            if let Some(floor) = &room.floor {
                return Some(floor.as_str());
            }
        }
        self.map_for_room(room_id)
            .and_then(|map| map.floor.as_deref())
    }

    /// The map (board) id a room belongs to, or an empty string when the room
    /// is on no map.
    pub fn board_id_for_room(&self, room_id: &str) -> String {
        self.map_for_room(room_id)
            .map(|map| map.id.clone())
            .unwrap_or_default()
    }

    pub fn room(&self, room_id: &str) -> Option<&RoomDefinition> {
        self.room_index.get(room_id).map(|&i| &self.rooms[i])
    }

    pub fn feature(&self, room_id: &str, feature_id: &str) -> Option<&RoomFeatureDefinition> {
        self.room(room_id)?
            .features
            .iter()
            .find(|feature| feature.id == feature_id)
    }

    fn active_feature_description<'a>(
        &'a self,
        state: &WorldState,
        room_id: &str,
        feature: &'a RoomFeatureDefinition,
    ) -> Option<&'a FeatureDescription> {
        feature.descriptions.iter().find(|description| {
            crate::engine::conditions::all_hold(
                &description.when,
                &crate::engine::conditions::ConditionContext::new(self, state, room_id),
            )
        })
    }

    /// The feature label visible in its current state.
    pub fn feature_label(
        &self,
        state: &WorldState,
        room_id: &str,
        feature: &RoomFeatureDefinition,
    ) -> String {
        self.active_feature_description(state, room_id, feature)
            .and_then(|description| description.label.clone())
            .filter(|label| !label.trim().is_empty())
            .unwrap_or_else(|| feature.label.clone())
    }

    /// What inspecting a feature reads right now: the first description whose
    /// conditions hold, else its plain text.
    pub fn feature_inspect_text(
        &self,
        state: &WorldState,
        room_id: &str,
        feature: &RoomFeatureDefinition,
    ) -> String {
        self.active_feature_description(state, room_id, feature)
            .map(|description| description.inspect_text.clone())
            .unwrap_or_else(|| feature.inspect_text.clone())
    }

    /// Whether an exit leaving `from_room_id` can be seen and used right now.
    pub fn exit_is_open(
        &self,
        state: &WorldState,
        from_room_id: &str,
        exit: &RoomExitDefinition,
    ) -> bool {
        crate::engine::conditions::all_hold(
            &exit.when,
            &crate::engine::conditions::ConditionContext::new(self, state, from_room_id),
        )
    }

    /// Exit resolution for the player, honouring exit conditions: an exit whose
    /// conditions do not hold is invisible and won't be resolved (as if it
    /// didn't exist).
    pub fn resolve_exit_for<'a>(
        &'a self,
        state: &WorldState,
        room_id: &str,
        raw_target: &str,
    ) -> Option<&'a RoomExitDefinition> {
        let target = raw_target.trim().to_ascii_lowercase();
        let target_forms = exit_phrase_forms(&target);
        let canonical_dir = canonical_direction_abbrev(target_forms[3]);

        self.room(room_id)?.exits.iter().find(|exit| {
            if !self.exit_is_open(state, room_id, exit) {
                return false;
            }
            let matches_candidate = |cand: &str| {
                let cand_lower = cand.to_ascii_lowercase();
                let cand_forms = exit_phrase_forms(&cand_lower);
                cand_forms
                    .iter()
                    .any(|c| target_forms.contains(c) || canonical_dir == Some(*c))
            };
            matches_candidate(&exit.label)
                || exit.room_id.eq_ignore_ascii_case(target_forms[0])
                || exit.room_id.eq_ignore_ascii_case(target_forms[1])
                || exit.aliases.iter().any(|alias| matches_candidate(alias))
                || self
                    .room(&exit.room_id)
                    .is_some_and(|r| matches_candidate(&r.title))
        })
    }

    /// Resolves a teleport target into its destination room id, whether it is
    /// a permanent anchor rather than a temporary chalk anchor, and any
    /// associated dungeon floor number. Permanent anchors are resolved first
    /// and only while their conditions hold; otherwise armed chalk anchors win.
    pub fn resolve_teleport_target(
        &self,
        state: &WorldState,
        target: &str,
    ) -> Option<ResolvedTeleportTarget> {
        let target = target.trim().to_ascii_lowercase();
        for anchor in &self.teleports.permanent_anchors {
            if self.teleport_anchor_is_armed(state, anchor)
                && (anchor.room_id.eq_ignore_ascii_case(&target)
                    || (!anchor.title.is_empty() && anchor.title.eq_ignore_ascii_case(&target))
                    || anchor
                        .aliases
                        .iter()
                        .any(|alias| alias.eq_ignore_ascii_case(&target)))
            {
                return Some(ResolvedTeleportTarget {
                    room_id: anchor.room_id.clone(),
                    is_permanent: true,
                    floor_number: anchor.floor_number,
                });
            }
        }
        state.chalk_anchors.iter().find_map(|room_id| {
            let title_matches = self
                .room(room_id)
                .is_some_and(|room| room.title.eq_ignore_ascii_case(&target));
            if room_id.eq_ignore_ascii_case(&target) || title_matches {
                Some(ResolvedTeleportTarget {
                    room_id: room_id.clone(),
                    is_permanent: false,
                    floor_number: None,
                })
            } else {
                None
            }
        })
    }

    /// Whether a permanent teleport platform is armed right now.
    pub fn teleport_anchor_is_armed(
        &self,
        state: &WorldState,
        anchor: &TeleportAnchorDefinition,
    ) -> bool {
        crate::engine::conditions::all_hold(
            &anchor.when,
            &crate::engine::conditions::ConditionContext::new(self, state, &anchor.room_id),
        )
    }

    /// Whether any teleport destination is currently reachable: an armed
    /// permanent platform or at least one chalk anchor.
    pub fn has_any_teleport_destination(&self, state: &WorldState) -> bool {
        !state.chalk_anchors.is_empty()
            || self
                .teleports
                .permanent_anchors
                .iter()
                .any(|anchor| self.teleport_anchor_is_armed(state, anchor))
    }

    /// Whether `room_id` hosts a permanent teleport platform or dungeon descent hub.
    pub fn is_permanent_teleport_room(&self, room_id: &str) -> bool {
        self.teleports
            .permanent_anchors
            .iter()
            .any(|anchor| anchor.room_id == room_id)
            || self
                .settings
                .dungeon
                .as_ref()
                .is_some_and(|dungeon| dungeon.hub_room_id == room_id)
    }

    pub fn room_is_reachable(&self, room_id: &str) -> bool {
        !self
            .movement
            .unreachable_rooms
            .iter()
            .any(|id| id == room_id)
    }

    /// Every room reachable from `start_room_id` by walking exits — i.e. the
    /// connected board the player is on. Scripted transitions (like a ladder
    /// descent action) are not exits, so separate boards stay separate.
    pub fn reachable_room_ids(&self, start_room_id: &str) -> std::collections::BTreeSet<String> {
        let mut seen = std::collections::BTreeSet::new();
        let mut queue = std::collections::VecDeque::from([start_room_id.to_string()]);
        while let Some(room_id) = queue.pop_front() {
            if !seen.insert(room_id.clone()) {
                continue;
            }
            for neighbor in self.adjacent_room_ids(&room_id) {
                if !seen.contains(&neighbor) {
                    queue.push_back(neighbor);
                }
            }
        }
        seen
    }

    /// Rooms directly connected to `room_id` by an exit in either direction.
    pub fn adjacent_room_ids(&self, room_id: &str) -> Vec<String> {
        let mut neighbors: Vec<String> = Vec::new();
        if let Some(room) = self.room(room_id) {
            for exit in &room.exits {
                if exit.room_id == room_id
                    || !exit.when.is_empty()
                    || neighbors.contains(&exit.room_id)
                {
                    continue;
                }
                neighbors.push(exit.room_id.clone());
            }
        }
        for other in &self.rooms {
            if other.id == room_id {
                continue;
            }
            let points_back = other
                .exits
                .iter()
                .any(|exit| exit.room_id == room_id && exit.when.is_empty());
            if points_back && !neighbors.contains(&other.id) {
                neighbors.push(other.id.clone());
            }
        }
        neighbors
    }

    pub fn resolve_feature_in_room<'a>(
        &'a self,
        room_id: &str,
        raw_target: &str,
    ) -> Option<&'a RoomFeatureDefinition> {
        let target = raw_target.trim().to_ascii_lowercase();
        self.room(room_id)?.features.iter().find(|feature| {
            feature.label.eq_ignore_ascii_case(&target)
                || feature.id.eq_ignore_ascii_case(&target)
                || feature
                    .aliases
                    .iter()
                    .any(|alias| alias.eq_ignore_ascii_case(&target))
        })
    }
}

fn exit_phrase_forms(lower: &str) -> [&str; 4] {
    let without_the = lower.strip_prefix("the ").unwrap_or(lower).trim();
    let without_to = lower.strip_prefix("to ").unwrap_or(lower).trim();
    let without_to_the = without_to.strip_prefix("the ").unwrap_or(without_to).trim();
    [lower, without_the, without_to, without_to_the]
}

fn canonical_direction_abbrev(s: &str) -> Option<&'static str> {
    match s {
        "n" => Some("north"),
        "s" => Some("south"),
        "e" => Some("east"),
        "w" => Some("west"),
        "ne" => Some("northeast"),
        "nw" => Some("northwest"),
        "se" => Some("southeast"),
        "sw" => Some("southwest"),
        "u" => Some("up"),
        "d" => Some("down"),
        _ => None,
    }
}
