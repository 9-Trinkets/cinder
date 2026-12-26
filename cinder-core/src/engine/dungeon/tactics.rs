use super::telemetry::{CombatTelemetry, PlayerTacticalProfile};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// Composable, engine-executable tactical motifs that the AI GM combines on the
/// fly to invent novel floor strategies instead of relying on fixed presets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TacticalTag {
    MultiEnemySquads,
    RoamingPatrol,
    RelentlessHunter,
    FieldHealers,
    BodyguardCourt,
    CounterattackPack,
    RoamingWarband,
    RoomHazardHp,
    RoomHazardMp,
    SymbioticTotem,
    ReinforcementWave,
    ManaSiphonFoes,
    TelegraphedHeavy,
    BattlefieldSummoner,
    GuardianPhaseShift,
}

impl TacticalTag {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::MultiEnemySquads => "multi_enemy_squads",
            Self::RoamingPatrol => "roaming_patrol",
            Self::RelentlessHunter => "relentless_hunter",
            Self::FieldHealers => "field_healers",
            Self::BodyguardCourt => "bodyguard_court",
            Self::CounterattackPack => "counterattack_pack",
            Self::RoamingWarband => "roaming_warband",
            Self::RoomHazardHp => "room_hazard_hp",
            Self::RoomHazardMp => "room_hazard_mp",
            Self::SymbioticTotem => "symbiotic_totem",
            Self::ReinforcementWave => "reinforcement_wave",
            Self::ManaSiphonFoes => "mana_siphon_foes",
            Self::TelegraphedHeavy => "telegraphed_heavy",
            Self::BattlefieldSummoner => "battlefield_summoner",
            Self::GuardianPhaseShift => "guardian_phase_shift",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        let key = raw.trim().to_ascii_lowercase();
        if let Some(exact) = Self::ALL.iter().copied().find(|t| t.as_str() == key) {
            return Some(exact);
        }
        TAG_ALIASES
            .iter()
            .find_map(|&(alias, tag)| (alias == key).then_some(tag))
    }

    /// Threat budget cost for composing this motif onto a floor.
    pub fn cost(self) -> u32 {
        match self {
            Self::MultiEnemySquads
            | Self::RoamingPatrol
            | Self::RoomHazardHp
            | Self::RoomHazardMp
            | Self::ManaSiphonFoes => 2,
            Self::RelentlessHunter
            | Self::FieldHealers
            | Self::BodyguardCourt
            | Self::CounterattackPack
            | Self::RoamingWarband
            | Self::SymbioticTotem
            | Self::TelegraphedHeavy
            | Self::BattlefieldSummoner => 3,
            Self::ReinforcementWave | Self::GuardianPhaseShift => 4,
        }
    }

    /// Earliest floor where this motif may appear so Floor 1 stays approachable.
    pub fn min_floor(self) -> u32 {
        match self {
            Self::RoomHazardHp | Self::TelegraphedHeavy => 1,
            Self::MultiEnemySquads
            | Self::RoamingPatrol
            | Self::RelentlessHunter
            | Self::ManaSiphonFoes
            | Self::RoomHazardMp => 2,
            Self::FieldHealers
            | Self::BodyguardCourt
            | Self::CounterattackPack
            | Self::RoamingWarband
            | Self::SymbioticTotem => 3,
            Self::ReinforcementWave | Self::BattlefieldSummoner | Self::GuardianPhaseShift => 4,
        }
    }

    pub const ALL: [Self; 15] = [
        Self::MultiEnemySquads,
        Self::RoamingPatrol,
        Self::RelentlessHunter,
        Self::FieldHealers,
        Self::BodyguardCourt,
        Self::CounterattackPack,
        Self::RoamingWarband,
        Self::RoomHazardHp,
        Self::RoomHazardMp,
        Self::SymbioticTotem,
        Self::ReinforcementWave,
        Self::ManaSiphonFoes,
        Self::TelegraphedHeavy,
        Self::BattlefieldSummoner,
        Self::GuardianPhaseShift,
    ];
}

