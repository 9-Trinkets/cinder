use std::collections::{BTreeMap, BTreeSet};

use super::super::WorldState;
use crate::content::types::{ContentPack, ItemDefinition};

impl WorldState {
    /// Sum of stat bonuses granted by items equipped across any slots. If an
    /// item occupies multiple slots (e.g. both `weapon` and `off-hand` for
    /// a two-hand weapon) it pays its bonus once no matter how many slots it
    /// occupies.
    pub fn equipped_stat_bonus(&self, content: &ContentPack, stat_key: &str) -> i32 {
        self.actor_equipped_stat_bonus(content, &content.settings.combat.player_actor_id, stat_key)
    }

    /// Sum of stat bonuses granted by items equipped by a specific actor.
    pub fn actor_equipped_stat_bonus(
        &self,
        content: &ContentPack,
        actor_id: &str,
        stat_key: &str,
    ) -> i32 {
        let eq = if actor_id == content.settings.combat.player_actor_id {
            &self.inventory.equipment
        } else {
            self.actor_equipment(actor_id)
        };
        let mut seen = BTreeSet::new();
        eq.values()
            .filter(|item_id| seen.insert(item_id.as_str()))
            .filter_map(|item_id| content.item(item_id))
            .filter_map(|item| item.stat_bonuses.get(stat_key))
            .sum()
    }

    /// Item id equipped in `slot_id`, if any.
    pub fn equipped_item(&self, slot_id: &str) -> Option<&str> {
        self.inventory.equipment.get(slot_id).map(String::as_str)
    }

    /// Equipment for any actor (for non-player actors, reads `actor_equipment`).
    pub fn actor_equipment(&self, actor_id: &str) -> &BTreeMap<String, String> {
        static EMPTY: std::sync::LazyLock<BTreeMap<String, String>> =
            std::sync::LazyLock::new(BTreeMap::new);
        self.inventory
            .actor_equipment
            .get(actor_id)
            .unwrap_or(&EMPTY)
    }

    /// Item id equipped in `slot_id` for `actor_id`, if any.
    pub fn actor_equipped_item<'a>(&'a self, actor_id: &str, slot_id: &str) -> Option<&'a str> {
        if self.is_player_actor(actor_id) {
            self.equipped_item(slot_id)
        } else {
            self.actor_equipment(actor_id)
                .get(slot_id)
                .map(String::as_str)
        }
    }

    /// Whether `item` currently occupies every slot it requires (i.e. it is
    /// fully equipped). Multi-slot items are only "equipped" when all their
    /// slots hold this exact item.
    pub fn item_is_equipped(&self, item: &ItemDefinition) -> bool {
        let slots = item.occupied_slots();
        !slots.is_empty()
            && slots.iter().all(|slot| {
                self.inventory.equipment.get(slot).map(String::as_str) == Some(item.id.as_str())
            })
    }

    /// Whether `item` is equipped by `actor_id`.
    pub fn actor_item_is_equipped(
        &self,
        content: &ContentPack,
        actor_id: &str,
        item: &ItemDefinition,
    ) -> bool {
        if actor_id == content.settings.combat.player_actor_id {
            self.item_is_equipped(item)
        } else {
            let slots = item.occupied_slots();
            let eq = self.actor_equipment(actor_id);
            !slots.is_empty()
                && slots
                    .iter()
                    .all(|slot| eq.get(slot).map(String::as_str) == Some(item.id.as_str()))
        }
    }
}
