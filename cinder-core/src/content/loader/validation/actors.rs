use super::{ContentValidator, Diagnostics};
use crate::content::types::ContentPack;
use std::collections::BTreeSet;

pub(super) struct ActorCapabilitiesValidator;

impl ContentValidator for ActorCapabilitiesValidator {
    fn validate(&self, pack: &ContentPack, diagnostics: &mut Diagnostics) {
        for actor in &pack.actors {
            let mut declared = BTreeSet::new();
            for capability in &actor.capabilities {
                if !declared.insert(*capability) {
                    diagnostics.push(format!(
                        "actor '{}' declares capability '{}' more than once",
                        actor.id,
                        capability.as_str()
                    ));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::types::ActorCapability;

    #[test]
    fn rejects_duplicate_actor_capabilities() {
        let mut pack = crate::engine::test_fixtures::minimal_test_pack();
        pack.actors[0].capabilities =
            vec![ActorCapability::MajorEnemy, ActorCapability::MajorEnemy];
        let mut diagnostics = Diagnostics::default();

        ActorCapabilitiesValidator.validate(&pack, &mut diagnostics);

        assert_eq!(diagnostics.errors.len(), 1);
        assert!(
            diagnostics.errors[0]
                .to_string()
                .contains("declares capability 'major_enemy' more than once")
        );
    }
}