const TAG_ALIASES: &[(&str, TacticalTag)] = &[
    ("squads", TacticalTag::MultiEnemySquads),
    ("roamer", TacticalTag::RoamingPatrol),
    ("patrol", TacticalTag::RoamingPatrol),
    ("hunter", TacticalTag::RelentlessHunter),
    ("stalker", TacticalTag::RelentlessHunter),
    ("healers", TacticalTag::FieldHealers),
    ("healer", TacticalTag::FieldHealers),
    ("bodyguard", TacticalTag::BodyguardCourt),
    ("intercept", TacticalTag::BodyguardCourt),
    ("counterattack", TacticalTag::CounterattackPack),
    ("pack", TacticalTag::CounterattackPack),
    ("warband", TacticalTag::RoamingWarband),
    ("hazard_hp", TacticalTag::RoomHazardHp),
    ("hazard", TacticalTag::RoomHazardHp),
    ("hazard_mp", TacticalTag::RoomHazardMp),
    ("mana_hazard", TacticalTag::RoomHazardMp),
    ("totem", TacticalTag::SymbioticTotem),
    ("backlash", TacticalTag::SymbioticTotem),
    ("wave", TacticalTag::ReinforcementWave),
    ("reinforcements", TacticalTag::ReinforcementWave),
    ("mana_siphon", TacticalTag::ManaSiphonFoes),
    ("mp_drain", TacticalTag::ManaSiphonFoes),
    ("telegraph", TacticalTag::TelegraphedHeavy),
    ("heavy_cleave", TacticalTag::TelegraphedHeavy),
    ("summoner", TacticalTag::BattlefieldSummoner),
    ("summon", TacticalTag::BattlefieldSummoner),
    ("phase_shift", TacticalTag::GuardianPhaseShift),
    ("boss_phase", TacticalTag::GuardianPhaseShift),
];

/// Declarative tactical plan authored by the AI GM (or deterministic fallback)
/// and validated against the floor's threat budget before materialization.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FloorTacticalPlan {
    #[serde(default)]
    pub doctrine_name: String,
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub counterplay_hint: String,
    #[serde(default)]
    pub motifs: Vec<String>,
}

/// Validated, budget-clamped tactical blueprint consumed by floor materializers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedTacticalPlan {
    pub doctrine_name: String,
    pub summary: String,
    pub counterplay_hint: String,
    pub motifs: BTreeSet<TacticalTag>,
    pub budget_cap: u32,
    pub spent_budget: u32,
}

impl ResolvedTacticalPlan {
    pub fn has(&self, tag: TacticalTag) -> bool {
        self.motifs.contains(&tag)
    }

    pub fn motif_strings(&self) -> Vec<String> {
        self.motifs.iter().map(|t| t.as_str().to_string()).collect()
    }
}

/// Computes the threat budget for `floor_number`, scaling smoothly forever and
/// adapting gently to player mastery/knockout telemetry.
pub fn floor_threat_budget(floor_number: u32, telemetry: Option<&CombatTelemetry>) -> u32 {
    let base: i32 = match floor_number {
        0 | 1 => 0,
        2 => 5,
        3 => 8,
        4 => 11,
        n => 11 + ((n - 4) as i32) * 2,
    };
    let delta = telemetry.map_or(0, |t| t.mastery_budget_delta(floor_number));
    let min_floor_budget = if floor_number <= 1 { 0 } else { 4 };
    (base + delta).clamp(min_floor_budget, 22) as u32
}

/// Validates and normalizes a GM-authored `FloorTacticalPlan`:
/// - Enforces floor eligibility (`min_floor`) and threat budget cap.
/// - Penalizes repeating the exact motifs used on the previous floor when
///   alternatives exist.
/// - Fills under-budget plans dynamically using telemetry-aware counter motifs.
pub fn resolve_tactical_plan(
    floor_number: u32,
    requested: Option<&FloorTacticalPlan>,
    profile: Option<&PlayerTacticalProfile>,
    budget_cap: u32,
) -> ResolvedTacticalPlan {
    let recent_last_floor: BTreeSet<TacticalTag> = profile
        .and_then(|p| p.recent_doctrines.last())
        .map(|h| {
            h.motifs
                .iter()
                .filter_map(|m| TacticalTag::parse(m))
                .collect()
        })
        .unwrap_or_default();

    let mut chosen = BTreeSet::new();
    let mut spent = 0u32;

    if let Some(plan) = requested {
        // First accept non-repeating GM motifs within budget.
        let parsed: Vec<TacticalTag> = plan
            .motifs
            .iter()
            .filter_map(|m| TacticalTag::parse(m))
            .filter(|tag| tag.min_floor() <= floor_number)
            .collect();
        for tag in parsed.iter().copied() {
            if !recent_last_floor.contains(&tag)
                && !chosen.contains(&tag)
                && spent + tag.cost() <= budget_cap
            {
                chosen.insert(tag);
                spent += tag.cost();
            }
        }
        // Allow repeating GM motifs only if budget still has room.
        for tag in parsed {
            if !chosen.contains(&tag) && spent + tag.cost() <= budget_cap {
                chosen.insert(tag);
                spent += tag.cost();
            }
        }
    }

    // If the GM omitted or undershot the budget, top up with adaptive unrepeated motifs.
    let target_min = budget_cap.saturating_sub(2);
    if spent < target_min {
        for tag in adaptive_candidate_order(floor_number, profile, &recent_last_floor) {
            if tag.min_floor() <= floor_number
                && !chosen.contains(&tag)
                && spent + tag.cost() <= budget_cap
            {
                chosen.insert(tag);
                spent += tag.cost();
                if spent >= target_min {
                    break;
                }
            }
        }
    }

    let doctrine_name = requested
        .map(|p| p.doctrine_name.trim())
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| default_doctrine_name(floor_number, &chosen));
    let summary = requested
        .map(|p| p.summary.trim())
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| default_doctrine_summary(&chosen));
    let counterplay_hint = requested
        .map(|p| p.counterplay_hint.trim())
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| default_counterplay_hint(&chosen));

    ResolvedTacticalPlan {
        doctrine_name,
        summary,
        counterplay_hint,
        motifs: chosen,
        budget_cap,
        spent_budget: spent,
    }
}

