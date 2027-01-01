use super::*;
use crate::engine::test_fixtures::minimal_test_pack;
use serde_json::{Value, json};

fn example_draft() -> Value {
    let pack = minimal_test_pack();
    let prompt = build_prompt(&CampaignRequest::new(&pack, 1, "Guild".into()));
    let schema = prompt
        .lines()
        .find(|line| line.starts_with(r#"{"title":"#))
        .unwrap();
    let mut draft: Value =
        serde_json::from_str(schema).expect("prompt includes valid example JSON");
    draft["cast"] = json!(["Saela", "Ilven", "Raeth"].map(|name| json!({
        "name": name, "role": "delver", "goal": "Find the gate", "connection": "Works for the Guild"
    })));
    draft["arcs"] = json!(
        ["Silent trader", "Old oath", "Buried gate"].map(|title| json!({
            "title": title, "premise": "A chartered expedition is missing."
        }))
    );
    draft
}

#[test]
fn campaign_seed_varies_names_without_reusing_one_sound_across_the_cast() {
    fn naming_block(seed: u64) -> String {
        let request = CampaignRequest::new(&minimal_test_pack(), seed, "Guild".into());
        let prompt = build_prompt(&request);
        prompt
            .lines()
            .filter(|line| line.contains("Opening sound"))
            .collect::<Vec<_>>()
            .join("\n")
    }

    let first = naming_block(42);
    assert_eq!(first, naming_block(42));
    let openings: BTreeSet<_> = first
        .lines()
        .map(|line| {
            line.split_once("Opening sound ")
                .unwrap()
                .1
                .split_once(';')
                .unwrap()
                .0
        })
        .collect();
    assert_eq!(openings.len(), 3);
    let briefs: BTreeSet<_> = (0..16).map(naming_block).collect();
    assert!(briefs.len() >= 12);
}

#[test]
fn the_prompt_shape_passes_lore_validation_without_extra_entries() {
    let mut draft = example_draft();
    draft["lore"]["dungeon_secret"] = json!({
        "statement": "The gate protects a reservoir.",
        "topics": ["gate"],
        "visibility": "public",
    });
    let charter = parse_draft(&draft.to_string()).unwrap();
    charter.validate(&minimal_test_pack()).unwrap();
    let chronicle = charter.seed_chronicle();
    assert!(chronicle.facts.iter().any(|fact| {
        fact.statement == "The gate protects a reservoir."
            && fact.visibility == WorldFactVisibility::GmOnly
    }));
}

#[test]
fn an_incomplete_draft_reports_the_missing_section() {
    let mut draft = example_draft();
    draft["lore"].as_object_mut().unwrap().remove("deity");
    assert!(
        parse_draft(&draft.to_string())
            .unwrap_err()
            .contains("missing field `deity`")
    );
}

#[test]
fn campaign_looks_to_the_engine_for_identity_even_if_the_designer_invents_ids() {
    let mut draft = example_draft();
    for entries in ["cast", "arcs"] {
        for entry in draft[entries].as_array_mut().unwrap() {
            entry["id"] = json!("a duplicate INVALID id");
        }
    }
    let charter = parse_draft(&draft.to_string()).unwrap();
    charter.validate(&minimal_test_pack()).unwrap();
    assert_eq!(
        charter
            .cast
            .iter()
            .map(CampaignCharacter::actor_id)
            .collect::<Vec<_>>(),
        [
            "npc_campaign_cast_1",
            "npc_campaign_cast_2",
            "npc_campaign_cast_3"
        ]
    );
    assert_eq!(charter.arcs[1].id, "arc_faction");
}

#[test]
fn cast_validation_reports_the_slot_and_field_that_need_fixing() {
    let pack = minimal_test_pack();
    let mut draft = example_draft();
    draft["cast"][1]["name"] = json!("  sAeLa  ");
    let charter = parse_draft(&draft.to_string()).unwrap();
    assert_eq!(
        charter.validate(&pack).unwrap_err(),
        "campaign character 2 uses a duplicate or reserved name: \"sAeLa\""
    );

    draft["cast"][1]["name"] = json!("Ilven");
    draft["cast"][1]["connection"] = json!(" ");
    let charter = parse_draft(&draft.to_string()).unwrap();
    assert_eq!(
        charter.validate(&pack).unwrap_err(),
        "campaign character 2 connection must be nonempty and at most 250 characters"
    );
}

#[test]
fn cast_role_validation_distinguishes_blank_and_oversized_roles() {
    let pack = minimal_test_pack();
    let mut draft = example_draft();
    for (role, expected) in [
        (" \t ".into(), "campaign character 3 role is blank".into()),
        (
            "風".repeat(MAX_CAST_ROLE_CHARS + 1),
            format!(
                "campaign character 3 role is {} characters; maximum is {MAX_CAST_ROLE_CHARS}",
                MAX_CAST_ROLE_CHARS + 1
            ),
        ),
    ] {
        draft["cast"][2]["role"] = json!(role);
        let charter = parse_draft(&draft.to_string()).unwrap();
        assert_eq!(charter.validate(&pack).unwrap_err(), expected);
    }
}

#[test]
fn opening_limits_match_the_prompt_and_fail_with_field_specific_errors() {
    let pack = minimal_test_pack();
    let prompt = build_prompt(&CampaignRequest::new(&pack, 1, "Guild".into()));
    assert!(prompt.contains(&format!("title of at most {MAX_TITLE_CHARS}")));
    assert!(prompt.contains(&format!("{MAX_OPENING_CHARS} characters total")));

    let mut draft = example_draft();
    draft["title"] = json!(" \n ");
    let charter = parse_draft(&draft.to_string()).unwrap();
    assert_eq!(
        charter.validate(&pack).unwrap_err(),
        "campaign title is blank"
    );

    let opening = "風".repeat(MAX_OPENING_CHARS);
    draft["title"] = json!("  The buried gate  ");
    draft["opening"] = json!(format!("\n{opening}\n"));
    let charter = parse_draft(&draft.to_string()).unwrap();
    charter.validate(&pack).unwrap();
    assert_eq!(charter.opening, opening);

    draft["opening"] = json!(format!("{opening}風"));
    let charter = parse_draft(&draft.to_string()).unwrap();
    assert_eq!(
        charter.validate(&pack).unwrap_err(),
        format!(
            "campaign opening is {} characters; maximum is {MAX_OPENING_CHARS}",
            MAX_OPENING_CHARS + 1
        )
    );
}
