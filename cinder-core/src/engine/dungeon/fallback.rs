use super::chronicle::{CastUpdate, ChronicleDelta, FactionUpdate, StoryArcUpdate};
use super::skeleton::FloorRoomRole;
use super::spec::{
    DungeonFloorRequest, GeneratedFloorSpec, GeneratedGuardianFlavor, GeneratedMonsterFlavor,
    GeneratedNpcFlavor, GeneratedRoomFlavor, GeneratedStoryChoice, SkeletonRoomBrief,
};
use super::tactics::{FloorTacticalPlan, resolve_tactical_plan};

/// Deterministic, atmospheric fallback floor generator (offline & test friendly).
pub fn fallback_floor_spec(request: &DungeonFloorRequest) -> GeneratedFloorSpec {
    let floor = request.floor_number;
    let theme = &FALLBACK_THEMES[((floor.saturating_sub(1)) as usize) % FALLBACK_THEMES.len()];
    let resolved_tactics = resolve_tactical_plan(
        floor,
        None,
        Some(&request.tactical_profile),
        request.threat_budget,
    );
    let rooms = request
        .rooms
        .iter()
        .map(|slot| fallback_room_flavor(slot, theme, floor))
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

    // Reintroduce an earlier recurring delver on odd floors >= 3 to demonstrate cast continuity.
    let returning_cast = (floor >= 3 && floor % 2 == 1)
        .then(|| request.chronicle.cast.first())
        .flatten();
    let (recurring_id, npc_name, npc_inspect, npc_greeting) = if let Some(member) = returning_cast {
        (
            Some(member.id.clone()),
            member.name.clone(),
            format!(
                "{} kneels beside a shaded lantern, comparing notes from Floor {} with the {} walls.",
                member.name, member.last_floor, theme.biome
            ),
            format!(
                "We meet again on Floor {floor}! {} {}",
                theme.npc_greeting, resolved_tactics.counterplay_hint
            ),
        )
    } else {
        (
            Some(theme.npc_id.to_string()),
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
        }],
        faction_updates: vec![FactionUpdate {
            id: "silver_compass".to_string(),
            name: "The Silver Compass".to_string(),
            agenda: "Chart the deep strata before the Guild seals the lower gates.".to_string(),
            disposition_delta: 0,
            notes: format!("Scouts reported sightings near Floor {floor} ({}).", theme.title),
        }],
        cast_updates: vec![CastUpdate {
            id: recurring_id
                .clone()
                .unwrap_or_else(|| theme.npc_id.to_string()),
            name: npc_name.clone(),
            role: "delver".to_string(),
            goal: format!("Mapping the secrets of Floor {floor} ({}).", theme.title),
            status: Some("delving".to_string()),
            relationship: Some("friendly".to_string()),
            note: Some(format!("Shared floor intel on {} with Lyra.", theme.title)),
        }],
        rumors: vec![format!(
            "Delvers speak of {} below Floor {}—and its guardian {}.",
            theme.title,
            floor.saturating_sub(1),
            theme.guardian
        )],
    };

    let npc_choices = vec![
        GeneratedStoryChoice {
            id: format!("share_tonic_f{floor}"),
            label: format!("Share a Herb Draught with {npc_name} (Gain Intel & 20 Gold)"),
            response_line: format!(
                "{npc_name} accepts the tonic gratefully, pressing a pouch of Guild coin and floor sketches into your hand."
            ),
            story_flag: format!("helped_npc_floor_{floor}"),
            deed_summary: format!(
                "Shared supplies with {npc_name} on Floor {floor} ({}).",
                theme.title
            ),
            cost_item: Some("herb_draught".to_string()),
            reward_item: None,
            reward_gold: Some(20),
            join_as_ally: false,
        },
        GeneratedStoryChoice {
            id: format!("press_mystery_f{floor}"),
            label: format!("Ask {npc_name} about the Labyrinth's shifting seals"),
            response_line: format!(
                "{npc_name} lowers their voice: \"Every Guardian down here carries a fragment of the old key. Watch {}—and remember: {}\"",
                theme.guardian, resolved_tactics.counterplay_hint
            ),
            story_flag: format!("investigated_seal_floor_{floor}"),
            deed_summary: format!(
                "Investigated the Shifting Seal clue with {npc_name} on Floor {floor}."
            ),
            cost_item: None,
            reward_item: None,
            reward_gold: None,
            join_as_ally: false,
        },
    ];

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
                archetype: "skirmisher".to_string(),
                weakness: theme.primary_weakness.to_string(),
                resistance: Some(theme.primary_resistance.to_string()),
            },
            GeneratedMonsterFlavor {
                name: theme.brute.to_string(),
                inspect_text: format!("A hulking predator forged by the {}.", theme.biome),
                archetype: "brute".to_string(),
                weakness: theme.secondary_weakness.to_string(),
                resistance: Some("physical".to_string()),
            },
            GeneratedMonsterFlavor {
                name: theme.caster.to_string(),
                inspect_text: format!("An eerie conduit of ambient {} mana.", theme.biome),
                archetype: "caster".to_string(),
                weakness: "arcane".to_string(),
                resistance: Some(theme.primary_resistance.to_string()),
            },
            GeneratedMonsterFlavor {
                name: theme.healer.to_string(),
                inspect_text: format!(
                    "A pale {} acolyte weaving restorative wards over nearby monsters.",
                    theme.biome
                ),
                archetype: "healer".to_string(),
                weakness: theme.primary_weakness.to_string(),
                resistance: Some("arcane".to_string()),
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
            recurring_id,
            name: npc_name,
            inspect_text: npc_inspect,
            greeting: npc_greeting,
            persona_notes: vec![
                format!("A delver camping on Floor {floor} ({}).", theme.title),
                format!(
                    "Knows that creatures here are weak to {} magic.",
                    theme.primary_weakness
                ),
                format!("Tactical warning: {}", resolved_tactics.counterplay_hint),
            ],
            choices: npc_choices,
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
    }
}

