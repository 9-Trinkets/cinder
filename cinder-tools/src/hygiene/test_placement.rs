use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use syn::{Attribute, Expr, Item, ItemMod, Lit, Meta};

const SRC_ROOTS: &[&str] = &["cinder-core/src", "cinder-srv/src", "cinder-tools/src"];
const TEST_ROOTS: &[&str] = &[
    "cinder-core/tests",
    "cinder-srv/tests",
    "cinder-tools/tests",
];
const TEST_TIER_PREFIX: &str = "//! Test tier:";
const TEST_TIERS: &[&str] = &["integration", "content-contract", "smoke"];

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct TestPlacementWarning {
    pub path: PathBuf,
    pub reason: String,
}

pub fn check_test_placement(root: &Path) -> Vec<TestPlacementWarning> {
    let mut warnings = BTreeSet::new();
    check_source_test_gating(root, &mut warnings);
    check_integration_test_tiers(root, &mut warnings);
    warnings.into_iter().collect()
}

fn check_source_test_gating(root: &Path, warnings: &mut BTreeSet<TestPlacementWarning>) {
    for src_rel in SRC_ROOTS {
        let src_root = root.join(src_rel);
        if !src_root.exists() {
            continue;
        }
        let mut files = Vec::new();
        collect_rust_files(&src_root, &mut files);
        let mut declared_test_files = BTreeSet::new();

        for file in &files {
            let Some(parsed) = parse_file(file) else {
                continue;
            };
            for item in &parsed.items {
                let Item::Mod(module) = item else {
                    continue;
                };
                if module.content.is_some() {
                    check_inline_module(root, file, module, false, warnings);
                    continue;
                }
                let Some(module_file) = resolve_external_module(file, module) else {
                    continue;
                };
                if !file_contains_tests(&module_file) {
                    continue;
                }
                declared_test_files.insert(module_file.clone());
                if !is_test_gated(&module.attrs) {
                    push_warning(
                        root,
                        &module_file,
                        "source test module is not gated by #[cfg(test)]",
                        warnings,
                    );
                }
            }
        }

        for file in files {
            let Some(parsed) = parse_file(&file) else {
                continue;
            };
            let has_top_level_tests = parsed.items.iter().any(item_is_test_function);
            if has_top_level_tests && !declared_test_files.contains(&file) {
                push_warning(
                    root,
                    &file,
                    "source test functions are compiled outside a #[cfg(test)] module",
                    warnings,
                );
            }
        }
    }
}

fn check_integration_test_tiers(root: &Path, warnings: &mut BTreeSet<TestPlacementWarning>) {
    for tests_rel in TEST_ROOTS {
        let tests_root = root.join(tests_rel);
        let Ok(entries) = fs::read_dir(&tests_root) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_file() || path.extension().and_then(|ext| ext.to_str()) != Some("rs") {
                continue;
            }
            let source = fs::read_to_string(&path).unwrap_or_default();
            let tier = source
                .lines()
                .find_map(|line| line.trim().strip_prefix(TEST_TIER_PREFIX).map(str::trim));
            match tier {
                Some(tier) if TEST_TIERS.contains(&tier) => {}
                Some(tier) => push_warning(
                    root,
                    &path,
                    &format!(
                        "unknown test tier '{tier}'; expected {}",
                        TEST_TIERS.join(", ")
                    ),
                    warnings,
                ),
                None => push_warning(
                    root,
                    &path,
                    &format!(
                        "crate-level test entrypoint must declare one of: {}",
                        TEST_TIERS.join(", ")
                    ),
                    warnings,
                ),
            }
        }
    }
}

fn check_inline_module(
    root: &Path,
    file: &Path,
    module: &ItemMod,
    inherited_test_gate: bool,
    warnings: &mut BTreeSet<TestPlacementWarning>,
) {
    let test_gated = inherited_test_gate || is_test_gated(&module.attrs);
    let Some((_, items)) = &module.content else {
        return;
    };
    if items.iter().any(item_is_test_function) && !test_gated {
        push_warning(
            root,
            file,
            &format!(
                "inline test module '{}' is not gated by #[cfg(test)]",
                module.ident
            ),
            warnings,
        );
    }
    for item in items {
        if let Item::Mod(nested) = item {
            check_inline_module(root, file, nested, test_gated, warnings);
        }
    }
}

fn item_is_test_function(item: &Item) -> bool {
    matches!(item, Item::Fn(function) if has_test_attribute(&function.attrs))
}

fn file_contains_tests(path: &Path) -> bool {
    parse_file(path).is_some_and(|parsed| parsed.items.iter().any(item_is_test_function))
}

