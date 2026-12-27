use super::{ContentValidator, Diagnostics};
use crate::content::types::ContentPack;

pub(super) struct DungeonFallbackValidator;

impl ContentValidator for DungeonFallbackValidator {
    fn validate(&self, pack: &ContentPack, diagnostics: &mut Diagnostics) {
        let Some(dungeon) = pack.settings.dungeon.as_ref() else {
            return;
        };
        if dungeon.fallback_themes.is_empty() {
            diagnostics.push("settings.dungeon.fallback_themes must declare at least one theme");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::types::DungeonSettingsDefinition;
    use crate::engine::test_fixtures::{minimal_dungeon_fallback_theme, minimal_test_pack};

    #[test]
    fn generated_dungeon_requires_an_offline_fallback_theme() {
        let mut pack = minimal_test_pack();
        pack.settings.dungeon = Some(DungeonSettingsDefinition {
            hub_room_id: pack.opening.start_room_id.clone(),
            ..Default::default()
        });
        let mut diagnostics = Diagnostics::default();

        DungeonFallbackValidator.validate(&pack, &mut diagnostics);

        assert_eq!(diagnostics.errors.len(), 1);
        assert_eq!(
            diagnostics.errors[0].to_string(),
            "settings.dungeon.fallback_themes must declare at least one theme"
        );
    }

    #[test]
    fn generated_dungeon_accepts_an_authored_fallback_theme() {
        let mut pack = minimal_test_pack();
        pack.settings.dungeon = Some(DungeonSettingsDefinition {
            hub_room_id: pack.opening.start_room_id.clone(),
            fallback_themes: vec![minimal_dungeon_fallback_theme()],
            ..Default::default()
        });
        let mut diagnostics = Diagnostics::default();

        DungeonFallbackValidator.validate(&pack, &mut diagnostics);

        assert!(diagnostics.errors.is_empty());
    }
}
