use super::super::PanelConfigData;
use cinder_core::content::types::{
    ContentPack, ItemDefinition, ItemKind, PanelConfig, PanelDataSource,
};
use cinder_core::engine::state::WorldState;

/// Canonical UI section for an item across inventory and merchant panels.
pub(crate) fn item_group(item: Option<&ItemDefinition>) -> &'static str {
    match item {
        Some(item)
            if item.is_equippable()
                || matches!(
                    item.kind,
                    ItemKind::Weapon | ItemKind::Armor | ItemKind::Trinket
                ) =>
        {
            "equipment"
        }
        Some(item) if item.kind == ItemKind::Potion => "consumables",
        _ => "other",
    }
}

/// Display sort rank for [`item_group`] sections: equipment, consumables, other, ground.
pub(crate) fn item_group_order(group: Option<&str>) -> u8 {
    match group {
        Some("equipment") => 0,
        Some("consumables") => 1,
        Some("other") => 2,
        Some("ground") => 3,
        _ => 4,
    }
}

pub(crate) fn panel_config_data(pc: &PanelConfig) -> PanelConfigData {
    PanelConfigData {
        title: pc.title.clone(),
        prompt: pc.prompt.clone(),
        data_source: pc.data_source.clone(),
        on_select: pc.on_select.clone(),
        layout: pc.layout.clone(),
    }
}

pub(crate) fn contextual_panel_config_data(
    pc: &PanelConfig,
    content: &ContentPack,
    state: &WorldState,
) -> PanelConfigData {
    let mut data = panel_config_data(pc);
    if pc.data_source == PanelDataSource::Shop
        && let Some(merchant) =
            cinder_core::engine::shop::room_merchant(content, state, &state.current_room_id)
    {
        data.title = format!("Trade with {}", merchant.name);
        data.prompt = "Buy or sell goods.".to_string();
    }
    data
}

pub(crate) fn title_case(s: &str) -> String {
    let mut result = String::with_capacity(s.len());
    let mut word = String::new();
    let mut word_index = 0;

    for c in s.chars() {
        if c.is_whitespace() || matches!(c, '-' | '/' | '_') {
            push_title_word(&mut result, &word, word_index);
            if !word.is_empty() {
                word_index += 1;
                word.clear();
            }
            result.push(if c == '_' { ' ' } else { c });
        } else {
            word.push(c);
        }
    }
    push_title_word(&mut result, &word, word_index);
    result
}

fn push_title_word(result: &mut String, word: &str, word_index: usize) {
    if word.is_empty() {
        return;
    }
    let normalized = normalize_apostrophe_suffix(word);
    let lower = normalized.to_lowercase();
    if word_index > 0 && is_minor_title_word(&lower) {
        result.push_str(&lower);
        return;
    }

    let mut capitalized = false;
    for c in normalized.chars() {
        if !capitalized && c.is_alphanumeric() {
            result.extend(c.to_uppercase());
            capitalized = true;
        } else {
            result.push(c);
        }
    }
}

fn normalize_apostrophe_suffix(word: &str) -> String {
    let Some((index, apostrophe)) = word
        .char_indices()
        .rev()
        .find(|(_, c)| matches!(c, '\'' | '’'))
    else {
        return word.to_string();
    };
    let suffix_start = index + apostrophe.len_utf8();
    let suffix = &word[suffix_start..];
    if matches!(
        suffix.to_ascii_lowercase().as_str(),
        "s" | "t" | "re" | "ve" | "ll" | "d" | "m"
    ) {
        format!(
            "{}{}{}",
            &word[..index],
            apostrophe,
            suffix.to_ascii_lowercase()
        )
    } else {
        word.to_string()
    }
}

fn is_minor_title_word(word: &str) -> bool {
    matches!(
        word,
        "a" | "an"
            | "and"
            | "as"
            | "at"
            | "but"
            | "by"
            | "for"
            | "from"
            | "in"
            | "nor"
            | "of"
            | "on"
            | "or"
            | "per"
            | "the"
            | "to"
            | "via"
            | "vs"
    )
}

pub(crate) fn msg(content: &ContentPack, key: &str, fallback: &str) -> String {
    content
        .render_message(key, &[])
        .unwrap_or_else(|| fallback.to_string())
}

pub(crate) fn msg_fmt(
    content: &ContentPack,
    key: &str,
    fallback: &str,
    replacements: &[(&str, &str)],
) -> String {
    content
        .render_message(key, replacements)
        .unwrap_or_else(|| fallback.to_string())
}

#[cfg(test)]
mod tests {
    use super::title_case;

    #[test]
    fn title_case_preserves_possessives_and_lowercases_minor_words() {
        assert_eq!(title_case("wyrm'S crystal fang"), "Wyrm's Crystal Fang");
        assert_eq!(title_case("blade of the north"), "Blade of the North");
    }

    #[test]
    fn title_case_handles_authored_boundaries_without_lowering_acronyms() {
        assert_eq!(title_case("chisel-axe"), "Chisel-Axe");
        assert_eq!(title_case("HP_tonic"), "HP Tonic");
    }
}
