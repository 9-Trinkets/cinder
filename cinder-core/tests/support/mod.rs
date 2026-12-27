use cinder_core::content::types::ContentPack;
use cinder_core::engine::dungeon::{
    DungeonFloorRequest, GeneratedFloorSpec, build_floor_skeleton, fallback_floor_spec,
};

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
    let dungeon = pack.settings.dungeon.as_ref().expect("dungeon settings");
    let request =
        DungeonFloorRequest::from_skeleton(&skeleton, player_level, "en", "Lyra", Vec::new())
            .with_fallback_content(
                dungeon.fallback_themes.clone(),
                dungeon.fallback_aid_choice.clone(),
            );
    fallback_floor_spec(&request).expect("scripted floor")
}
