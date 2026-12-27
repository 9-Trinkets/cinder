use crate::content::types::ContentPack;
use crate::engine::state::WorldState;
use std::collections::BTreeSet;

pub(crate) fn collect_canonical_facts(
    content: &ContentPack,
    state: &WorldState,
    message: Option<&str>,
) -> Vec<String> {
    let Some(message) = message.map(str::trim).filter(|message| !message.is_empty()) else {
        return Vec::new();
    };
    let normalized_message = normalize(message);
    let mut facts = BTreeSet::new();

    for item in &content.items {
        let mut terms = std::iter::once(item.id.as_str())
            .chain(std::iter::once(item.label.as_str()))
            .chain(item.aliases.iter().map(String::as_str));
        if terms.any(|term| mentions(&normalized_message, term)) {
            facts.insert(format!("{}: {}", item.label, item.description));
        }
    }

    for room in &content.rooms {
        for feature in &room.features {
            let mut terms = std::iter::once(feature.id.as_str())
                .chain(std::iter::once(feature.label.as_str()))
                .chain(feature.aliases.iter().map(String::as_str));
            if terms.any(|term| mentions(&normalized_message, term)) {
                facts.extend(feature.grounding_facts.iter().cloned());
            }
        }
    }

    for fact in &state.generated_world.chronicle.facts {
        if fact.visibility == crate::engine::dungeon::WorldFactVisibility::Public
            && fact
                .topics
                .iter()
                .any(|topic| mentions(&normalized_message, topic))
        {
            facts.insert(fact.statement.clone());
        }
    }

    facts.into_iter().collect()
}

fn mentions(message: &str, term: &str) -> bool {
    let term = normalize(term);
    !term.is_empty()
        && (contains_phrase(message, &term)
            || (!term.ends_with('s') && contains_phrase(message, &format!("{term}s"))))
}

fn contains_phrase(message: &str, phrase: &str) -> bool {
    message.match_indices(phrase).any(|(start, _)| {
        let end = start + phrase.len();
        let starts_at_boundary = message[..start]
            .chars()
            .next_back()
            .is_none_or(|character| !character.is_alphanumeric());
        let ends_at_boundary = message[end..]
            .chars()
            .next()
            .is_none_or(|character| !character.is_alphanumeric());
        starts_at_boundary && ends_at_boundary
    })
}

fn normalize(text: &str) -> String {
    text.to_ascii_lowercase().replace(['_', '-'], " ")
}
