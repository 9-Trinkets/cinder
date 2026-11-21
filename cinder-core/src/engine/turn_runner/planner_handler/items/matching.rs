use crate::content::types::{ContentPack, ItemDefinition};
use std::collections::BTreeSet;

pub(crate) fn matching_items<'a>(
    content: &'a ContentPack,
    target: &str,
) -> Vec<&'a ItemDefinition> {
    let target_trimmed = target.trim();
    if target_trimmed.is_empty() {
        return Vec::new();
    }

    // Direct lookup by item ID or normalized dynamic ID first
    if let Some(item) = content.item(target_trimmed) {
        return vec![item];
    }
    let target_lower = target_trimmed.to_ascii_lowercase();
    if let Some(item) = content.item(&target_lower) {
        return vec![item];
    }

    let exact = content
        .all_items()
        .into_iter()
        .filter(|item| {
            item.id.eq_ignore_ascii_case(target_trimmed)
                || item.label.eq_ignore_ascii_case(target_trimmed)
                || item
                    .aliases
                    .iter()
                    .any(|alias| alias.eq_ignore_ascii_case(target_trimmed))
        })
        .collect::<Vec<_>>();
    if !exact.is_empty() {
        return exact;
    }
    let target_tokens = reference_tokens(target_trimmed);
    if target_tokens.is_empty() {
        return Vec::new();
    }
    content
        .all_items()
        .into_iter()
        .filter(|item| {
            let mut item_tokens = reference_tokens(&item.id);
            item_tokens.extend(reference_tokens(&item.label));
            for alias in &item.aliases {
                item_tokens.extend(reference_tokens(alias));
            }
            target_tokens
                .iter()
                .all(|target_token| item_tokens.contains(target_token))
        })
        .collect()
}

pub(crate) fn reference_tokens(reference: &str) -> BTreeSet<String> {
    reference
        .split(|character: char| !character.is_ascii_alphanumeric())
        .filter(|token| !token.is_empty())
        .map(str::to_ascii_lowercase)
        .filter(|token| !matches!(token.as_str(), "a" | "an" | "the"))
        .collect()
}

pub(crate) fn item_matches_reference(
    item: &ItemDefinition,
    trimmed: &str,
    candidates: &[&ItemDefinition],
) -> bool {
    item.id.eq_ignore_ascii_case(trimmed)
        || item.label.eq_ignore_ascii_case(trimmed)
        || item.aliases.iter().any(|a| a.eq_ignore_ascii_case(trimmed))
        || item.tags.iter().any(|t| t.eq_ignore_ascii_case(trimmed))
        || candidates.iter().any(|cand| {
            cand.id.eq_ignore_ascii_case(&item.id)
                || item.tags.iter().any(|t| t.eq_ignore_ascii_case(&cand.id))
                || item
                    .aliases
                    .iter()
                    .any(|a| a.eq_ignore_ascii_case(&cand.id))
        })
}

pub(crate) fn item_matches_tokens(item: &ItemDefinition, target_tokens: &BTreeSet<String>) -> bool {
    if target_tokens.is_empty() {
        return false;
    }
    let mut item_tokens = reference_tokens(&item.id);
    item_tokens.extend(reference_tokens(&item.label));
    for alias in &item.aliases {
        item_tokens.extend(reference_tokens(alias));
    }
    for tag in &item.tags {
        item_tokens.extend(reference_tokens(tag));
    }
    target_tokens.iter().all(|t| item_tokens.contains(t))
}
