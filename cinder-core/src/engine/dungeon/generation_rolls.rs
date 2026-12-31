//! Seeded weighted randomization for dungeon floor quest counts, quest
//! archetypes, and new NPC introductions.

use super::profile_catalog::ActorProfileBrief;
use crate::content::types::{DungeonGenerationConfig, QUEST_ARCHETYPES};
use std::time::{SystemTime, UNIX_EPOCH};

const NEW_NPC_SALT: u64 = 0x9E37_79B9_7F4A_7C15;
const NPC_PROFILE_SALT: u64 = 0xD1B5_4A32_D192_ED03;
const QUEST_COUNT_SALT: u64 = 0xBF58_476D_1CE4_E5B9;
const QUEST_TYPE_SALT: u64 = 0x94D0_49BB_1331_11EB;

/// Tiny deterministic SplitMix64 generator for reproducible tests and
/// lightweight entropy mixing in live playthroughs.
struct SplitMix64(u64);

impl SplitMix64 {
    fn new(seed: u64) -> Self {
        Self(seed)
    }

    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
}

/// Mixes wall-clock nanoseconds with floor and clock counters so live runs
/// get unpredictable rolls while unit tests can supply fixed seeds directly.
pub fn runtime_entropy_seed(floor_number: u32, turn_number: u32, time_minutes: u32) -> u64 {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0);
    let mixed = nanos
        ^ u64::from(turn_number.wrapping_add(1)).wrapping_mul(0x9E37_79B9_7F4A_7C15)
        ^ u64::from(time_minutes.wrapping_add(7)).wrapping_mul(0xBF58_476D_1CE4_E5B9)
        ^ u64::from(floor_number).wrapping_mul(0x517C_C1B7_2722_0A95);
    SplitMix64::new(mixed).next_u64()
}

/// Rolls whether a brand-new dungeon NPC should be introduced on this floor
/// using `new_npc_chance_numerator / new_npc_chance_denominator` (default 1/3).
pub fn roll_introduce_new_npc(config: &DungeonGenerationConfig, seed: u64) -> bool {
    if config.new_npc_chance_numerator == 0 || config.new_npc_chance_denominator == 0 {
        return false;
    }
    if config.new_npc_chance_numerator >= config.new_npc_chance_denominator {
        return true;
    }
    let mut rng = SplitMix64::new(seed ^ NEW_NPC_SALT);
    let roll = rng.next_u64() % u64::from(config.new_npc_chance_denominator);
    roll < u64::from(config.new_npc_chance_numerator)
}

/// Rolls one non-combat NPC profile from `eligible_profiles` using
/// `config.npc_profile_weights` (defaulting unlisted profiles to even weight).
pub fn roll_npc_profile<'a>(
    config: &DungeonGenerationConfig,
    seed: u64,
    eligible_profiles: &[&'a ActorProfileBrief],
) -> Option<&'a ActorProfileBrief> {
    let weighted: Vec<(&'a ActorProfileBrief, u64)> = eligible_profiles
        .iter()
        .filter_map(|&profile| {
            let w = u64::from(config.weight_for_npc_profile(&profile.id));
            (w > 0).then_some((profile, w))
        })
        .collect();
    let total: u64 = weighted.iter().map(|(_, w)| *w).sum();
    if total == 0 {
        return None;
    }
    let mut rng = SplitMix64::new(seed ^ NPC_PROFILE_SALT);
    let mut target = rng.next_u64() % total;
    for &(profile, w) in &weighted {
        if target < w {
            return Some(profile);
        }
        target -= w;
    }
    weighted.first().map(|(p, _)| *p)
}

/// Rolls how many quests (0, 1, or 2) should be authored for this floor using
/// `config.quest_count_weights` (default `[1, 1, 1]`).
pub fn roll_quest_count(config: &DungeonGenerationConfig, seed: u64) -> usize {
    let total: u64 = config
        .quest_count_weights
        .iter()
        .map(|&w| u64::from(w))
        .sum();
    if total == 0 {
        return 0;
    }
    let mut rng = SplitMix64::new(seed ^ QUEST_COUNT_SALT);
    let mut target = rng.next_u64() % total;
    for (count, &weight) in config.quest_count_weights.iter().enumerate() {
        let w = u64::from(weight);
        if target < w {
            return count;
        }
        target -= w;
    }
    0
}

