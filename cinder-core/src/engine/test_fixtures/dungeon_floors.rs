use super::dungeon_commissions::sample_commission_for_next_floor;
use crate::content::types::ActorCombatRole;
use crate::engine::dungeon::{
    CastUpdate, ChronicleDelta, DungeonFloorRequest, FactionUpdate, FloorRoomRole,
    FloorTacticalPlan, GeneratedFloorSpec, GeneratedGuardianFlavor, GeneratedItemBlueprint,
    GeneratedItemTemplate, GeneratedMonsterFlavor, GeneratedNpcFlavor, GeneratedQuarryFlavor,
    GeneratedRoomFlavor, GeneratedStoryChoice, SkeletonRoomBrief, StoryArcUpdate,
    resolve_tactical_plan,
};
use serde::Deserialize;
use std::sync::LazyLock;

#[derive(Deserialize)]
struct SampleFloors {
    themes: Vec<FloorTheme>,
    aid_choice: AidChoice,
}

#[derive(Deserialize)]
struct AidChoice {
    id_prefix: String,
    story_flag_prefix: String,
    item_id: String,
    item_label: String,
    reward_gold: i32,
}

#[derive(Deserialize)]
pub(super) struct FloorTheme {
    pub(super) title: String,
    pub(super) biome: String,
    pub(super) summary: String,
    pub(super) skirmisher: String,
    pub(super) brute: String,
    pub(super) caster: String,
    pub(super) healer: String,
    pub(super) guardian: String,
    pub(super) relic: String,
    pub(super) npc_id: String,
    pub(super) npc_name: String,
    pub(super) npc_inspect: String,
    pub(super) npc_greeting: String,
    pub(super) key_name: String,
    pub(super) treasure_name: String,
    pub(super) spring_name: String,
    pub(super) primary_weakness: String,
    pub(super) secondary_weakness: String,
    pub(super) primary_resistance: String,
}

static SAMPLE_FLOORS: LazyLock<SampleFloors> = LazyLock::new(|| {
    serde_json::from_str(include_str!("dungeon_floors.json")).expect("read sample dungeon floors")
});

/// Sample specialist output for integration tests and prompt previews.
pub fn sample_dungeon_floor(request: &DungeonFloorRequest) -> GeneratedFloorSpec {
    let themes = &SAMPLE_FLOORS.themes;
    let index = request.floor_number.saturating_sub(1) as usize % themes.len();
    build_sample_floor(request, &themes[index], Some(&SAMPLE_FLOORS.aid_choice))
}

pub fn minimal_dungeon_floor(request: &DungeonFloorRequest) -> GeneratedFloorSpec {
    build_sample_floor(request, &super::minimal_dungeon_theme(), None)
}

