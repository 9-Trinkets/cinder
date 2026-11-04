use super::{ContentValidator, Diagnostics};
use crate::content::types::{ContentPack, PartyDecisionCondition};
use crate::engine::orders::parse_order;

/// Validates that party directives, initial orders, and OrderIs conditions
/// reference recognized engine order tokens.
pub(super) struct PartyDirectivesValidator;

impl ContentValidator for PartyDirectivesValidator {
    fn validate(&self, pack: &ContentPack, diagnostics: &mut Diagnostics) {
        for party in &pack.settings.parties {
            for directive in &party.directives {
                if parse_order(directive).is_none() {
                    diagnostics.push(format!(
                        "party '{}' declares unknown directive '{directive}'",
                        party.id
                    ));
                }
            }
            for (actor_id, order) in &party.initial_orders {
                if parse_order(order).is_none() {
                    diagnostics.push(format!(
                        "party '{}' declares unknown initial order '{order}' for actor '{actor_id}'",
                        party.id
                    ));
                }
            }
            for rule in &party.combat_rules {
                for condition in &rule.conditions {
                    if let PartyDecisionCondition::OrderIs { orders } = condition {
                        for order in orders {
                            if parse_order(order).is_none() {
                                diagnostics.push(format!(
                                    "party '{}' combat rule '{}' references unknown order '{order}'",
                                    party.id, rule.id
                                ));
                            }
                        }
                    }
                }
            }
        }
        for skill in &pack.skills.skills {
            for reaction in &skill.reactions {
                for condition in &reaction.conditions {
                    if let PartyDecisionCondition::OrderIs { orders } = condition {
                        for order in orders {
                            if parse_order(order).is_none() {
                                diagnostics.push(format!(
                                    "skill '{}' reaction '{}' references unknown order '{order}'",
                                    skill.id, reaction.id
                                ));
                            }
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::types::{
        PartyCombatDecisionRule, PartyDecisionTier, PartyDefinition, PartyReactionAction,
        PartyReactionCooldown, PartyTargetSelection, SkillDefinition,
    };
    use crate::engine::test_fixtures::minimal_test_pack;
    use std::collections::BTreeMap;

    #[test]
    fn valid_directives_pass_validation() {
        let mut pack = minimal_test_pack();
        pack.settings.parties = vec![PartyDefinition {
            id: "player".to_string(),
            directives: vec![
                "guard".to_string(),
                "follow".to_string(),
                "deploy".to_string(),
            ],
            initial_orders: BTreeMap::from([("pip".to_string(), "guard".to_string())]),
            ..Default::default()
        }];
        let mut diagnostics = Diagnostics::default();
        PartyDirectivesValidator.validate(&pack, &mut diagnostics);
        assert!(diagnostics.finish().is_ok());
    }

    #[test]
    fn unknown_directive_is_reported() {
        let mut pack = minimal_test_pack();
        pack.settings.parties = vec![PartyDefinition {
            id: "player".to_string(),
            directives: vec!["standby".to_string()],
            ..Default::default()
        }];
        let mut diagnostics = Diagnostics::default();
        PartyDirectivesValidator.validate(&pack, &mut diagnostics);
        let error = diagnostics.finish().unwrap_err();
        assert!(
            error
                .to_string()
                .contains("party 'player' declares unknown directive 'standby'")
        );
    }

    #[test]
    fn unknown_skill_reaction_order_is_reported() {
        let mut pack = minimal_test_pack();
        pack.skills.skills = vec![SkillDefinition {
            id: "repair_skill".to_string(),
            reactions: vec![PartyCombatDecisionRule {
                id: "repair_rxn".to_string(),
                skill_id: "repair_skill".to_string(),
                tier: PartyDecisionTier::Order,
                window: crate::content::types::PartyReactionWindow::AfterHostileDamage,
                action: PartyReactionAction::Support,
                conditions: vec![PartyDecisionCondition::OrderIs {
                    orders: vec!["repair".to_string()],
                }],
                target: PartyTargetSelection::SelfActor,
                candidate_priority: Vec::new(),
                support_effect: None,
                cooldown: PartyReactionCooldown::ActorCombatInterval,
                message: "msg".to_string(),
            }],
            ..Default::default()
        }];
        let mut diagnostics = Diagnostics::default();
        PartyDirectivesValidator.validate(&pack, &mut diagnostics);
        let error = diagnostics.finish().unwrap_err();
        assert!(error.to_string().contains(
            "skill 'repair_skill' reaction 'repair_rxn' references unknown order 'repair'"
        ));
    }
}
