use crate::engine::dungeon::{GeneratedCommissionSpec, QuestHistoryBrief, QuestSiteDraft};

pub(super) fn sample_commission_for_next_floor(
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
            patron_name: "Archivist Halen".to_string(),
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
            patron_name: "Scribe Veyra".to_string(),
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
            arc_id: "shifting_seal_archive".to_string(),
            arc_title: "The Shifting Seal".to_string(),
            ..Default::default()
        },
        4 => {
            let prior_seal = existing_quests
                .iter()
                .rev()
                .find(|q| {
                    q.status == "completed" && q.arc_id.as_deref() == Some("shifting_seal_archive")
                })
                .map(|q| q.quest_id.clone())
                .unwrap_or_default();
            let continues_seal = !prior_seal.is_empty();
            GeneratedCommissionSpec {
                archetype: "deliver_parcel".to_string(),
                title: format!("Sealed Dispatch for Floor {target_floor}"),
                patron_name: if continues_seal {
                    "Scribe Veyra".to_string()
                } else {
                    "Quartermaster Corin".to_string()
                },
                story: if continues_seal {
                    format!(
                        "Following the seal inscriptions uncovered earlier, Scout Talia on Floor {target_floor} has a wax-sealed rubbing tube that needs to be picked up and carried back to the Guild Hall."
                    )
                } else {
                    format!(
                        "Scout Talia has been charting {floor_title} and needs a wax-sealed survey dispatch picked up on Floor {target_floor} and carried safely back to the Guild Hall."
                    )
                },
                parcel_label: "Wax-Sealed Survey Dispatch".to_string(),
                parcel_description: "A cushioned brass tube sealed with scout wax.".to_string(),
                recipient_name: "Scout Talia".to_string(),
                recipient_role_hint: format!("a Guild scout mapping Floor {target_floor}"),
                delivery_note:
                    "Scout Talia presses the wax-sealed brass tube into your hands with quiet relief."
                        .to_string(),
                lore_fact_id: format!("cipher_lens_floor_{target_floor}"),
                lore_topics: vec!["Scout Talia".to_string(), "cipher lens".to_string()],
                lore_statement: format!(
                    "Guild scouts use brass cipher lenses on Floor {target_floor} to read hidden seal markings and shifting passageways."
                ),
                arc_id: if continues_seal {
                    "shifting_seal_archive".to_string()
                } else {
                    String::new()
                },
                arc_title: if continues_seal {
                    "The Shifting Seal".to_string()
                } else {
                    String::new()
                },
                follows_quest_id: prior_seal,
                ..Default::default()
            }
        }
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
            patron_name: "Maren".to_string(),
            story: format!(
                "Maren needs volatile essences harvested from creatures roaming Floor {target_floor}."
            ),
            target_label: format!("Resonant Floor {target_floor} Gland"),
            target_description: format!(
                "A faintly humming reagent gland recovered from creatures dwelling on Floor {target_floor}."
            ),
            required_count: 2,
            lore_fact_id: format!("extracts_of_floor_{target_floor}"),
            lore_topics: vec!["Maren".to_string(), format!("Floor {target_floor}")],
            lore_statement: format!(
                "Creatures on Floor {target_floor} carry resonant alchemical glands prized for deep-delve wards."
            ),
            ..Default::default()
        },
    };
    Some(spec)
}