fn build_sample_floor(
    request: &DungeonFloorRequest,
    theme: &FloorTheme,
    aid_choice: Option<&AidChoice>,
) -> GeneratedFloorSpec {
    let floor = request.floor_number;
    let resolved_tactics = resolve_tactical_plan(
        floor,
        None,
        Some(&request.tactical_profile),
        request.threat_budget,
    );
    let rooms = request
        .rooms
        .iter()
        .map(|slot| sample_room_flavor(slot, theme, floor))
        .collect();
    let vault_slot = match floor % 3 {
        1 => "weapon",
        2 => "armor",
        _ => "accessory",
    };
    let relic_slot = match (floor + 1) % 3 {
        1 => "weapon",
        2 => "armor",
        _ => "accessory",
    };

    // Relocate an earlier persistent dungeon NPC on odd floors >= 3 to demonstrate continuity.
    let returning_known = (floor >= 3 && floor % 2 == 1)
        .then(|| request.known_npcs.first())
        .flatten();
    let (actor_id, npc_name, npc_inspect, npc_greeting) = if let Some(known) = returning_known {
        (
            Some(known.actor_id.clone()),
            known.name.clone(),
            format!(
                "{} kneels beside a shaded lantern, comparing notes from Floor {} with the {} walls.",
                known.name, known.last_floor, theme.biome
            ),
            format!(
                "We meet again on Floor {floor}! {} {}",
                theme.npc_greeting, resolved_tactics.counterplay_hint
            ),
        )
    } else {
        let sample_id = if theme.npc_id.starts_with("npc_") {
            theme.npc_id.to_string()
        } else {
            format!("npc_{}", theme.npc_id)
        };
        (
            Some(sample_id),
            theme.npc_name.to_string(),
            theme.npc_inspect.to_string(),
            format!(
                "{} {}",
                theme.npc_greeting, resolved_tactics.counterplay_hint
            ),
        )
    };

    let arc_stage = match floor {
        1 => "foreshadowed",
        2 => "investigated",
        3 => "escalated",
        4 => "climax",
        _ => "escalated",
    };
    let chronicle_delta = ChronicleDelta {
        arc_updates: vec![StoryArcUpdate {
            id: "shifting_seal".to_string(),
            title: "The Shifting Seal of the Labyrinth".to_string(),
            premise: "Each floor reshapes itself around an older architecture buried far below the Guild.".to_string(),
            stage: Some(arc_stage.to_string()),
            new_clue: Some(format!(
                "Floor {floor} ({}) bears carved waystone sigils matching the surface Descent Gate.",
                theme.title
            )),
            ..StoryArcUpdate::default()
        }],
        faction_updates: vec![FactionUpdate {
            id: "silver_compass".to_string(),
            name: "The Silver Compass".to_string(),
            agenda: "Chart the deep strata before the Guild seals the lower gates.".to_string(),
            disposition_delta: 0,
            notes: format!("Scouts reported sightings near Floor {floor} ({}).", theme.title),
        }],
        cast_updates: vec![CastUpdate {
            id: actor_id
                .clone()
                .unwrap_or_else(|| theme.npc_id.to_string()),
            name: npc_name.clone(),
            role: "delver".to_string(),
            goal: format!("Mapping the secrets of Floor {floor} ({}).", theme.title),
            status: Some("delving".to_string()),
            relationship: Some("stranger".to_string()),
            note: Some(format!("Camping on Floor {floor} ({}).", theme.title)),
        }],
        rumors: vec![format!(
            "Delvers speak of {} below Floor {}—and its guardian {}.",
            theme.title,
            floor.saturating_sub(1),
            theme.guardian
        )],
        fact_updates: Vec::new(),
    };

    let mut npc_choices = Vec::new();
    if let Some(aid) = aid_choice {
        npc_choices.push(GeneratedStoryChoice {
            id: format!("{}_f{floor}", aid.id_prefix),
            label: format!("Share {} with {npc_name}", aid.item_label),
            response_line: format!(
                "Much obliged! Take these {} Gold and my sketches of Floor {floor}—stay sharp ahead.",
                aid.reward_gold
            ),
            story_flag: format!("{}_{}", aid.story_flag_prefix, floor),
            deed_summary: format!(
                "Shared supplies with {npc_name} on Floor {floor}, {}.",
                theme.title
            ),
            cost_item: Some(aid.item_id.clone()),
            cost_gold: None,
            reward_item: None,
            reward_blueprint: None,
            reward_gold: Some(aid.reward_gold),
            reveal_floor_map: true,
        });
    }
    GeneratedFloorSpec {
        title: theme.title.to_string(),
        biome: theme.biome.to_string(),
        summary: theme.summary.to_string(),
        rooms,
        monsters: vec![
            GeneratedMonsterFlavor {
                name: theme.skirmisher.to_string(),
                inspect_text: format!(
                    "A nimble denizen of the {} stalking the corridors.",
                    theme.biome
                ),
                profile_id: profile_for_role(request, ActorCombatRole::Skirmisher),
                weakness: theme.primary_weakness.to_string(),
                resistance: Some(theme.primary_resistance.to_string()),
                economic_drop: Some(sample_economic_drop(&theme.skirmisher, &theme.biome)),
            },
            GeneratedMonsterFlavor {
                name: theme.brute.to_string(),
                inspect_text: format!("A hulking predator forged by the {}.", theme.biome),
                profile_id: profile_for_role(request, ActorCombatRole::Brute),
                weakness: theme.secondary_weakness.to_string(),
                resistance: Some("physical".to_string()),
                economic_drop: Some(sample_economic_drop(&theme.brute, &theme.biome)),
            },
            GeneratedMonsterFlavor {
                name: theme.caster.to_string(),
                inspect_text: format!("An eerie conduit of ambient {} mana.", theme.biome),
                profile_id: profile_for_role(request, ActorCombatRole::Caster),
                weakness: "arcane".to_string(),
                resistance: Some(theme.primary_resistance.to_string()),
                economic_drop: Some(sample_economic_drop(&theme.caster, &theme.biome)),
            },
            GeneratedMonsterFlavor {
                name: theme.healer.to_string(),
                inspect_text: format!(
                    "A pale {} acolyte weaving restorative wards over nearby monsters.",
                    theme.biome
                ),
                profile_id: profile_for_role(request, ActorCombatRole::Healer),
                weakness: theme.primary_weakness.to_string(),
                resistance: Some("arcane".to_string()),
                economic_drop: Some(sample_economic_drop(&theme.healer, &theme.biome)),
            },
        ],
        guardian: GeneratedGuardianFlavor {
            name: theme.guardian.to_string(),
            inspect_text: format!(
                "The towering warden of Floor {floor}, guarding the descent stairs beyond."
            ),
            weakness: theme.primary_weakness.to_string(),
            resistance: Some(theme.primary_resistance.to_string()),
            taunt_line: format!(
                "{} raises its crest, barring the stairs to Floor {}.",
                theme.guardian,
                floor + 1
            ),
            relic_name: theme.relic.to_string(),
            relic_inspect: format!("A finely wrought relic claimed from {}.", theme.guardian),
            relic_slot: relic_slot.to_string(),
        },
        npc: GeneratedNpcFlavor {
            actor_id,
            name: npc_name.clone(),
            title: None,
            inspect_text: npc_inspect,
            greeting: npc_greeting,
            recruitment_line: None,
            persona_notes: vec![
                format!("A delver camping on Floor {floor} ({}).", theme.title),
                format!(
                    "Knows that creatures here are weak to {} magic.",
                    theme.primary_weakness
                ),
                format!(
                    "Knows that every Guardian carries a fragment of the Labyrinth's old key; this floor's Guardian is {}.",
                    theme.guardian
                ),
                format!("Tactical warning: {}", resolved_tactics.counterplay_hint),
            ],
            choices: npc_choices,
            profiles: merchant_profile(request, floor).into_iter().collect(),
            merchant_stock: sample_merchant_stock(theme, floor),
        },
        vault_key_name: theme.key_name.to_string(),
        vault_key_inspect: format!(
            "An engraved seal key attuned to the vault of {}.",
            theme.title
        ),
        vault_treasure_name: theme.treasure_name.to_string(),
        vault_treasure_inspect: format!("An adventurer's prize recovered from {}.", theme.title),
        vault_treasure_slot: vault_slot.to_string(),
        spring_name: theme.spring_name.to_string(),
        spring_inspect: "Pure subterranean mana pools here, restoring body and spirit.".to_string(),
        tactical_plan: Some(FloorTacticalPlan {
            motifs: resolved_tactics.motif_strings(),
            doctrine_name: resolved_tactics.doctrine_name,
            summary: resolved_tactics.summary,
            counterplay_hint: resolved_tactics.counterplay_hint,
        }),
        chronicle_delta: Some(chronicle_delta),
        quest_quarries: request
            .quest_obligations
            .iter()
            .filter(|ob| ob.archetype == "avenge_foe")
            .map(|ob| GeneratedQuarryFlavor {
                quest_id: ob.quest_id.clone(),
                inspect_text: format!(
                    "{} lurks amid the {}, bearing jagged scars from past encounters.",
                    ob.target_name, theme.biome
                ),
                profile_id: profile_for_role(request, ActorCombatRole::Brute),
                weakness: theme.primary_weakness.to_string(),
                resistance: Some(theme.primary_resistance.to_string()),
            })
            .collect(),
        next_floor_commissions: sample_commission_for_next_floor(
            floor.saturating_sub(1),
            &theme.title,
            &request.existing_quests,
        )
        .into_iter()
        .collect(),
        npc_movements: Vec::new(),
    }
}