/// Ensures an enemy's resistance never nullifies *every* damage kind the player
/// currently has unlocked (physical + unlocked spells).
pub fn ensure_solvable_resistance(
    weakness: &str,
    resistance: Option<&str>,
    unlocked_damage_kinds: &[String],
) -> Option<String> {
    let res = resistance?;
    if res == weakness {
        return None;
    }
    if unlocked_damage_kinds.is_empty() {
        return Some(res.to_string());
    }
    let has_other_option = unlocked_damage_kinds.iter().any(|k| k != res);
    if has_other_option {
        Some(res.to_string())
    } else {
        None
    }
}

/// Concise catalog text included in the AI GM prompt so the GM composes motifs
/// by name rather than inventing unexecutable prose mechanics.
pub fn tactical_catalog_prompt(floor_number: u32, budget_cap: u32) -> String {
    let eligible: Vec<String> = TacticalTag::ALL
        .iter()
        .copied()
        .filter(|tag| tag.min_floor() <= floor_number)
        .map(|tag| format!("- {} (cost {})", tag.as_str(), tag.cost()))
        .collect();
    if eligible.is_empty() || budget_cap == 0 {
        return "Floor 1 introductory delve (budget 0 — keep combat solo and readable)."
            .to_string();
    }
    format!(
        "Floor Threat Budget: {budget_cap} points. Pick a cohesive subset of motifs whose costs sum near {budget_cap} without repeating the previous floor's doctrine:\n{}",
        eligible.join("\n")
    )
}

fn adaptive_candidate_order(
    floor_number: u32,
    profile: Option<&PlayerTacticalProfile>,
    recent: &BTreeSet<TacticalTag>,
) -> Vec<TacticalTag> {
    let style = profile.map(|p| p.dominant_style.as_str()).unwrap_or("");
    let mut preferred = match style {
        "aoe_spell_cleave" => vec![
            TacticalTag::RelentlessHunter,
            TacticalTag::BodyguardCourt,
            TacticalTag::SymbioticTotem,
            TacticalTag::GuardianPhaseShift,
            TacticalTag::TelegraphedHeavy,
            TacticalTag::ManaSiphonFoes,
            TacticalTag::RoomHazardMp,
        ],
        "sustain_attrition" => vec![
            TacticalTag::ManaSiphonFoes,
            TacticalTag::RoomHazardMp,
            TacticalTag::RoomHazardHp,
            TacticalTag::RelentlessHunter,
            TacticalTag::ReinforcementWave,
            TacticalTag::TelegraphedHeavy,
            TacticalTag::GuardianPhaseShift,
        ],
        "elemental_caster" => vec![
            TacticalTag::RoomHazardMp,
            TacticalTag::ManaSiphonFoes,
            TacticalTag::GuardianPhaseShift,
            TacticalTag::CounterattackPack,
            TacticalTag::RoamingWarband,
            TacticalTag::SymbioticTotem,
        ],
        _ => match floor_number {
            2 => vec![
                TacticalTag::MultiEnemySquads,
                TacticalTag::RoamingPatrol,
                TacticalTag::ManaSiphonFoes,
                TacticalTag::RoomHazardHp,
            ],
            3 => vec![
                TacticalTag::MultiEnemySquads,
                TacticalTag::FieldHealers,
                TacticalTag::RoamingPatrol,
                TacticalTag::CounterattackPack,
                TacticalTag::SymbioticTotem,
            ],
            4 => vec![
                TacticalTag::BodyguardCourt,
                TacticalTag::GuardianPhaseShift,
                TacticalTag::FieldHealers,
                TacticalTag::RelentlessHunter,
                TacticalTag::MultiEnemySquads,
                TacticalTag::TelegraphedHeavy,
            ],
            _ => {
                // Rotate cleanly past Floor 4 so deep floors keep changing shape!
                let rotation = (floor_number as usize) % 4;
                let mut pool = vec![
                    TacticalTag::GuardianPhaseShift,
                    TacticalTag::SymbioticTotem,
                    TacticalTag::ReinforcementWave,
                    TacticalTag::BodyguardCourt,
                    TacticalTag::CounterattackPack,
                    TacticalTag::RoamingWarband,
                    TacticalTag::RelentlessHunter,
                    TacticalTag::BattlefieldSummoner,
                    TacticalTag::TelegraphedHeavy,
                    TacticalTag::RoomHazardMp,
                    TacticalTag::RoomHazardHp,
                    TacticalTag::ManaSiphonFoes,
                    TacticalTag::FieldHealers,
                    TacticalTag::MultiEnemySquads,
                ];
                let shift = (rotation * 3) % pool.len();
                pool.rotate_left(shift);
                pool
            }
        },
    };
    for tag in TacticalTag::ALL {
        if !preferred.contains(&tag) {
            preferred.push(tag);
        }
    }
    // Prefer tags not used on the immediately preceding floor.
    let mut non_recent: Vec<TacticalTag> = preferred
        .iter()
        .copied()
        .filter(|t| !recent.contains(t))
        .collect();
    let repeated: Vec<TacticalTag> = preferred
        .into_iter()
        .filter(|t| recent.contains(t))
        .collect();
    non_recent.extend(repeated);
    non_recent
}

