//! Test tier: content-contract
//!
//! Shipped content pack validation and cross-pack lint checks.
//!
//! Tier 3A of the test suite: validates every shipped pack and locale loads
//! cleanly, boots a runtime, obeys template/localization invariants, and
//! preserves pack-level authoring lints.

use cinder_core::content::loader::{
    available_locales, available_packs, content_dir, load_named_pack, pack_dir,
};
use cinder_core::engine::runtime::CinderRuntime;
use std::collections::BTreeMap;

fn collect_string_values(value: &serde_json::Value, out: &mut Vec<String>) {
    match value {
        serde_json::Value::String(s) => out.push(s.clone()),
        serde_json::Value::Array(arr) => {
            for item in arr {
                collect_string_values(item, out);
            }
        }
        serde_json::Value::Object(map) => {
            for val in map.values() {
                collect_string_values(val, out);
            }
        }
        _ => {}
    }
}

fn find_placeholders_with_spaces(s: &str) -> Vec<String> {
    let mut results = Vec::new();
    let mut chars = s.char_indices().peekable();
    while let Some((i, ch)) = chars.next() {
        if ch != '{' {
            continue;
        }
        let start = i + 1;
        let mut end = start;
        while let Some(&(_, c)) = chars.peek() {
            if c == '}' {
                chars.next();
                break;
            }
            end += 1;
            chars.next();
        }
        let inner = &s[start..end];
        if !inner.is_empty() && inner.contains(' ') {
            results.push(format!("{{{inner}}}"));
        }
    }
    results
}

fn strip_placeholders(s: &str) -> String {
    let mut out = String::new();
    let mut depth = 0u32;
    for c in s.chars() {
        match c {
            '{' => depth += 1,
            '}' => depth = depth.saturating_sub(1),
            _ if depth == 0 => out.push(c),
            _ => {}
        }
    }
    out
}

fn has_english_word(s: &str) -> bool {
    const ALLOWED: &[&str] = &[
        "Enter",
        "Esc",
        "PageUp",
        "PageDown",
        "JSON",
        "rating",
        "review_text",
        "Trinkets",
        "www",
        "com",
        "MP",
        "HP",
        "markdown",
    ];
    let literal = strip_placeholders(s);
    let mut word = String::new();
    let flush = |word: &mut String| -> bool {
        let leak = word.len() >= 3 && !ALLOWED.contains(&word.as_str());
        word.clear();
        leak
    };
    for c in literal.chars() {
        if c.is_ascii_alphabetic() || c == '_' {
            word.push(c);
        } else if flush(&mut word) {
            return true;
        }
    }
    flush(&mut word)
}

fn collect_json_leaks(path: &str, value: &serde_json::Value, leaks: &mut Vec<String>) {
    match value {
        serde_json::Value::String(text) if has_english_word(text) => {
            leaks.push(format!("{path}: {text}"));
        }
        serde_json::Value::Array(items) => {
            for (index, item) in items.iter().enumerate() {
                collect_json_leaks(&format!("{path}/{index}"), item, leaks);
            }
        }
        serde_json::Value::Object(map) => {
            for (key, item) in map {
                if key == "id" {
                    continue;
                }
                collect_json_leaks(&format!("{path}/{key}"), item, leaks);
            }
        }
        _ => {}
    }
}

#[test]
fn all_shipped_packs_load_validate_and_boot_every_locale() {
    let packs = available_packs();
    assert!(
        !packs.is_empty(),
        "expected at least one shipped content pack"
    );

    for pack_id in packs {
        let dir = pack_dir(&pack_id);
        let locales = available_locales(&dir).expect("available locales");
        assert!(!locales.is_empty(), "{pack_id}: no locales discovered");

        for locale in locales {
            let loaded = load_named_pack(&pack_id, Some(&locale.code)).unwrap_or_else(|e| {
                panic!(
                    "pack '{pack_id}' locale '{}' failed to load: {e}",
                    locale.code
                )
            });
            assert!(
                !loaded.rooms.is_empty(),
                "{pack_id}/{}: rooms absent",
                locale.code
            );
            assert!(
                !loaded.actors.is_empty(),
                "{pack_id}/{}: actors absent",
                locale.code
            );

            let runtime = CinderRuntime::new(loaded, false).unwrap_or_else(|e| {
                panic!(
                    "pack '{pack_id}' locale '{}' failed to boot runtime: {e}",
                    locale.code
                )
            });
            let out = runtime.run_turn("look").unwrap_or_else(|e| {
                panic!(
                    "pack '{pack_id}' locale '{}' failed initial look: {e}",
                    locale.code
                )
            });
            assert!(
                !out.lines.is_empty(),
                "{pack_id}/{}: initial look produced no output",
                locale.code
            );
        }
    }
}