fn fallback_room_flavor(
    slot: &SkeletonRoomBrief,
    theme: &FallbackTheme,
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
            theme.spring_name.to_string(),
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

struct FallbackTheme {
    title: &'static str,
    biome: &'static str,
    summary: &'static str,
    skirmisher: &'static str,
    brute: &'static str,
    caster: &'static str,
    healer: &'static str,
    guardian: &'static str,
    relic: &'static str,
    npc_id: &'static str,
    npc_name: &'static str,
    npc_inspect: &'static str,
    npc_greeting: &'static str,
    key_name: &'static str,
    treasure_name: &'static str,
    spring_name: &'static str,
    primary_weakness: &'static str,
    secondary_weakness: &'static str,
    primary_resistance: &'static str,
}

const FALLBACK_THEMES: [FallbackTheme; 6] = [
    FallbackTheme {
        title: "Whispering Moss Catacombs",
        biome: "bioluminescent mossy crypt",
        summary: "Ancient masonry draped in pale emerald moss and drifting spores.",
        skirmisher: "Spore Stalker",
        brute: "Bramble Golem",
        caster: "Lantern Wisp",
        healer: "Spore Mender",
        guardian: "Elder Mossbound Knight",
        relic: "Verdant Crest Charm",
        npc_id: "kaelen",
        npc_name: "Kaelen the Cartographer",
        npc_inspect: "A young Guild scout sketching corridor walls with charcoal.",
        npc_greeting: "Careful down here—these mossy fiends hate fire!",
        key_name: "Verdant Seal Key",
        treasure_name: "Sunforged Shortsword",
        spring_name: "Dewdrop Basin",
        primary_weakness: "fire",
        secondary_weakness: "arcane",
        primary_resistance: "ice",
    },
    FallbackTheme {
        title: "Cinderforge Galleries",
        biome: "volcanic basalt foundry",
        summary: "Cracked obsidian arches glowing above slow rivers of ember.",
        skirmisher: "Ash Imp",
        brute: "Magma Hound",
        caster: "Ember Weaver",
        healer: "Ember Cantor",
        guardian: "Pyrewarden Colossus",
        relic: "Cinderplate Mantle",
        npc_id: "bram",
        npc_name: "Bram the Tinker",
        npc_inspect: "A soot-streaked smith examining cooled dwarven pipes.",
        npc_greeting: "Frost cuts clean through the fireborn down here—keep your MP ready.",
        key_name: "Obsidian Furnace Key",
        treasure_name: "Glacier-Quenched Mail",
        spring_name: "Quenching Cistern",
        primary_weakness: "ice",
        secondary_weakness: "arcane",
        primary_resistance: "fire",
    },
    FallbackTheme {
        title: "Crystal Tide Grotto",
        biome: "subterranean flooded cavern",
        summary: "Knee-deep cerulean pools reflecting giant singing quartz spires.",
        skirmisher: "Reef Lurker",
        brute: "Shellback Crusher",
        caster: "Tidecaller Siren",
        healer: "Pearl Acolyte",
        guardian: "Leviathan Glassback",
        relic: "Tidal Prism Ring",
        npc_id: "nera",
        npc_name: "Nera the Pearl Diver",
        npc_inspect: "A calm delver wringing water from a woven cloak.",
        npc_greeting: "The resonance here amplifies arcane blades. Listen for the spring.",
        key_name: "Quartz Tide Key",
        treasure_name: "Resonant Sapphire Signet",
        spring_name: "Starlit Tidepool",
        primary_weakness: "arcane",
        secondary_weakness: "fire",
        primary_resistance: "ice",
    },
    FallbackTheme {
        title: "Frostspire Ossuary",
        biome: "frozen cathedral ruin",
        summary: "Hoarfrost pillars and shattered stained glass hanging in dead silence.",
        skirmisher: "Rime Wraith",
        brute: "Glacial Sentinel",
        caster: "Snowblind Acolyte",
        healer: "Rime Priestess",
        guardian: "Winter Crown Sovereign",
        relic: "Frostbane Saber",
        npc_id: "mirelle",
        npc_name: "Sister Mirelle",
        npc_inspect: "A lantern-bearing pilgrim warming her gloves over an ember charm.",
        npc_greeting: "Fire melts their armor fast—don't linger in the cold.",
        key_name: "Icicle Reliquary Key",
        treasure_name: "Embersteel Blade",
        spring_name: "Thaw-Light Font",
        primary_weakness: "fire",
        secondary_weakness: "arcane",
        primary_resistance: "ice",
    },
    FallbackTheme {
        title: "Sunken Glass Arboretum",
        biome: "overgrown crystal conservatory",
        summary: "Shattered domes tangled with silver-thorned vines and floating pollen.",
        skirmisher: "Thorn Mantis",
        brute: "Rootbound Behemoth",
        caster: "Prism Dryad",
        healer: "Pollen Weaver",
        guardian: "Orchid Sovereign",
        relic: "Gilded Briar Cuirass",
        npc_id: "orin",
        npc_name: "Orin the Botanist",
        npc_inspect: "A wide-eyed scholar pressing glowing petals into a ledger.",
        npc_greeting: "Flame and arcane steel alike slice through these crystal vines.",
        key_name: "Gilded Conservatory Key",
        treasure_name: "Silverthorn Guard",
        spring_name: "Nectar Fountain",
        primary_weakness: "fire",
        secondary_weakness: "ice",
        primary_resistance: "physical",
    },
    FallbackTheme {
        title: "Starlit Clockwork Vault",
        biome: "astral brass observatory",
        summary: "Ticking bronze astrolabes turning beneath a painted void ceiling.",
        skirmisher: "Pendulum Automaton",
        brute: "Aegis Gearwork",
        caster: "Astral Lens",
        healer: "Chrono Cleric",
        guardian: "Chronos Archon",
        relic: "Astrolabe Pendant",
        npc_id: "vex",
        npc_name: "Vex the Clockmaker",
        npc_inspect: "An eccentric scholar tapping brass gears with a tuning fork.",
        npc_greeting: "Arcane force disrupts their plates—pierce straight through the gears!",
        key_name: "Brass Escapement Key",
        treasure_name: "Starlight Spellblade",
        spring_name: "Aether Wellspring",
        primary_weakness: "arcane",
        secondary_weakness: "ice",
        primary_resistance: "physical",
    },
];
