use crate::content::types::ContentPack;
use crate::engine::state::WorldState;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

const MAX_DOCTRINE_HISTORY: usize = 5;

/// History entry recording which tactical doctrine and motifs were used on a floor
/// so the AI GM avoids repeating the same strategy across consecutive floors.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FloorDoctrineHistory {
    pub floor_number: u32,
    pub doctrine_name: String,
    #[serde(default)]
    pub motifs: Vec<String>,
}

/// Compact rolling combat telemetry stored on `GeneratedWorld` (omitted when empty).
/// Feeds the adaptive encounter director so deeper floors counter the player's
/// actual playstyle rather than relying solely on fixed floor-number presets.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CombatTelemetry {
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub skill_uses: BTreeMap<String, u32>,
    #[serde(default)]
    pub basic_attacks: u32,
    #[serde(default)]
    pub spells_cast: u32,
    #[serde(default)]
    pub heals_cast: u32,
    #[serde(default)]
    pub aoe_casts: u32,
    #[serde(default)]
    pub enemies_defeated: u32,
    #[serde(default)]
    pub guardians_defeated: u32,
    #[serde(default)]
    pub knockouts: u32,
    #[serde(default)]
    pub potions_used: u32,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub recent_doctrines: Vec<FloorDoctrineHistory>,
}

impl CombatTelemetry {
    pub fn is_empty(&self) -> bool {
        self.skill_uses.is_empty()
            && self.basic_attacks == 0
            && self.spells_cast == 0
            && self.heals_cast == 0
            && self.aoe_casts == 0
            && self.enemies_defeated == 0
            && self.guardians_defeated == 0
            && self.knockouts == 0
            && self.potions_used == 0
            && self.recent_doctrines.is_empty()
    }

    pub fn record_basic_attack(&mut self) {
        self.basic_attacks = self.basic_attacks.saturating_add(1);
        *self.skill_uses.entry("strike".to_string()).or_insert(0) += 1;
    }

    pub fn record_skill_cast(&mut self, skill_id: &str, is_heal: bool, is_aoe: bool) {
        self.spells_cast = self.spells_cast.saturating_add(1);
        if is_heal {
            self.heals_cast = self.heals_cast.saturating_add(1);
        }
        if is_aoe {
            self.aoe_casts = self.aoe_casts.saturating_add(1);
        }
        *self.skill_uses.entry(skill_id.to_string()).or_insert(0) += 1;
    }

    pub fn record_enemy_defeated(&mut self, is_guardian: bool) {
        self.enemies_defeated = self.enemies_defeated.saturating_add(1);
        if is_guardian {
            self.guardians_defeated = self.guardians_defeated.saturating_add(1);
        }
    }

    pub fn record_knockout(&mut self) {
        self.knockouts = self.knockouts.saturating_add(1);
    }

    pub fn record_potion_used(&mut self) {
        self.potions_used = self.potions_used.saturating_add(1);
    }

    pub fn record_floor_doctrine(
        &mut self,
        floor_number: u32,
        doctrine_name: String,
        motifs: Vec<String>,
    ) {
        self.recent_doctrines
            .retain(|entry| entry.floor_number != floor_number);
        self.recent_doctrines.push(FloorDoctrineHistory {
            floor_number,
            doctrine_name,
            motifs,
        });
        if self.recent_doctrines.len() > MAX_DOCTRINE_HISTORY {
            let excess = self.recent_doctrines.len() - MAX_DOCTRINE_HISTORY;
            self.recent_doctrines.drain(0..excess);
        }
    }

    /// Computes a difficulty budget adjustment (`-1..=+2`) based on player mastery
    /// vs. recent knockouts so the dungeon adapts smoothly without unfair spikes.
    pub fn mastery_budget_delta(&self, floor_number: u32) -> i32 {
        if floor_number <= 1 {
            return 0;
        }
        if self.knockouts >= 2 {
            return -1;
        }
        if self.knockouts == 0 && self.guardians_defeated >= 2 && self.enemies_defeated >= 6 {
            return 2;
        }
        if self.knockouts == 0 && self.guardians_defeated >= 1 {
            return 1;
        }
        0
    }

    /// Builds a concise tactical snapshot of how the player fights for the GM prompt
    /// and solvability validator.
    pub fn build_profile(
        &self,
        content: &ContentPack,
        state: &WorldState,
    ) -> PlayerTacticalProfile {
        let player_id = &content.settings.combat.player_actor_id;
        let mut top_skills: Vec<(String, u32)> = self
            .skill_uses
            .iter()
            .map(|(k, v)| (k.clone(), *v))
            .collect();
        top_skills.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        top_skills.truncate(4);

        let mut unlocked_damage_kinds = BTreeSet::from(["physical".to_string()]);
        let mut unlocked_skills = Vec::new();
        for skill in &content.skills.skills {
            if state.actor_has_skill(player_id, &skill.id) {
                unlocked_skills.push(skill.id.clone());
                if let Some(cast) = &skill.cast
                    && let Some(kind) = &cast.damage_kind
                {
                    unlocked_damage_kinds.insert(kind.to_ascii_lowercase());
                }
            }
        }

        let str_val =
            state.effective_actor_stat(content, player_id, &content.settings.combat.attack_stat_id);
        let int_val = state.effective_actor_stat(content, player_id, "intelligence");
        let def_val = state.effective_actor_stat(
            content,
            player_id,
            &content.settings.combat.defense_stat_id,
        );
        let dominant_style = if self.aoe_casts >= 3 && self.aoe_casts * 3 >= self.spells_cast.max(1)
        {
            "aoe_spell_cleave"
        } else if self.heals_cast >= 3 && self.heals_cast * 3 >= self.spells_cast.max(1) {
            "sustain_attrition"
        } else if self.spells_cast > self.basic_attacks && int_val >= str_val {
            "elemental_caster"
        } else if def_val >= str_val {
            "defensive_brawler"
        } else {
            "melee_spellblade"
        };

        PlayerTacticalProfile {
            dominant_style: dominant_style.to_string(),
            top_skills: top_skills
                .into_iter()
                .map(|(id, count)| format!("{id} ({count}x)"))
                .collect(),
            unlocked_skills,
            unlocked_damage_kinds: unlocked_damage_kinds.into_iter().collect(),
            knockouts: self.knockouts,
            potions_used: self.potions_used,
            recent_doctrines: self.recent_doctrines.clone(),
        }
    }
}

/// Read-only summary passed into `DungeonFloorRequest` and the tactical validator.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlayerTacticalProfile {
    #[serde(default)]
    pub dominant_style: String,
    #[serde(default)]
    pub top_skills: Vec<String>,
    #[serde(default)]
    pub unlocked_skills: Vec<String>,
    #[serde(default)]
    pub unlocked_damage_kinds: Vec<String>,
    #[serde(default)]
    pub knockouts: u32,
    #[serde(default)]
    pub potions_used: u32,
    #[serde(default)]
    pub recent_doctrines: Vec<FloorDoctrineHistory>,
}
