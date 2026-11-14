use super::super::PanelConfigData;
use cinder_core::content::types::ContentPack;
use cinder_core::content::types::PanelConfig;

pub(crate) fn panel_config_data(pc: &PanelConfig) -> PanelConfigData {
    PanelConfigData {
        title: pc.title.clone(),
        prompt: pc.prompt.clone(),
        data_source: pc.data_source.clone(),
        on_select: pc.on_select.clone(),
        layout: pc.layout.clone(),
    }
}

pub(crate) fn title_case(s: &str) -> String {
    let lower = s.trim().to_ascii_lowercase();
    if lower.starts_with("husk-") || lower.starts_with("husk_") || lower.contains("husk") {
        if lower.contains("stalker") {
            return "Slime Stalker Husk".to_string();
        } else if lower.contains("crawler") {
            return "Frost Crawler Husk".to_string();
        } else if lower.contains("burrower") {
            return "Chitin Burrower Husk".to_string();
        } else if lower.contains("hulk") {
            return "Spore Hulk Husk".to_string();
        } else if lower.contains("strider") {
            return "Thorn Strider Husk".to_string();
        } else {
            return "Slime Mite Husk".to_string();
        }
    }

    // If it's a dynamic husk ID like "slime_mite_husk_1", format it nicely as "Slime Mite Husk #1"
    if let Some((prefix, idx_str)) = s.rsplit_once('_') {
        if let Ok(idx) = idx_str.parse::<usize>() {
            let lower_prefix = prefix.to_ascii_lowercase();
            if let Some(archetype) = lower_prefix.strip_suffix("_husk") {
                let base = archetype.replace('_', " ");
                let mut capitalized = String::new();
                for word in base.split_whitespace() {
                    if !capitalized.is_empty() {
                        capitalized.push(' ');
                    }
                    let mut chars = word.chars();
                    if let Some(first) = chars.next() {
                        capitalized.extend(first.to_uppercase());
                        capitalized.extend(chars);
                    }
                }
                return format!("{capitalized} Husk #{idx}");
            }
        }
    }

    let mut result = String::with_capacity(s.len());
    let mut capitalize_next = true;
    for c in s.chars() {
        if c.is_alphanumeric() {
            if capitalize_next {
                for uc in c.to_uppercase() {
                    result.push(uc);
                }
                capitalize_next = false;
            } else {
                result.push(c);
            }
        } else if c == '_' {
            result.push(' ');
            capitalize_next = true;
        } else {
            result.push(c);
            if c != '\'' {
                capitalize_next = true;
            }
        }
    }
    result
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
