use crate::content::types::ContentPack;
use crate::engine::state::WorldState;

const MATCHING_PAIRS: &[(char, char)] = &[
    ('「', '」'),
    ('『', '』'),
    ('“', '”'),
    ('‘', '’'),
    ('«', '»'),
    ('‹', '›'),
];

pub(crate) fn extract_gift_tags(raw: &str) -> (String, Vec<String>) {
    let (clean, gifts) = parse_give_tags(raw);
    let normalized = normalize_punctuation_and_whitespace(&clean);

    let final_text = if normalized.is_empty() && !gifts.is_empty() {
        "Here, take this.".to_string()
    } else {
        strip_outer_quotes(&normalized)
    };

    (final_text, gifts)
}

fn parse_give_tags(raw: &str) -> (String, Vec<String>) {
    let mut gifts = Vec::new();
    let mut clean = String::with_capacity(raw.len());
    let mut cursor = 0;

    while let Some(start_offset) = raw[cursor..].find('[') {
        let open_idx = cursor + start_offset;
        clean.push_str(&raw[cursor..open_idx]);

        if let Some(close_offset) = raw[open_idx..].find(']') {
            let close_idx = open_idx + close_offset;
            let bracketed = raw[open_idx + 1..close_idx].trim();
            if bracketed.len() >= 5 && bracketed[..5].eq_ignore_ascii_case("give:") {
                let item_id = bracketed[5..]
                    .trim()
                    .trim_matches(|c| c == '\'' || c == '\"');
                if !item_id.is_empty() {
                    gifts.push(item_id.to_string());
                }
                cursor = close_idx + 1;
            } else {
                clean.push('[');
                cursor = open_idx + 1;
            }
        } else {
            clean.push_str(&raw[open_idx..]);
            cursor = raw.len();
            break;
        }
    }
    clean.push_str(&raw[cursor..]);
    (clean, gifts)
}

fn normalize_punctuation_and_whitespace(clean: &str) -> String {
    let mut normalized = String::with_capacity(clean.len());
    let mut last_was_space = false;
    for c in clean.chars() {
        if c.is_whitespace() {
            if !last_was_space && !normalized.is_empty() {
                normalized.push(' ');
                last_was_space = true;
            }
        } else {
            if last_was_space
                && (c == '.' || c == ',' || c == '!' || c == '?' || c == ';' || c == ':')
                && normalized.ends_with(' ')
            {
                normalized.pop();
            }
            normalized.push(c);
            last_was_space = false;
        }
    }
    if normalized.ends_with(' ') {
        normalized.pop();
    }
    normalized
}

pub(crate) fn strip_outer_quotes(text: &str) -> String {
    let mut current = text.trim();
    for _ in 0..3 {
        let trimmed = current.trim();
        let stripped = strip_single_outer_quote(trimmed);
        if stripped == trimmed {
            break;
        }
        current = stripped;
    }
    current.to_string()
}

fn strip_single_outer_quote(s: &str) -> &str {
    let trimmed = s.trim();
    if trimmed.chars().count() < 2 {
        return trimmed;
    }

    if let Some(inner) = strip_matching_pair(trimmed) {
        return inner;
    }

    if let Some(inner) = strip_symmetric_quote(trimmed) {
        return inner;
    }

    trimmed
}

fn strip_matching_pair(trimmed: &str) -> Option<&str> {
    for &(open, close) in MATCHING_PAIRS {
        if !trimmed.starts_with(open) || !trimmed.ends_with(close) {
            continue;
        }

        let mut depth = 0;
        let mut closed_early = false;
        let chars: Vec<char> = trimmed.chars().collect();
        for (i, &c) in chars.iter().enumerate() {
            if c == open {
                depth += 1;
            } else if c == close {
                depth -= 1;
                if depth == 0 && i < chars.len() - 1 {
                    closed_early = true;
                    break;
                }
            }
        }
        if !closed_early && depth == 0 {
            let inner = &trimmed[open.len_utf8()..trimmed.len() - close.len_utf8()];
            return Some(inner.trim());
        }
    }
    None
}

fn strip_symmetric_quote(trimmed: &str) -> Option<&str> {
    for &quote in &['"', '\''] {
        if trimmed.starts_with(quote) && trimmed.ends_with(quote) {
            let count = trimmed.chars().filter(|&c| c == quote).count();
            if count == 2 {
                let inner = &trimmed[quote.len_utf8()..trimmed.len() - quote.len_utf8()];
                return Some(inner.trim());
            }
        }
    }
    None
}

/// Resolves a `[GIVE: ...]` tag to an item the giver can actually hand over.
///
/// Only items in the giver's inventory qualify. Equipped items are excluded:
/// with several items sharing a name (two "leaf spear"s, say), matching on
/// content order alone would hand over the equipped one, which either fails
/// silently or strips the giver's gear. Returns `None` when the giver holds
/// nothing by that name, so no phantom transfer is emitted.
pub(crate) fn resolve_gift_item_id(
    content: &ContentPack,
    state: &WorldState,
    giver_id: &str,
    raw_id: &str,
) -> Option<String> {
    let raw = raw_id.trim();
    let with_dashes = raw.replace(' ', "-");
    let with_spaces = raw.replace('-', " ");
    let held = |item_id: &str| {
        if content.is_player_actor(giver_id) {
            state.has_item(item_id)
        } else {
            state.actor_has_item(giver_id, item_id)
        }
    };
    // An exact id names one item, so it wins over any label match.
    let by_id = content.items.iter().find(|item| {
        held(&item.id)
            && (item.id.eq_ignore_ascii_case(raw) || item.id.eq_ignore_ascii_case(&with_dashes))
    });
    by_id
        .or_else(|| {
            content.items.iter().find(|item| {
                held(&item.id)
                    && (item.label.eq_ignore_ascii_case(raw)
                        || item.label.eq_ignore_ascii_case(&with_spaces))
            })
        })
        .map(|item| item.id.clone())
}