#[test]
fn template_placeholders_have_no_spaces() {
    let root = content_dir();
    let mut violations: BTreeMap<String, Vec<String>> = BTreeMap::new();

    for entry in std::fs::read_dir(&root).unwrap().flatten() {
        let locales_dir = entry.path().join("locales");
        if !locales_dir.is_dir() {
            continue;
        }
        for locale_entry in std::fs::read_dir(&locales_dir).unwrap().flatten() {
            let locale_dir = locale_entry.path();
            if !locale_dir.is_dir() {
                continue;
            }
            for json_entry in std::fs::read_dir(&locale_dir).unwrap().flatten() {
                let path = json_entry.path();
                if path.extension().and_then(|e| e.to_str()) != Some("json") {
                    continue;
                }
                let Ok(text) = std::fs::read_to_string(&path) else {
                    continue;
                };
                let Ok(value) = serde_json::from_str::<serde_json::Value>(&text) else {
                    continue;
                };
                let mut strings = Vec::new();
                collect_string_values(&value, &mut strings);
                for s in &strings {
                    let bad = find_placeholders_with_spaces(s);
                    if !bad.is_empty() {
                        let rel = path
                            .strip_prefix(&root)
                            .unwrap_or(&path)
                            .display()
                            .to_string();
                        violations.entry(rel).or_default().extend(bad);
                    }
                }
            }
        }
    }

    assert!(
        violations.is_empty(),
        "Template placeholders contain spaces: {violations:?}"
    );
}

#[test]
fn shipped_bilingual_packs_order_en_first_and_name_zh_tw() {
    for pack_id in ["ella", "isla", "layla"] {
        let locales = available_locales(&pack_dir(pack_id)).expect("locales");
        let codes: Vec<&str> = locales.iter().map(|l| l.code.as_str()).collect();
        assert_eq!(
            codes.first().copied(),
            Some("en"),
            "{pack_id}: en must be first"
        );
        assert!(codes.contains(&"zh-TW"), "{pack_id}: zh-TW missing");

        let zh = load_named_pack(pack_id, Some("zh-TW")).expect("zh-TW loads");
        assert!(
            zh.ui_text.language_name.contains("繁體中文"),
            "{pack_id}: unexpected language_name '{}'",
            zh.ui_text.language_name
        );
    }
}

#[test]
fn layla_zh_tw_has_no_english_leaks_and_keeps_machine_tokens() {
    let pack = load_named_pack("layla", Some("zh-TW")).expect("layla zh-TW loads");
    let mut leaks = Vec::new();

    for (key, message) in &pack.messages {
        if has_english_word(message.text()) {
            leaks.push(format!("message {key}: {}", message.text()));
        }
    }
    let ui_val = serde_json::to_value(&pack.ui_text).expect("ui_text json");
    collect_json_leaks("ui_text", &ui_val, &mut leaks);

    for item in &pack.items {
        for (field, text) in [
            ("label", item.label.as_str()),
            ("description", item.description.as_str()),
            ("look_description", item.look_description.as_str()),
        ] {
            if has_english_word(text) {
                leaks.push(format!("item {} {field}: {text}", item.id));
            }
        }
    }
    for skill in &pack.skills.skills {
        for (field, text) in [
            ("label", skill.label.as_str()),
            ("description", skill.description.as_str()),
        ] {
            if has_english_word(text) {
                leaks.push(format!("skill {} {field}: {text}", skill.id));
            }
        }
    }
    for action in &pack.actions {
        if has_english_word(&action.label) {
            leaks.push(format!("action {} label: {}", action.id, action.label));
        }
    }

    assert!(
        leaks.is_empty(),
        "English leaks in layla zh-TW ({}):\n{leaks:#?}",
        leaks.len()
    );

    let sys = &pack.system_text;
    assert!(sys.dialogue_system_prompt.contains("繁體中文"));
    assert!(sys.menu_intent_system_prompt.contains("OPEN"));
    assert!(sys.menu_intent_system_prompt.contains("PASS"));
}

#[test]
fn layla_only_quest_closing_beats_carry_completion_message() {
    let pack = load_named_pack("layla", Some("en")).expect("layla loads");
    let quest_of = |stage_id: &str| {
        pack.beats
            .stages
            .iter()
            .find(|s| s.id == stage_id)
            .and_then(|s| s.quest_id.clone())
    };

    for stage in &pack.beats.stages {
        let Some(key) = stage.completion_message.as_deref() else {
            continue;
        };
        assert!(
            pack.messages.contains_key(key),
            "{}: completion_message '{key}' is not defined",
            stage.id
        );
        let quest_id = stage
            .quest_id
            .as_deref()
            .unwrap_or_else(|| panic!("{}: completion_message requires quest_id", stage.id));
        for next_id in &stage.next_stage_ids {
            if let Some(next_quest) = quest_of(next_id) {
                assert_ne!(
                    next_quest, quest_id,
                    "{}: successor '{next_id}' is still in quest '{quest_id}'",
                    stage.id
                );
            }
        }
    }
}

#[test]
fn isla_authored_prose_has_no_parentheses() {
    let pack = load_named_pack("isla", Some("en")).expect("isla loads");
    let mut bad = Vec::new();
    let mut check = |origin: &str, text: &str| {
        if text.contains('(') || text.contains(')') {
            bad.push(format!("{origin}: {text}"));
        }
    };
    for actor in &pack.actors {
        for interaction in &actor.interactions {
            for msg in &interaction.lines {
                check(
                    &format!("actor:{}:{}", actor.id, interaction.id),
                    msg.text(),
                );
            }
        }
    }
    for stage in &pack.beats.stages {
        for msg in &stage.narrative_lines {
            check(&format!("beat:{}", stage.id), msg.text());
        }
    }
    for menu in &pack.menus {
        for opt in &menu.options {
            for msg in &opt.narrative_lines {
                check(&format!("menu:{}:{}", menu.id, opt.id), msg.text());
            }
        }
    }
    assert!(bad.is_empty(), "Isla prose contains parentheses:\n{bad:#?}");
}
