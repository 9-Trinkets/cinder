use super::{ContentValidator, Diagnostics};
use crate::content::types::{ActorCombatRole, ContentPack};
use std::collections::BTreeSet;

pub(super) struct ActorProfilesValidator;

impl ContentValidator for ActorProfilesValidator {
    fn validate(&self, pack: &ContentPack, diagnostics: &mut Diagnostics) {
        let mut profile_ids = BTreeSet::new();
        for profile in &pack.actor_profiles {
            if profile.id.trim().is_empty() {
                diagnostics.push("actor profile id cannot be empty");
                continue;
            }
            if !profile_ids.insert(profile.id.as_str()) {
                diagnostics.push(format!(
                    "actor profile '{}' is declared more than once",
                    profile.id
                ));
            }
            validate_profile(pack, profile, diagnostics);
        }
        for actor in &pack.actors {
            let mut combat_profiles = 0;
            for profile_id in &actor.profiles {
                match pack.actor_profile(profile_id) {
                    Some(profile) if profile.combat.is_some() => combat_profiles += 1,
                    Some(_) => {}
                    None => diagnostics.push(format!(
                        "actor '{}' references unknown profile '{}'",
                        actor.id, profile_id
                    )),
                }
            }
            if combat_profiles > 1 {
                diagnostics.push(format!(
                    "actor '{}' declares more than one combat profile",
                    actor.id
                ));
            }
        }
        for profile_id in pack.levels.profiles.keys() {
            if pack.actor_profile(profile_id).is_none() {
                diagnostics.push(format!(
                    "levels.profiles references unknown actor profile '{profile_id}'"
                ));
            }
        }
        if pack.settings.dungeon.is_some() {
            for role in [
                ActorCombatRole::Skirmisher,
                ActorCombatRole::Brute,
                ActorCombatRole::Caster,
                ActorCombatRole::Healer,
            ] {
                if pack.actor_profile_for_combat_role(role).is_none() {
                    diagnostics.push(format!(
                        "dungeon content requires an actor profile for combat role '{}'",
                        role.as_str()
                    ));
                }
            }
        }
    }
}

fn validate_profile(
    pack: &ContentPack,
    profile: &crate::content::types::ActorProfileDefinition,
    diagnostics: &mut Diagnostics,
) {
    validate_capabilities(profile, diagnostics);
    validate_skills(pack, profile, diagnostics);
    validate_stats_and_loadout(pack, profile, diagnostics);
    validate_combat(profile, diagnostics);
    validate_interactions(profile, diagnostics);
    validate_shop_inventory(pack, profile, diagnostics);
}

fn validate_capabilities(
    profile: &crate::content::types::ActorProfileDefinition,
    diagnostics: &mut Diagnostics,
) {
    let mut capabilities = BTreeSet::new();
    for capability in &profile.capabilities {
        if !capabilities.insert(*capability) {
            diagnostics.push(format!(
                "actor profile '{}' declares capability '{}' more than once",
                profile.id,
                capability.as_str()
            ));
        }
    }
}

fn validate_skills(
    pack: &ContentPack,
    profile: &crate::content::types::ActorProfileDefinition,
    diagnostics: &mut Diagnostics,
) {
    let mut skills = BTreeSet::new();
    for skill in &profile.skills {
        let skill_key = match (skill.skill_id.as_deref(), skill.skill_capability) {
            (Some(skill_id), _) => format!("id:{skill_id}"),
            (_, Some(capability)) => format!("capability:{capability:?}"),
            _ => String::new(),
        };
        if !skill_key.is_empty() && !skills.insert(skill_key) {
            diagnostics.push(format!(
                "actor profile '{}' declares the same skill more than once",
                profile.id
            ));
        }
        match (skill.skill_id.as_deref(), skill.skill_capability) {
            (Some(skill_id), None) if pack.skill(skill_id).is_none() => diagnostics.push(format!(
                "actor profile '{}' references unknown skill '{}'",
                profile.id, skill_id
            )),
            (None, Some(capability)) if pack.skill_with_capability(capability).is_none() => {
                diagnostics.push(format!(
                    "actor profile '{}' requires missing skill capability '{:?}'",
                    profile.id, capability
                ));
            }
            (Some(_), Some(_)) | (None, None) => diagnostics.push(format!(
                "actor profile '{}' skills must declare exactly one of skill_id or skill_capability",
                profile.id
            )),
            _ => {}
        }
        if skill.power.is_some_and(|power| power.divisor == 0) {
            diagnostics.push(format!(
                "actor profile '{}' skill power divisor must be greater than zero",
                profile.id
            ));
        }
    }
}

