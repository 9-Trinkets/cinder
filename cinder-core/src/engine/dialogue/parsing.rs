use super::MenuIntentDecision;

pub(super) fn parse_menu_intent_label(label: &str) -> Result<MenuIntentDecision, String> {
    let normalized = normalize_enum_label(label);
    match normalized.as_str() {
        "OPEN" => Ok(MenuIntentDecision {
            should_open: true,
            label: "OPEN".to_string(),
        }),
        "PASS" => Ok(MenuIntentDecision {
            should_open: false,
            label: "PASS".to_string(),
        }),
        _ => Err(format!(
            "menu intent backend returned '{}'; expected OPEN or PASS",
            label.trim()
        )),
    }
}

fn normalize_enum_label(label: &str) -> String {
    label
        .split_whitespace()
        .next()
        .unwrap_or("")
        .trim_end_matches([':', '-', '—'])
        .to_ascii_uppercase()
}

#[cfg(test)]
mod tests {
    use super::parse_menu_intent_label;

    #[test]
    fn parses_annotated_open_menu_intent() {
        let decision = parse_menu_intent_label("OPEN — the player clearly wants a snack")
            .expect("parse annotated OPEN");
        assert!(decision.should_open);
        assert_eq!(decision.label, "OPEN");
    }

    #[test]
    fn parses_explained_pass_menu_intent() {
        let decision =
            parse_menu_intent_label("PASS because this is only small talk").expect("parse PASS");
        assert!(!decision.should_open);
        assert_eq!(decision.label, "PASS");
    }
}
