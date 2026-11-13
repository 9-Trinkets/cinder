mod notes;
mod request;
mod tags;

pub(crate) use notes::{
    build_current_beat_notes, build_setting_notes, current_objective_beat_notes, render_story_text,
    viewer_participant_id,
};
pub(crate) use request::{
    build_grounded_dialogue_request, build_grounded_dialogue_request_for_exchange,
    build_grounded_dialogue_request_for_room, latest_other_person_message, recent_exchange_memory,
};
pub(crate) use tags::{extract_gift_tags, resolve_gift_item_id};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::types::ContentPack;

    #[test]
    fn extracts_gift_tag_at_end_of_speech() {
        let raw =
            "Here, take this flatbread with roasted dates; you'll need it. [GIVE: date-flatbread]";
        let (clean, gifts) = extract_gift_tags(raw);
        assert_eq!(
            clean,
            "Here, take this flatbread with roasted dates; you'll need it."
        );
        assert_eq!(gifts, vec!["date-flatbread"]);
    }

    #[test]
    fn extracts_gift_tag_at_start_of_speech() {
        let raw = "[GIVE: date-flatbread] Here, take this.";
        let (clean, gifts) = extract_gift_tags(raw);
        assert_eq!(clean, "Here, take this.");
        assert_eq!(gifts, vec!["date-flatbread"]);
    }

    #[test]
    fn extracts_gift_tag_in_middle_with_proper_spacing() {
        let raw = "Take this [GIVE: date-flatbread], friend.";
        let (clean, gifts) = extract_gift_tags(raw);
        assert_eq!(clean, "Take this, friend.");
        assert_eq!(gifts, vec!["date-flatbread"]);
    }

    #[test]
    fn extracts_multiple_gift_tags_and_strips_quotes() {
        let raw = "Take both! [GIVE: 'date-flatbread'] [give: \"copper-pipe\"]";
        let (clean, gifts) = extract_gift_tags(raw);
        assert_eq!(clean, "Take both!");
        assert_eq!(gifts, vec!["date-flatbread", "copper-pipe"]);
    }

    #[test]
    fn preserves_non_gift_brackets() {
        let raw = "[smiles warmly] Take this! [GIVE: date-flatbread]";
        let (clean, gifts) = extract_gift_tags(raw);
        assert_eq!(clean, "[smiles warmly] Take this!");
        assert_eq!(gifts, vec!["date-flatbread"]);
    }

    #[test]
    fn provides_fallback_for_empty_speech_with_gift() {
        let raw = "[GIVE: date-flatbread]";
        let (clean, gifts) = extract_gift_tags(raw);
        assert_eq!(clean, "Here, take this.");
        assert_eq!(gifts, vec!["date-flatbread"]);
    }

    /// Builds a pack holding two items that share the label "leaf spear", so
    /// name resolution can only pick correctly by consulting the giver.
    fn colliding_spear_pack() -> ContentPack {
        let mut pack = crate::engine::test_fixtures::minimal_test_pack();
        for id in ["spear-a", "spear-b"] {
            pack.items.push(crate::content::types::ItemDefinition {
                id: id.to_string(),
                label: "leaf spear".to_string(),
                description: "A leaf-shaped spear.".to_string(),
                ..crate::content::types::ItemDefinition::default()
            });
        }
        crate::engine::test_fixtures::rebuild_test_pack_indexes(&mut pack);
        pack
    }

    #[test]
    fn gift_resolution_skips_an_equipped_item_that_shares_a_name() {
        let pack = colliding_spear_pack();
        let mut state = crate::engine::state::WorldState::new(&pack);
        // The giver holds spear-b but has spear-a equipped, so a name-only
        // lookup would hand over the equipped weapon.
        state.actor_add_item("gifter", "spear-b");
        state
            .inventory
            .actor_equipment
            .entry("gifter".to_string())
            .or_default()
            .insert("weapon".to_string(), "spear-a".to_string());

        assert_eq!(
            resolve_gift_item_id(&pack, &state, "gifter", "leaf spear"),
            Some("spear-b".to_string()),
            "a gift by name must resolve to the held item, not the equipped one"
        );
    }

    #[test]
    fn gift_resolution_prefers_an_exact_id_over_a_shared_label() {
        let pack = colliding_spear_pack();
        let mut state = crate::engine::state::WorldState::new(&pack);
        state.actor_add_item("gifter", "spear-a");
        state.actor_add_item("gifter", "spear-b");

        assert_eq!(
            resolve_gift_item_id(&pack, &state, "gifter", "spear-a"),
            Some("spear-a".to_string()),
            "an exact id names one item and must win over the shared label"
        );
    }

    #[test]
    fn gift_resolution_returns_none_when_the_giver_holds_no_match() {
        let pack = colliding_spear_pack();
        let state = crate::engine::state::WorldState::new(&pack);

        assert_eq!(
            resolve_gift_item_id(&pack, &state, "gifter", "leaf spear"),
            None,
            "a name the giver does not hold must not resolve to a phantom transfer"
        );
    }

    #[test]
    fn leaves_plain_dialogue_untouched() {
        let raw = "I have nothing for you, wanderer.";
        let (clean, gifts) = extract_gift_tags(raw);
        assert_eq!(clean, "I have nothing for you, wanderer.");
        assert!(gifts.is_empty());
    }

    #[test]
    fn strips_outer_corner_bracket_quotes() {
        let raw = "「嗯，謝謝你......（輕輕喝了一口）有時候真的覺得背負著什麼。」";
        let (clean, gifts) = extract_gift_tags(raw);
        assert_eq!(
            clean,
            "嗯，謝謝你......（輕輕喝了一口）有時候真的覺得背負著什麼。"
        );
        assert!(gifts.is_empty());
    }

    #[test]
    fn strips_outer_double_quotes_and_curly_quotes() {
        let raw1 = "\"I think we should talk about this later.\"";
        let (clean1, _) = extract_gift_tags(raw1);
        assert_eq!(clean1, "I think we should talk about this later.");

        let raw2 = "“We are all looking for something.”";
        let (clean2, _) = extract_gift_tags(raw2);
        assert_eq!(clean2, "We are all looking for something.");
    }

    #[test]
    fn preserves_multiple_quoted_spans_in_one_sentence() {
        let raw = "「你好」然後「再見」";
        let (clean, _) = extract_gift_tags(raw);
        assert_eq!(clean, "「你好」然後「再見」");
    }

    #[test]
    fn strips_outer_quotes_with_embedded_gift_tags() {
        let raw = "「[give: hot-tea] 請喝杯熱茶吧。」";
        let (clean, gifts) = extract_gift_tags(raw);
        assert_eq!(clean, "請喝杯熱茶吧。");
        assert_eq!(gifts, vec!["hot-tea"]);
    }
}
