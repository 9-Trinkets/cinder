use super::{ContentValidator, Diagnostics};
use crate::content::types::ContentPack;

pub(super) struct DungeonValidator;

impl ContentValidator for DungeonValidator {
    fn validate(&self, pack: &ContentPack, diagnostics: &mut Diagnostics) {
        let Some(dungeon) = pack.settings.dungeon.as_ref() else {
            return;
        };
        for (table_name, drops) in [
            ("regular_monster_drops", &dungeon.regular_monster_drops),
            ("guardian_drops", &dungeon.guardian_drops),
        ] {
            for drop in drops {
                if pack.item(&drop.item_id).is_none() {
                    diagnostics.push(format!(
                        "settings.dungeon.{table_name} references unknown item '{}'",
                        drop.item_id
                    ));
                }
                if drop.count == 0 {
                    diagnostics.push(format!(
                        "settings.dungeon.{table_name} item '{}' count must be greater than 0",
                        drop.item_id
                    ));
                }
                if !(1..=100).contains(&drop.chance_percent) {
                    diagnostics.push(format!(
                        "settings.dungeon.{table_name} item '{}' chance_percent must be between 1 and 100",
                        drop.item_id
                    ));
                }
                if drop
                    .max_floor
                    .is_some_and(|max_floor| max_floor < drop.min_floor)
                {
                    diagnostics.push(format!(
                        "settings.dungeon.{table_name} item '{}' max_floor must be at least min_floor",
                        drop.item_id
                    ));
                }
            }
        }
        validate_generation_config(pack, &dungeon.generation, diagnostics);
    }
}

fn validate_generation_config(
    pack: &ContentPack,
    generation: &crate::content::types::DungeonGenerationConfig,
    diagnostics: &mut Diagnostics,
) {
    if generation.new_npc_chance_denominator == 0 {
        diagnostics.push("settings.dungeon.generation.new_npc_chance_denominator must be > 0");
    } else if generation.new_npc_chance_numerator > generation.new_npc_chance_denominator {
        diagnostics
            .push("settings.dungeon.generation.new_npc_chance_numerator cannot exceed denominator");
    }
    for archetype in generation.quest_archetype_weights.keys() {
        if !crate::content::types::QUEST_ARCHETYPES.contains(&archetype.as_str()) {
            diagnostics.push(format!(
                "settings.dungeon.generation.quest_archetype_weights references unknown archetype '{archetype}'"
            ));
        }
    }
    for profile_id in generation.npc_profile_weights.keys() {
        let valid_npc_profile = pack.actor_profile(profile_id).is_some_and(|profile| {
            profile.combat.is_none()
                && profile.capabilities.iter().any(|cap| {
                    matches!(
                        cap,
                        crate::content::types::ActorCapability::DungeonDelver
                            | crate::content::types::ActorCapability::Merchant
                    )
                })
        });
        if !valid_npc_profile {
            diagnostics.push(format!(
                "settings.dungeon.generation.npc_profile_weights references invalid or non-NPC profile '{profile_id}'"
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::types::{DungeonDropDefinition, DungeonSettingsDefinition};
    use crate::engine::test_fixtures::minimal_test_pack;

    #[test]
    fn generated_dungeon_accepts_live_only_config() {
        let mut pack = minimal_test_pack();
        pack.settings.dungeon = Some(DungeonSettingsDefinition {
            hub_room_id: pack.opening.start_room_id.clone(),
            ..Default::default()
        });
        let mut diagnostics = Diagnostics::default();

        DungeonValidator.validate(&pack, &mut diagnostics);

        assert!(diagnostics.errors.is_empty());
    }

    #[test]
    fn generated_dungeon_rejects_invalid_authored_drops() {
        let mut pack = minimal_test_pack();
        pack.settings.dungeon = Some(DungeonSettingsDefinition {
            hub_room_id: pack.opening.start_room_id.clone(),
            regular_monster_drops: vec![DungeonDropDefinition {
                item_id: "missing".to_string(),
                min_floor: 3,
                max_floor: Some(2),
                count: 0,
                chance_percent: 0,
            }],
            ..Default::default()
        });
        let mut diagnostics = Diagnostics::default();

        DungeonValidator.validate(&pack, &mut diagnostics);

        let rendered = diagnostics
            .errors
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join("\n");
        assert!(rendered.contains("references unknown item 'missing'"));
        assert!(rendered.contains("count must be greater than 0"));
        assert!(rendered.contains("chance_percent must be between 1 and 100"));
        assert!(rendered.contains("max_floor must be at least min_floor"));
    }
}
