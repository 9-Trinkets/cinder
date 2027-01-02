use cinder_core::content::types::ContentPack;
use cinder_core::engine::dungeon::{DungeonFloorRequest, GeneratedFloorSpec, build_floor_skeleton};
use cinder_core::engine::test_fixtures::sample_dungeon_floor;

pub fn scripted_dungeon_floor(pack: &ContentPack, floor_number: u32) -> GeneratedFloorSpec {
    scripted_dungeon_floor_with(pack, floor_number, u64::from(floor_number), 1)
}

pub fn scripted_dungeon_floor_with(
    pack: &ContentPack,
    floor_number: u32,
    seed: u64,
    player_level: u32,
) -> GeneratedFloorSpec {
    let skeleton = build_floor_skeleton(floor_number, seed);
    let request = DungeonFloorRequest::from_skeleton(
        &skeleton,
        player_level,
        &pack.locale,
        &pack.settings.title,
        Vec::new(),
    );
    sample_dungeon_floor(&request)
}
