//! Shipped content pack validation and cross-pack lint checks.

use cinder_core::content::loader::{available_locales, available_packs, content_dir, pack_dir};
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
            let loaded = cinder_core::loader::load_named_pack(&pack_id, Some(&locale.code))
                .unwrap_or_else(|e| {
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