/// Samples up to `count` distinct quest archetypes without replacement using
/// `config.quest_archetype_weights`. Excludes `"deliver_parcel"` when no NPC
/// is present on the floor.
pub fn roll_quest_archetypes(
    config: &DungeonGenerationConfig,
    seed: u64,
    count: usize,
    allow_deliver_parcel: bool,
) -> Vec<String> {
    if count == 0 {
        return Vec::new();
    }
    let mut pool: Vec<(&'static str, u64)> = QUEST_ARCHETYPES
        .iter()
        .filter_map(|&arch| {
            if arch == "deliver_parcel" && !allow_deliver_parcel {
                return None;
            }
            let w = u64::from(config.weight_for_archetype(arch));
            (w > 0).then_some((arch, w))
        })
        .collect();
    let mut rng = SplitMix64::new(seed ^ QUEST_TYPE_SALT);
    let mut chosen = Vec::with_capacity(count.min(pool.len()));
    while chosen.len() < count && !pool.is_empty() {
        let total: u64 = pool.iter().map(|(_, w)| *w).sum();
        if total == 0 {
            break;
        }
        let mut target = rng.next_u64() % total;
        let mut selected_idx = 0;
        for (idx, &(_, w)) in pool.iter().enumerate() {
            if target < w {
                selected_idx = idx;
                break;
            }
            target -= w;
        }
        let (arch, _) = pool.remove(selected_idx);
        chosen.push(arch.to_string());
    }
    chosen
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    #[test]
    fn default_rolls_produce_even_quest_counts_even_archetypes_and_one_third_new_npcs() {
        let config = DungeonGenerationConfig::default();
        let samples = 3000u64;
        let mut npc_hits = 0u64;
        let mut count_buckets = [0u64; 3];
        let mut arch_counts: BTreeMap<String, u64> = BTreeMap::new();

        for seed in 1..=samples {
            if roll_introduce_new_npc(&config, seed) {
                npc_hits += 1;
            }
            let c = roll_quest_count(&config, seed);
            count_buckets[c] += 1;
            for arch in roll_quest_archetypes(&config, seed, 1, true) {
                *arch_counts.entry(arch).or_default() += 1;
            }
        }

        // 1/3 of 3000 = 1000 (+/- 100 tolerance)
        assert!(
            (900..=1100).contains(&npc_hits),
            "expected ~1/3 new NPC rate, got {npc_hits}/{samples}"
        );
        for (idx, &bucket) in count_buckets.iter().enumerate() {
            assert!(
                (900..=1100).contains(&bucket),
                "expected ~1/3 for quest count {idx}, got {bucket}/{samples}"
            );
        }
        // 1/6 of 3000 = 500 (+/- 80 tolerance)
        assert_eq!(arch_counts.len(), QUEST_ARCHETYPES.len());
        for (arch, count) in &arch_counts {
            assert!(
                (420..=580).contains(count),
                "expected ~1/6 for archetype {arch}, got {count}/{samples}"
            );
        }
    }

    #[test]
    fn configurable_weights_skew_and_disable_quest_types_and_exclude_delivery_without_npc() {
        let mut config = DungeonGenerationConfig::default();
        config
            .quest_archetype_weights
            .insert("avenge_foe".to_string(), 0);
        config
            .quest_archetype_weights
            .insert("gather_flora".to_string(), 500);

        for seed in 1..=200 {
            let picked = roll_quest_archetypes(&config, seed, 2, false);
            assert_eq!(picked.len(), 2);
            assert_ne!(picked[0], picked[1], "rolled archetypes must be distinct");
            assert!(!picked.iter().any(|a| a == "avenge_foe"));
            assert!(!picked.iter().any(|a| a == "deliver_parcel"));
        }

        let mut only_zero = DungeonGenerationConfig {
            quest_count_weights: [1, 0, 0],
            new_npc_chance_numerator: 0,
            new_npc_chance_denominator: 3,
            ..Default::default()
        };
        assert_eq!(roll_quest_count(&only_zero, 42), 0);
        assert!(!roll_introduce_new_npc(&only_zero, 42));

        only_zero.new_npc_chance_numerator = 3;
        only_zero.quest_count_weights = [0, 0, 1];
        assert!(roll_introduce_new_npc(&only_zero, 42));
        assert_eq!(roll_quest_count(&only_zero, 42), 2);
    }

    #[test]
    fn npc_profile_rolls_distribute_evenly_and_honor_configurable_weights() {
        let profiles: Vec<ActorProfileBrief> = [
            "delver_spellblade",
            "delver_vanguard",
            "delver_cleric",
            "delver_arcanist",
            "merchant",
        ]
        .iter()
        .map(|id| ActorProfileBrief {
            id: (*id).to_string(),
            description: String::new(),
            combat_role: None,
            capabilities: Vec::new(),
        })
        .collect();
        let refs: Vec<&ActorProfileBrief> = profiles.iter().collect();

        let config = DungeonGenerationConfig::default();
        let mut counts: BTreeMap<String, u64> = BTreeMap::new();
        for seed in 1..=2500 {
            let picked = roll_npc_profile(&config, seed, &refs).expect("profile");
            *counts.entry(picked.id.clone()).or_default() += 1;
        }
        assert_eq!(counts.len(), 5);
        for (id, count) in &counts {
            assert!(
                (420..=580).contains(count),
                "expected ~1/5 for {id}, got {count}/2500"
            );
        }

        let mut custom = DungeonGenerationConfig::default();
        custom
            .npc_profile_weights
            .insert("delver_arcanist".to_string(), 0);
        custom
            .npc_profile_weights
            .insert("delver_vanguard".to_string(), 1000);
        let mut vanguard_hits = 0u64;
        for seed in 1..=300 {
            let picked = roll_npc_profile(&custom, seed, &refs).expect("profile");
            assert_ne!(picked.id, "delver_arcanist");
            if picked.id == "delver_vanguard" {
                vanguard_hits += 1;
            }
        }
        assert!(
            vanguard_hits > 180,
            "expected heavy vanguard skew, got {vanguard_hits}/300"
        );
    }
}
