use crate::content::types::ContentPack;
use crate::engine::state::WorldState;

/// How the player currently perceives events occurring in a target room.
#[derive(Debug, Clone, Copy)]
pub(crate) struct RoomPerception<'a> {
    pub room_title: &'a str,
    pub is_current_room: bool,
    pub is_overlook: bool,
    pub is_adjacent: bool,
    pub exit_direction: Option<&'a str>,
}

impl RoomPerception<'_> {
    /// Whether the player has direct sightline to the room (inside it or from an overlook).
    pub fn has_sightline(&self) -> bool {
        self.is_current_room || self.is_overlook
    }
}

/// Resolves the player's spatial perception of `room_id`.
pub(crate) fn perceive_room<'a>(
    state: &WorldState,
    content: &'a ContentPack,
    room_id: &'a str,
) -> RoomPerception<'a> {
    let is_current_room = room_id == state.current_room_id;
    let is_overlook = !is_current_room
        && content
            .room(&state.current_room_id)
            .is_some_and(|room| room.overlook);
    let is_adjacent = !is_current_room
        && content
            .adjacent_room_ids(&state.current_room_id)
            .iter()
            .any(|r| r == room_id);
    let exit_direction = is_adjacent
        .then(|| {
            content
                .room(&state.current_room_id)?
                .exits
                .iter()
                .find(|e| e.room_id == room_id)
                .map(|e| e.label.as_str())
        })
        .flatten();
    let room_title = content
        .room(room_id)
        .map(|r| r.title.as_str())
        .unwrap_or(room_id);
    RoomPerception {
        room_title,
        is_current_room,
        is_overlook,
        is_adjacent,
        exit_direction,
    }
}