fn default_doctrine_name(floor_number: u32, motifs: &BTreeSet<TacticalTag>) -> String {
    if motifs.is_empty() {
        return format!("Floor {floor_number} Vanguard");
    }
    if motifs.contains(&TacticalTag::GuardianPhaseShift)
        && motifs.contains(&TacticalTag::SymbioticTotem)
    {
        "Shifting Ritual Sanctum".to_string()
    } else if motifs.contains(&TacticalTag::ManaSiphonFoes)
        || motifs.contains(&TacticalTag::RoomHazardMp)
    {
        "Arcane Drought".to_string()
    } else if motifs.contains(&TacticalTag::BodyguardCourt) {
        "Royal Phalanx".to_string()
    } else if motifs.contains(&TacticalTag::ReinforcementWave)
        || motifs.contains(&TacticalTag::BattlefieldSummoner)
    {
        "Endless Tide".to_string()
    } else if motifs.contains(&TacticalTag::RelentlessHunter)
        || motifs.contains(&TacticalTag::RoamingWarband)
    {
        "Stalking Hunt".to_string()
    } else if motifs.contains(&TacticalTag::FieldHealers) {
        "Mender's Choir".to_string()
    } else {
        format!("Floor {floor_number} Gauntlet")
    }
}

fn default_doctrine_summary(motifs: &BTreeSet<TacticalTag>) -> String {
    if motifs.is_empty() {
        return "Isolated skirmishers guard the corridors leading to the Floor Guardian."
            .to_string();
    }
    let labels: Vec<&str> = motifs.iter().map(|m| m.as_str()).collect();
    format!("Active floor tactics: {}.", labels.join(", "))
}

fn default_counterplay_hint(motifs: &BTreeSet<TacticalTag>) -> String {
    if motifs.contains(&TacticalTag::SymbioticTotem) {
        "Shatter the resonance totem in the Guardian's chamber first to trigger massive backlash."
            .to_string()
    } else if motifs.contains(&TacticalTag::BodyguardCourt) {
        "The Guardian's sworn escort intercepts physical blows—break the guard or weave elemental spells."
            .to_string()
    } else if motifs.contains(&TacticalTag::ManaSiphonFoes)
        || motifs.contains(&TacticalTag::RoomHazardMp)
    {
        "Watch your mana pool on this floor—use Siphon Slash or Mana Crystals before running dry."
            .to_string()
    } else if motifs.contains(&TacticalTag::TelegraphedHeavy) {
        "When a foe draws back for a heavy cleave, burst it down or step out of the room before the blow lands."
            .to_string()
    } else if motifs.contains(&TacticalTag::GuardianPhaseShift) {
        "The Floor Guardian shifts its elemental stance mid-battle—keep multiple Spellblade arts ready."
            .to_string()
    } else if motifs.contains(&TacticalTag::FieldHealers) {
        "Focus down monster healers before they undo your strikes.".to_string()
    } else if motifs.contains(&TacticalTag::RelentlessHunter) {
        "A relentless hunter prowls these halls—only the Entrance and Camp rooms stay safe."
            .to_string()
    } else {
        "Test elemental weaknesses early and fall back to the spring before facing the Guardian."
            .to_string()
    }
}
