//! Deterministic offline fallback commission generator rotating across
//! diverse surface patrons and all 5 quest archetypes.

use super::quests_spec::{GeneratedCommissionSpec, QuestHistoryBrief, QuestSiteDraft};

/// Deterministic offline fallback commission targeting `floor_number + 1`,
/// rotating across diverse surface patrons and all 5 archetypes.
pub fn fallback_commission_for_next_floor(
    floor_number: u32,
    floor_title: &str,
    existing_quests: &[QuestHistoryBrief],
) -> Option<GeneratedCommissionSpec> {
    let target_floor = floor_number.saturating_add(1);
    if existing_quests
        .iter()
        .any(|q| q.target_floor == target_floor)
    {
        return None;
    }
    let spec = match target_floor % 5 {
        2 => GeneratedCommissionSpec {
            archetype: "retrieve_memento".to_string(),
            title: format!("The Silver Compass of Floor {target_floor}"),
            patron_name: "Archivist Halen of the Surface Guild".to_string(),
            story: format!(
                "Archivist Halen reviewed old survey logs matching {floor_title} and believes a vanished expedition's silver compass still lies one level deeper on Floor {target_floor}."
            ),
            target_label: "Tarnished Wayfinder Compass".to_string(),
            target_description: "A dented silver compass etched with a Guild scout's initials."
                .to_string(),
            location_label: "Weathered Scout's Satchel".to_string(),
            location_inspect: "A torn canvas satchel wedged beside the masonry.".to_string(),
            discovery_note:
                "Inside the folded flap rests a tarnished silver compass wrapped in oilcloth."
                    .to_string(),
            lore_fact_id: format!("compass_of_floor_{target_floor}"),
            lore_topics: vec![
                "Archivist Halen".to_string(),
                "Wayfinder Compass".to_string(),
            ],
            lore_statement: format!(
                "An earlier Guild expedition reached Floor {target_floor} before losing its silver wayfinder compass in the deep passages."
            ),
            ..Default::default()
        },
        3 => GeneratedCommissionSpec {
            archetype: "investigate_site".to_string(),
            title: format!("Echoes Carved on Floor {target_floor}"),
            patron_name: "Scribe Veyra of the High Archive".to_string(),
            story: format!(
                "Scribe Veyra believes the sigils seen in {floor_title} continue as twin survey tablets on Floor {target_floor}, and needs a delver to study both inscriptions."
            ),
            sites: vec![
                QuestSiteDraft {
                    label: "Cracked Boundary Stele".to_string(),
                    inspect_text: "A basalt pillar scored with deep vertical survey marks."
                        .to_string(),
                    clue: "The stele dates this stratum centuries before the surface city was walled."
                        .to_string(),
                },
                QuestSiteDraft {
                    label: "Sunken Waystone Plinth".to_string(),
                    inspect_text: "A half-buried ring of carved brass and pale stone.".to_string(),
                    clue: "Matching runes confirm the Labyrinth's floors were once linked by deliberate seals."
                        .to_string(),
                },
            ],
            lore_fact_id: format!("survey_tablets_floor_{target_floor}"),
            lore_topics: vec!["Scribe Veyra".to_string(), "Boundary Stele".to_string()],
            lore_statement: format!(
                "Ancient survey tablets on Floor {target_floor} prove the Labyrinth's strata were intentionally sealed centuries before the Guild was founded."
            ),
            ..Default::default()
        },
        4 => GeneratedCommissionSpec {
            archetype: "deliver_parcel".to_string(),
            title: format!("Sealed Dispatch for Floor {target_floor}"),
            patron_name: "Quartermaster Corin of the Lower Ward".to_string(),
            story: format!(
                "Quartermaster Corin urgently needs a wax-sealed replacement cipher lens carried past {floor_title} to Scout Talia, who is mapping Floor {target_floor}."
            ),
            target_label: "Wax-Sealed Cipher Lens".to_string(),
            target_description: "A cushioned brass case stamped with the Quartermaster's seal."
                .to_string(),
            recipient_name: "Scout Talia".to_string(),
            recipient_role_hint: format!("a Guild scout mapping Floor {target_floor}"),
            delivery_note:
                "Scout Talia breaks the wax seal with quiet relief, checking the glass lens against her lantern."
                    .to_string(),
            lore_fact_id: format!("cipher_lens_floor_{target_floor}"),
            lore_topics: vec!["Scout Talia".to_string(), "cipher lens".to_string()],
            lore_statement: format!(
                "Guild scouts use brass cipher lenses on Floor {target_floor} to read hidden mineral veins and shifting passageways."
            ),
            ..Default::default()
        },
        0 => GeneratedCommissionSpec {
            archetype: "avenge_foe".to_string(),
            title: format!("Hunt the Stalker of Floor {target_floor}"),
            patron_name: "Retired Delver Garrick".to_string(),
            story: format!(
                "After hearing reports from {floor_title}, Garrick posted a vendetta against a scarred predator prowling Floor {target_floor} that crippled his old squad."
            ),
            target_label: "Scarred Stalker Crest".to_string(),
            target_description:
                "A notched, bone-hard crest claimed from the predator—unmistakable proof for the Guild Hall."
                    .to_string(),
            quarry_name: "Cinder-Scarred Stalker".to_string(),
            quarry_inspect: format!(
                "A towering, battle-scarred predator with jagged notches along its crest, prowling Floor {target_floor}."
            ),
            lore_fact_id: format!("stalker_of_floor_{target_floor}"),
            lore_topics: vec![
                "Garrick".to_string(),
                "Cinder-Scarred Stalker".to_string(),
            ],
            lore_statement: format!(
                "The Cinder-Scarred Stalker that ambushed Guild scouts on Floor {target_floor} was finally hunted down and proven slain."
            ),
            ..Default::default()
        },
        _ => GeneratedCommissionSpec {
            archetype: "gather_monster_drop".to_string(),
            title: format!("Alchemical Extracts from Floor {target_floor}"),
            patron_name: "Apothecary Vesper".to_string(),
            story: format!(
                "Hearing of unusual beasts past {floor_title}, Apothecary Vesper commissioned volatile essences harvested from creatures on Floor {target_floor}."
            ),
            target_label: format!("Resonant Floor {target_floor} Gland"),
            target_description: format!(
                "A faintly humming reagent gland recovered from creatures dwelling on Floor {target_floor}."
            ),
            required_count: 2,
            lore_fact_id: format!("extracts_of_floor_{target_floor}"),
            lore_topics: vec![
                "Apothecary Vesper".to_string(),
                format!("Floor {target_floor}"),
            ],
            lore_statement: format!(
                "Creatures on Floor {target_floor} carry resonant alchemical glands sought by surface brewers for deep-delve wards."
            ),
            ..Default::default()
        },
    };
    Some(spec)
}