fn sample_economic_drop(creature: &str, biome: &str) -> GeneratedItemBlueprint {
    GeneratedItemBlueprint {
        name: format!("{creature} Remnant"),
        description: format!(
            "A valuable remnant carrying traces of the {biome}, recovered from {creature}."
        ),
        template: GeneratedItemTemplate::TradeGood,
    }
}

fn merchant_profile(request: &DungeonFloorRequest, floor: u32) -> Option<String> {
    floor.is_multiple_of(2).then(|| {
        request
            .actor_profiles
            .iter()
            .find(|profile| {
                profile
                    .capabilities
                    .contains(&crate::content::types::ActorCapability::Merchant)
            })
            .map(|profile| profile.id.clone())
    })?
}

fn sample_merchant_stock(theme: &FloorTheme, floor: u32) -> Vec<GeneratedItemBlueprint> {
    if !floor.is_multiple_of(2) {
        return Vec::new();
    }
    vec![
        GeneratedItemBlueprint {
            name: format!("{} Wayfarer's Blade", theme.title),
            description: format!(
                "A practical blade adapted to the hazards of the {}.",
                theme.biome
            ),
            template: GeneratedItemTemplate::Weapon,
        },
        GeneratedItemBlueprint {
            name: format!("{} Warding Charm", theme.title),
            description: format!(
                "A merchant's charm made from materials gathered in the {}.",
                theme.biome
            ),
            template: GeneratedItemTemplate::Accessory,
        },
    ]
}

