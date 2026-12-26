//! Shared utterance normalization for spoken dialogue, channel comms, and notes.

const MATCHING_QUOTE_PAIRS: &[(char, char)] = &[
    ('「', '」'),
    ('『', '』'),
    ('“', '”'),
    ('‘', '’'),
    ('«', '»'),
    ('‹', '›'),
];

/// Strips up to three layers of balanced outer quotation marks (`"..."`, `'...'`,
/// `“...”`, `「...」`, `『...』`, etc.) while preserving interior contractions
/// such as `'I'm here.'` and multi-span quotes such as `「你好」然後「再見」`.
pub fn strip_outer_quotes(text: &str) -> String {
    let mut current = text.trim();
    for _ in 0..3 {
        let stripped = strip_single_outer_quote(current);
        if stripped == current {
            break;
        }
        current = stripped;
    }
    current.to_string()
}

/// Normalizes spoken/channel/note utterance text so the engine never ships
/// double speaker prefixes or stray outer quotation marks:
/// 1. Strips outer quotes
/// 2. Strips an accidental leading `"{speaker}:"` or `"{speaker}："` prefix
/// 3. Strips any outer quotes exposed after removing the speaker prefix
pub fn normalize_utterance(text: &str, speaker: Option<&str>) -> String {
    let mut cleaned = strip_outer_quotes(text);
    if let Some(name) = speaker.map(str::trim).filter(|s| !s.is_empty())
        && let Some(rest) = strip_leading_speaker_prefix(&cleaned, name)
    {
        cleaned = strip_outer_quotes(rest);
    }
    cleaned
}

fn strip_leading_speaker_prefix<'a>(text: &'a str, speaker: &str) -> Option<&'a str> {
    let trimmed = text.trim();
    let lower_text = trimmed.to_lowercase();
    let lower_speaker = speaker.to_lowercase();
    if !lower_text.starts_with(&lower_speaker) {
        return None;
    }
    let byte_len: usize = trimmed
        .chars()
        .take(speaker.chars().count())
        .map(char::len_utf8)
        .sum();
    let after = trimmed.get(byte_len..)?.trim_start();
    after
        .strip_prefix(':')
        .or_else(|| after.strip_prefix('：'))
        .map(str::trim)
}

fn strip_single_outer_quote(s: &str) -> &str {
    let trimmed = s.trim();
    if trimmed.chars().count() < 2 {
        return trimmed;
    }
    if let Some(inner) = strip_matching_quote_pair(trimmed) {
        return inner;
    }
    if let Some(inner) = strip_symmetric_quote(trimmed) {
        return inner;
    }
    trimmed
}

fn strip_matching_quote_pair(trimmed: &str) -> Option<&str> {
    for &(open, close) in MATCHING_QUOTE_PAIRS {
        if !trimmed.starts_with(open) || !trimmed.ends_with(close) {
            continue;
        }
        let mut depth = 0usize;
        let mut closed_early = false;
        let chars: Vec<char> = trimmed.chars().collect();
        for (i, &c) in chars.iter().enumerate() {
            if c == open {
                depth += 1;
            } else if c == close {
                depth = depth.saturating_sub(1);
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
        if !trimmed.starts_with(quote) || !trimmed.ends_with(quote) {
            continue;
        }
        let inner = &trimmed[quote.len_utf8()..trimmed.len() - quote.len_utf8()];
        let chars: Vec<char> = inner.chars().collect();
        let has_interior_delimiter = chars.iter().enumerate().any(|(i, &c)| {
            if c != quote {
                return false;
            }
            if quote == '\'' {
                let prev_alpha = i > 0 && chars[i - 1].is_alphabetic();
                let next_alpha = i + 1 < chars.len() && chars[i + 1].is_alphabetic();
                !(prev_alpha && next_alpha)
            } else {
                true
            }
        });
        if !has_interior_delimiter {
            return Some(inner.trim());
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_outer_quotes_with_contractions() {
        assert_eq!(strip_outer_quotes("'I'm right here.'"), "I'm right here.");
        assert_eq!(
            strip_outer_quotes("\"I think we should talk about this later.\""),
            "I think we should talk about this later."
        );
        assert_eq!(
            strip_outer_quotes("“We are all looking for something.”"),
            "We are all looking for something."
        );
        assert_eq!(
            strip_outer_quotes("「別擔心，我在這裡。」"),
            "別擔心，我在這裡。"
        );
        assert_eq!(
            strip_outer_quotes("「你好」然後「再見」"),
            "「你好」然後「再見」"
        );
    }

    #[test]
    fn normalizes_utterance_prefix_and_nested_quotes() {
        assert_eq!(
            normalize_utterance("Handler: \"Keep moving.\"", Some("Handler")),
            "Keep moving."
        );
        assert_eq!(
            normalize_utterance("引導者：「往前走。」", Some("引導者")),
            "往前走。"
        );
    }
}