fn validate_stats_and_loadout(
    pack: &ContentPack,
    profile: &crate::content::types::ActorProfileDefinition,
    diagnostics: &mut Diagnostics,
) {
    for (stat_id, value) in &profile.stats {
        if !pack.stats.actor.contains_key(stat_id) {
            diagnostics.push(format!(
                "actor profile '{}' references unknown stat '{stat_id}'",
                profile.id
            ));
        }
        if value.divisor == 0 {
            diagnostics.push(format!(
                "actor profile '{}' stat '{stat_id}' divisor must be greater than zero",
                profile.id
            ));
        }
    }
    validate_loadout_maps(
        pack,
        &profile.id,
        &profile.equipment,
        &profile.inventory,
        diagnostics,
    );
    for tier in &profile.loadout_tiers {
        if tier.min_level == 0 {
            diagnostics.push(format!(
                "actor profile '{}' loadout tier min_level must be at least 1",
                profile.id
            ));
        }
        validate_loadout_maps(
            pack,
            &profile.id,
            &tier.equipment,
            &tier.inventory,
            diagnostics,
        );
    }
}

fn validate_loadout_maps(
    pack: &ContentPack,
    profile_id: &str,
    equipment: &std::collections::BTreeMap<String, String>,
    inventory: &std::collections::BTreeMap<String, crate::content::types::DropSpec>,
    diagnostics: &mut Diagnostics,
) {
    for (slot, item_id) in equipment {
        if !pack.settings.equipment_slots.is_empty()
            && !pack.settings.equipment_slots.contains(slot)
        {
            diagnostics.push(format!(
                "actor profile '{profile_id}' equips unknown slot '{slot}'"
            ));
        }
        match pack.item(item_id) {
            None => diagnostics.push(format!(
                "actor profile '{profile_id}' equips unknown item '{item_id}'"
            )),
            Some(item) if !item.equip_slots.iter().any(|allowed| allowed == slot) => {
                diagnostics.push(format!(
                    "actor profile '{profile_id}' item '{item_id}' cannot be equipped in slot '{slot}'"
                ));
            }
            Some(_) => {}
        }
    }
    for item_id in inventory.keys() {
        if pack.item(item_id).is_none() {
            diagnostics.push(format!(
                "actor profile '{profile_id}' inventory references unknown item '{item_id}'"
            ));
        }
    }
}

fn validate_combat(
    profile: &crate::content::types::ActorProfileDefinition,
    diagnostics: &mut Diagnostics,
) {
    if let Some(combat) = &profile.combat {
        for (name, value) in [
            ("health", combat.health),
            ("attack", combat.attack),
            ("defense", combat.defense),
            ("xp", combat.xp),
        ] {
            if value.divisor == 0 {
                diagnostics.push(format!(
                    "actor profile '{}' combat {name} divisor must be greater than zero",
                    profile.id
                ));
            }
        }
    }
}

fn validate_interactions(
    profile: &crate::content::types::ActorProfileDefinition,
    diagnostics: &mut Diagnostics,
) {
    let mut interaction_ids = BTreeSet::new();
    for interaction in &profile.interactions {
        if interaction.id.trim().is_empty() {
            diagnostics.push(format!(
                "actor profile '{}' interaction id cannot be empty",
                profile.id
            ));
        } else if !interaction_ids.insert(interaction.id.as_str()) {
            diagnostics.push(format!(
                "actor profile '{}' declares interaction '{}' more than once",
                profile.id, interaction.id
            ));
        }
    }
}

fn validate_shop_inventory(
    pack: &ContentPack,
    profile: &crate::content::types::ActorProfileDefinition,
    diagnostics: &mut Diagnostics,
) {
    let mut shop_items = BTreeSet::new();
    for listing in &profile.shop_inventory {
        if !shop_items.insert(listing.item_id.as_str()) {
            diagnostics.push(format!(
                "actor profile '{}' lists shop item '{}' more than once",
                profile.id, listing.item_id
            ));
        }
        if pack.item(&listing.item_id).is_none() {
            diagnostics.push(format!(
                "actor profile '{}' shop references unknown item '{}'",
                profile.id, listing.item_id
            ));
        }
    }
}

#[cfg(test)]
#[path = "actor_profiles_tests.rs"]
mod tests;