fn has_test_attribute(attrs: &[Attribute]) -> bool {
    attrs.iter().any(|attr| attr.path().is_ident("test"))
}

fn is_test_gated(attrs: &[Attribute]) -> bool {
    attrs.iter().any(|attr| {
        attr.path().is_ident("cfg")
            && matches!(&attr.meta, Meta::List(list) if list.tokens.to_string() == "test")
    })
}

fn resolve_external_module(current_file: &Path, module: &ItemMod) -> Option<PathBuf> {
    if let Some(path) = module.attrs.iter().find_map(path_attribute) {
        return current_file.parent().map(|parent| parent.join(path));
    }
    let parent = current_file.parent()?;
    let module_base = match current_file.file_name().and_then(|name| name.to_str()) {
        Some("lib.rs" | "main.rs" | "mod.rs") => parent.to_path_buf(),
        _ => parent.join(current_file.file_stem()?),
    };
    let direct = module_base.join(format!("{}.rs", module.ident));
    if direct.exists() {
        Some(direct)
    } else {
        let nested = module_base.join(module.ident.to_string()).join("mod.rs");
        nested.exists().then_some(nested)
    }
}

fn path_attribute(attr: &Attribute) -> Option<String> {
    if !attr.path().is_ident("path") {
        return None;
    }
    let Meta::NameValue(name_value) = &attr.meta else {
        return None;
    };
    let Expr::Lit(expr) = &name_value.value else {
        return None;
    };
    let Lit::Str(path) = &expr.lit else {
        return None;
    };
    Some(path.value())
}

fn parse_file(path: &Path) -> Option<syn::File> {
    fs::read_to_string(path)
        .ok()
        .and_then(|source| syn::parse_file(&source).ok())
}

fn collect_rust_files(current: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(current) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_rust_files(&path, out);
        } else if path.extension().and_then(|ext| ext.to_str()) == Some("rs") {
            out.push(path);
        }
    }
}

fn push_warning(
    root: &Path,
    path: &Path,
    reason: &str,
    warnings: &mut BTreeSet<TestPlacementWarning>,
) {
    warnings.insert(TestPlacementWarning {
        path: path.strip_prefix(root).unwrap_or(path).to_path_buf(),
        reason: reason.to_string(),
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn fixture_root() -> PathBuf {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system clock")
            .as_nanos();
        std::env::temp_dir().join(format!("cinder-test-placement-{nonce}"))
    }

    fn write(root: &Path, relative: &str, source: &str) {
        let path = root.join(relative);
        fs::create_dir_all(path.parent().expect("fixture parent")).expect("create fixture dirs");
        fs::write(path, source).expect("write fixture");
    }

    #[test]
    fn accepts_cfg_gated_source_tests_and_declared_integration_tier() {
        let root = fixture_root();
        write(
            &root,
            "cinder-core/src/lib.rs",
            "#[cfg(test)]\nmod state_tests;\n",
        );
        write(
            &root,
            "cinder-core/src/state_tests.rs",
            "#[test]\nfn private_behavior() {}\n",
        );
        write(
            &root,
            "cinder-core/tests/runtime.rs",
            "//! Test tier: integration\n#[test]\nfn public_behavior() {}\n",
        );

        let warnings = check_test_placement(&root);

        fs::remove_dir_all(&root).expect("remove fixture");
        assert!(warnings.is_empty(), "{warnings:#?}");
    }

    #[test]
    fn reports_ungated_source_tests_and_missing_or_unknown_tiers() {
        let root = fixture_root();
        write(&root, "cinder-core/src/lib.rs", "mod state_tests;\n");
        write(
            &root,
            "cinder-core/src/state_tests.rs",
            "#[test]\nfn private_behavior() {}\n",
        );
        write(
            &root,
            "cinder-core/tests/runtime.rs",
            "#[test]\nfn public_behavior() {}\n",
        );
        write(
            &root,
            "cinder-core/tests/contracts.rs",
            "//! Test tier: unit\n#[test]\nfn contract() {}\n",
        );

        let warnings = check_test_placement(&root);

        fs::remove_dir_all(&root).expect("remove fixture");
        assert_eq!(warnings.len(), 3, "{warnings:#?}");
        assert!(
            warnings
                .iter()
                .any(|warning| warning.reason.contains("not gated"))
        );
        assert!(
            warnings
                .iter()
                .any(|warning| warning.reason.contains("must declare"))
        );
        assert!(
            warnings
                .iter()
                .any(|warning| warning.reason.contains("unknown test tier"))
        );
    }
}
