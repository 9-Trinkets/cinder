//! Test tier: content-contract
//!
//! Guard: the engine must stay free of pack-specific identity.
//!
//! Cinder's architecture rule is that `cinder-core/src/engine` implements
//! reusable mechanisms. Shipped pack identifiers belong to content and pack
//! smoke tests, not production engine code.

use std::fs;
use std::path::{Path, PathBuf};

const ENGINE_DIR: &str = "src/engine";

fn contains_identifier(line: &str, identifier: &str) -> bool {
    let line = line.to_ascii_lowercase();
    line.match_indices(identifier).any(|(start, _)| {
        let before = line[..start].chars().next_back();
        let end = start + identifier.len();
        let after = line[end..].chars().next();
        let is_boundary = |character: Option<char>| {
            character.is_none_or(|c| !c.is_ascii_alphanumeric() && c != '_' && c != '-')
        };
        is_boundary(before) && is_boundary(after)
    })
}

fn forbidden_matches(path: &Path, source: &str, pack_ids: &[String]) -> Vec<String> {
    let mut violations = Vec::new();
    let production_source = source.split("#[cfg(test)]").next().unwrap_or(source);
    for (line_number, line) in production_source.lines().enumerate() {
        let matched_pack = pack_ids
            .iter()
            .find(|pack_id| contains_identifier(line, pack_id));
        if let Some(pack_id) = matched_pack {
            violations.push(format!(
                "{}:{}: shipped pack identifier '{pack_id}': {}",
                path.display(),
                line_number + 1,
                line.trim()
            ));
        }
        for forbidden_api in ["load_named_pack(", "pack_dir("] {
            if line.contains(forbidden_api) {
                violations.push(format!(
                    "{}:{}: pack-loading API '{forbidden_api}': {}",
                    path.display(),
                    line_number + 1,
                    line.trim()
                ));
            }
        }
    }
    violations
}

fn collect_rs_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).expect("engine dir exists") {
        let entry = entry.expect("readable entry");
        let path = entry.path();
        if path.is_dir() {
            collect_rs_files(&path, out);
        } else if path.extension().is_some_and(|ext| ext == "rs")
            && !path
                .file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.ends_with("_tests.rs") || name == "test_fixtures.rs")
        {
            out.push(path);
        }
    }
}

fn shipped_pack_ids(manifest_dir: &Path) -> Vec<String> {
    let content_dir = manifest_dir
        .parent()
        .expect("cinder-core belongs to the workspace")
        .join("content");
    let mut pack_ids = fs::read_dir(&content_dir)
        .expect("content directory exists")
        .flatten()
        .filter(|entry| entry.path().is_dir())
        .filter_map(|entry| entry.file_name().into_string().ok())
        .collect::<Vec<_>>();
    pack_ids.sort();
    pack_ids
}

#[test]
fn production_engine_sources_are_free_of_shipped_pack_identity() {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let engine_dir = manifest_dir.join(ENGINE_DIR);
    let pack_ids = shipped_pack_ids(&manifest_dir);
    assert!(!pack_ids.is_empty(), "expected at least one shipped pack");
    let mut files = Vec::new();
    collect_rs_files(&engine_dir, &mut files);
    assert!(
        !files.is_empty(),
        "expected to scan engine sources under {}",
        engine_dir.display()
    );

    let mut violations = Vec::new();
    for file in &files {
        let source = fs::read_to_string(file).expect("readable engine source");
        violations.extend(forbidden_matches(file, &source, &pack_ids));
    }

    assert!(
        violations.is_empty(),
        "engine sources contain pack-specific identity:\n{}",
        violations.join("\n")
    );
}
