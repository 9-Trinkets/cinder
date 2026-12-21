use super::ContentPack;
use crate::content::types::{
    ActionDefinition, ActionItemStorageTarget, ActionVerbKind, CommandEffect, Interaction,
    ItemDefinition, ItemStorageTarget,
};
use crate::engine::state::WorldState;
use std::collections::BTreeSet;

impl ContentPack {
    /// Whether player item transfers (taking items) are declaratively enabled
    /// by an action in this pack.
    pub fn player_can_take_items(&self) -> bool {
        self.actions
            .iter()
            .any(|a| a.player_enabled && a.verb_kind() == ActionVerbKind::Take)
    }

    /// Whether player item transfers (dropping items) are declaratively enabled
    /// by an action in this pack.
    pub fn player_can_drop_items(&self) -> bool {
        self.actions
            .iter()
            .any(|a| a.player_enabled && a.verb_kind() == ActionVerbKind::Drop)
    }

    /// The command that carries out an interaction, and whether `input` is one
    /// of the aliases or label an interaction declares for itself.
    pub fn interaction_alias_command(&self, input: &str) -> Option<&ActionDefinition> {
        let is_alias = |interaction: &Interaction| {
            interaction.label.eq_ignore_ascii_case(input)
                || interaction
                    .aliases
                    .iter()
                    .any(|alias| alias.eq_ignore_ascii_case(input))
        };
        let declared = self
            .actors
            .iter()
            .any(|actor| actor.interactions.iter().any(is_alias))
            || self.rooms.iter().any(|room| {
                room.features
                    .iter()
                    .any(|feature| feature.interactions.iter().any(is_alias))
            });
        if !declared {
            return None;
        }
        self.actions.iter().find(|action| {
            action.player_enabled && action.has_effect(CommandEffect::UseInteraction)
        })
    }

    pub fn item(&self, item_id: &str) -> Option<&ItemDefinition> {
        let clean_id = item_id.trim();
        if let Some(item) = self.items.iter().find(|item| item.id == clean_id) {
            return Some(item);
        }
        let lower_id = clean_id.to_ascii_lowercase();
        if lower_id != clean_id {
            if let Some(item) = self.items.iter().find(|item| item.id == lower_id) {
                return Some(item);
            }
        }
        if let Some(item) = self.dynamic_items.get(clean_id) {
            return Some(item);
        }
        if lower_id != clean_id {
            if let Some(item) = self.dynamic_items.get(&lower_id) {
                return Some(item);
            }
        }
        if let Ok(Some(item)) = self.dynamic_store.get_item("default", clean_id) {
            self.dynamic_items.insert(item);
            return self.dynamic_items.get(clean_id);
        }
        if lower_id != clean_id {
            if let Ok(Some(item)) = self.dynamic_store.get_item("default", &lower_id) {
                self.dynamic_items.insert(item);
                return self.dynamic_items.get(&lower_id);
            }
        }
        if let Some(item) = self.dynamic_drops.reconstruct_for_id(clean_id) {
            self.dynamic_items.insert(item);
            return self
                .dynamic_items
                .get(clean_id)
                .or_else(|| self.dynamic_items.get(&lower_id));
        }
        None
    }

    /// Generates a uniquely-identified dynamic drop item for `archetype` from this pack's catalog.
    pub fn generate_dynamic_drop(&self, archetype: &str, index: usize) -> Option<ItemDefinition> {
        self.dynamic_drops.generate_single(archetype, index)
    }

    pub fn all_items(&self) -> Vec<&ItemDefinition> {
        if let Ok(store_items) = self.dynamic_store.get_items("default") {
            for item in store_items {
                self.dynamic_items.insert(item);
            }
        }
        let mut all = self.items.iter().collect::<Vec<_>>();
        all.extend(self.dynamic_items.all());
        all
    }

    pub fn insert_dynamic_item(&self, item: ItemDefinition) {
        let _ = self.dynamic_store.save_item("default", &item);
        self.dynamic_items.insert(item);
    }

    pub fn insert_dynamic_items(&self, items: impl IntoIterator<Item = ItemDefinition>) {
        for item in items {
            self.insert_dynamic_item(item);
        }
    }

    /// Display label for an item, falling back to the raw id when the item is
    /// unknown so callers always have a renderable name.
    pub fn item_label<'a>(&'a self, item_id: &'a str) -> &'a str {
        if let Some(item) = self.item(item_id) {
            return item.label.as_str();
        }
        item_id
    }

    pub fn resolve_item_in_scope<'a>(
        &'a self,
        state: &WorldState,
        current_room_id: &str,
        raw_target: &str,
    ) -> Option<&'a ItemDefinition> {
        let target = raw_target.trim().to_ascii_lowercase();
        self.all_items().into_iter().find(|item| {
            (state.has_item(&item.id)
                || state.has_item_in_storage(
                    &item.id,
                    ItemStorageTarget::CurrentRoom,
                    current_room_id,
                )
                || state
                    .takeable_feature_items(self, current_room_id)
                    .iter()
                    .any(|(_, id, _)| id.eq_ignore_ascii_case(&item.id)))
                && (item.id.eq_ignore_ascii_case(&target)
                    || item.label.eq_ignore_ascii_case(&target)
                    || item
                        .tags
                        .iter()
                        .any(|tag| tag.eq_ignore_ascii_case(&target))
                    || item
                        .aliases
                        .iter()
                        .any(|alias| alias.eq_ignore_ascii_case(&target)))
        })
    }

    pub fn crafted_current_room_item_ids(&self) -> BTreeSet<String> {
        self.actions
            .iter()
            .filter(|action| {
                action
                    .item_creation
                    .as_ref()
                    .is_some_and(|ic| ic.storage == ActionItemStorageTarget::CurrentRoom)
            })
            .filter_map(|action| {
                action
                    .item_creation
                    .as_ref()
                    .map(|ic| ic.creates_item.clone())
            })
            .collect()
    }
}