fn profile_for_role(request: &DungeonFloorRequest, role: ActorCombatRole) -> String {
    request
        .actor_profiles
        .iter()
        .find(|profile| profile.combat_role == Some(role))
        .map(|profile| profile.id.clone())
        .unwrap_or_else(|| format!("combat_{}", role.as_str()))
}

fn sample_room_flavor(
    slot: &SkeletonRoomBrief,
    theme: &FloorTheme,
    floor: u32,
) -> GeneratedRoomFlavor {
    let role = match slot.role.as_str() {
        "entrance" => FloorRoomRole::Entrance,
        "npc" => FloorRoomRole::Npc,
        "key" => FloorRoomRole::Key,
        "spring" => FloorRoomRole::Spring,
        "vault" => FloorRoomRole::Vault,
        "guardian" => FloorRoomRole::Guardian,
        _ => FloorRoomRole::Encounter,
    };
    let (title, summary, inspect) = match role {
        FloorRoomRole::Entrance => (
            format!("Floor {floor} Safe Landing"),
            format!(
                "A quiet alcove opens onto {}. A return waystone hums softly near the steps.",
                theme.title
            ),
            format!(
                "Carved Guild markers frame the landing above the {}.",
                theme.biome
            ),
        ),
        FloorRoomRole::Npc => (
            format!("Camp in {}", theme.title),
            format!(
                "A sheltered nook within the {} glows with a traveler's lantern.",
                theme.biome
            ),
            "Bedrolls and chalked floor maps litter the dry stone beside the lantern.".to_string(),
        ),
        FloorRoomRole::Key => (
            format!("Reliquary of {}", theme.title),
            format!(
                "Ancient stonework juts from the {}, guarding a half-buried alcove.",
                theme.biome
            ),
            "Scratched runes warn of a locked treasure chamber deeper along this floor."
                .to_string(),
        ),
        FloorRoomRole::Spring => (
            "Magic Spring".to_string(),
            format!(
                "Mist rises from a clear basin tucked inside the {}.",
                theme.biome
            ),
            "The water shimmers with soothing restorative mana.".to_string(),
        ),
        FloorRoomRole::Vault => (
            format!("Sealed Vault of {}", theme.title),
            format!(
                "An ironbound coffer rests on a raised dais amid the {}.",
                theme.biome
            ),
            "A recessed keyhole waits for a matching floor seal.".to_string(),
        ),
        FloorRoomRole::Guardian => (
            format!("Sanctum of {}", theme.guardian),
            format!(
                "A vast chamber closes the {}. Beyond its warden, stone stairs wind downward.",
                theme.biome
            ),
            "Scorch marks and shattered blades testify to past delvers who challenged this hall."
                .to_string(),
        ),
        FloorRoomRole::Encounter => (
            format!("{} Passage", theme.title),
            format!(
                "Shadows shift across the {} as hostile eyes glint in the gloom.",
                theme.biome
            ),
            format!(
                "Claw marks score the walls of this {} corridor.",
                theme.biome
            ),
        ),
    };
    GeneratedRoomFlavor {
        slot_id: slot.slot_id.clone(),
        title,
        summary,
        inspect_text: inspect,
        landmark_name: String::new(),
        landmark_inspect: String::new(),
    }
}
