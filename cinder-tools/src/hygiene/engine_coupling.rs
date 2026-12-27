use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use proc_macro2::Span;
use syn::visit::{self, Visit};
use syn::{Attribute, Expr, ExprCall, ExprLit, ExprMethodCall, ItemFn, ItemMod, Lit};

const ENGINE_ROOT: &str = "cinder-core/src/engine";
const CONTENT_ROOT: &str = "content";
const LOOKUP_METHODS: &[&str] = &["actor", "actor_has_skill", "item", "room", "skill"];
const PACK_LOADING_FUNCTIONS: &[&str] = &["load_named_pack", "pack_dir"];
const RETIRED_ACTOR_ROLE_TAGS: &[&str] = &[
    "boss", "civilian", "enemy", "guild", "guardian", "healer", "hub", "hunter", "merchant",
    "monster", "offering", "siege",
];

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct EngineCouplingWarning {
    pub path: PathBuf,
    pub line: usize,
    pub reason: String,
}

pub fn check_engine_content_coupling(root: &Path) -> Vec<EngineCouplingWarning> {
    let pack_ids = directory_names(&root.join(CONTENT_ROOT));
    let item_ids = authored_item_ids(&root.join(CONTENT_ROOT));
    let engine_root = root.join(ENGINE_ROOT);
    let mut files = Vec::new();
    collect_engine_files(&engine_root, &mut files);
    let mut warnings = BTreeSet::new();

    for file in files {
        let Ok(source) = fs::read_to_string(&file) else {
            continue;
        };
        let Ok(parsed) = syn::parse_file(&source) else {
            continue;
        };
        let relative = file.strip_prefix(root).unwrap_or(&file).to_path_buf();
        let mut scanner = CouplingScanner {
            path: relative,
            pack_ids: &pack_ids,
            item_ids: &item_ids,
            warnings: &mut warnings,
        };
        scanner.visit_file(&parsed);
    }

    warnings.into_iter().collect()
}

struct CouplingScanner<'a> {
    path: PathBuf,
    pack_ids: &'a BTreeSet<String>,
    item_ids: &'a BTreeSet<String>,
    warnings: &'a mut BTreeSet<EngineCouplingWarning>,
}

impl CouplingScanner<'_> {
    fn push(&mut self, span: Span, reason: impl Into<String>) {
        self.warnings.insert(EngineCouplingWarning {
            path: self.path.clone(),
            line: span.start().line,
            reason: reason.into(),
        });
    }

    fn check_literal(&mut self, literal: &syn::LitStr) {
        let value = literal.value();
        if self.pack_ids.contains(&value) {
            self.push(
                literal.span(),
                format!("production engine embeds shipped pack id '{value}'"),
            );
        }
        if self.item_ids.contains(&value) {
            self.push(
                literal.span(),
                format!("production engine embeds authored item id '{value}'"),
            );
        }
    }
}

impl<'ast> Visit<'ast> for CouplingScanner<'_> {
    fn visit_item_mod(&mut self, module: &'ast ItemMod) {
        if !is_cfg_test(&module.attrs) {
            visit::visit_item_mod(self, module);
        }
    }

    fn visit_item_fn(&mut self, function: &'ast ItemFn) {
        if !is_test_function(&function.attrs) {
            visit::visit_item_fn(self, function);
        }
    }

    fn visit_expr_lit(&mut self, expression: &'ast ExprLit) {
        if let Lit::Str(literal) = &expression.lit {
            self.check_literal(literal);
        }
        visit::visit_expr_lit(self, expression);
    }

    fn visit_expr_method_call(&mut self, call: &'ast ExprMethodCall) {
        let method = call.method.to_string();
        if LOOKUP_METHODS.contains(&method.as_str())
            && let Some(literal) = call.args.iter().find_map(string_literal)
        {
            self.push(
                literal.span(),
                format!(
                    "production engine calls semantic lookup '{method}' with literal id '{}'",
                    literal.value()
                ),
            );
        }
        if method == "any"
            && is_tags_iterator(call.receiver.as_ref())
            && let Some(literal) = call.args.iter().find_map(retired_actor_role_literal)
        {
            self.push(
                literal.span(),
                format!(
                    "production engine branches on retired semantic actor tag '{}'; use ActorCapability",
                    literal.value()
                ),
            );
        }
        visit::visit_expr_method_call(self, call);
    }

    fn visit_expr_call(&mut self, call: &'ast ExprCall) {
        if let Expr::Path(path) = call.func.as_ref()
            && let Some(function) = path.path.segments.last()
            && PACK_LOADING_FUNCTIONS.contains(&function.ident.to_string().as_str())
        {
            self.push(
                function.ident.span(),
                format!(
                    "production engine calls pack-loading API '{}'",
                    function.ident
                ),
            );
        }
        visit::visit_expr_call(self, call);
    }
}

fn string_literal(expression: &Expr) -> Option<&syn::LitStr> {
    let Expr::Lit(expression) = expression else {
        return None;
    };
    let Lit::Str(literal) = &expression.lit else {
        return None;
    };
    Some(literal)
}

fn is_tags_iterator(expression: &Expr) -> bool {
    let Expr::MethodCall(iteration) = expression else {
        return false;
    };
    if iteration.method != "iter" {
        return false;
    }
    let Expr::Field(field) = iteration.receiver.as_ref() else {
        return false;
    };
    matches!(&field.member, syn::Member::Named(member) if member == "tags")
}

fn retired_actor_role_literal(expression: &Expr) -> Option<&syn::LitStr> {
    match expression {
        Expr::Closure(closure) => retired_actor_role_literal(closure.body.as_ref()),
        Expr::Binary(binary) => retired_actor_role_literal(binary.left.as_ref())
            .or_else(|| retired_actor_role_literal(binary.right.as_ref())),
        Expr::Lit(expression) => match &expression.lit {
            Lit::Str(literal) if RETIRED_ACTOR_ROLE_TAGS.contains(&literal.value().as_str()) => {
                Some(literal)
            }
            _ => None,
        },
        Expr::Group(group) => retired_actor_role_literal(group.expr.as_ref()),
        Expr::Paren(paren) => retired_actor_role_literal(paren.expr.as_ref()),
        Expr::Reference(reference) => retired_actor_role_literal(reference.expr.as_ref()),
        _ => None,
    }
}

fn is_cfg_test(attrs: &[Attribute]) -> bool {
    attrs.iter().any(|attr| {
        attr.path().is_ident("cfg")
            && quote::ToTokens::to_token_stream(&attr.meta)
                .to_string()
                .contains("test")
    })
}

fn is_test_function(attrs: &[Attribute]) -> bool {
    attrs.iter().any(|attr| {
        attr.path().segments.last().is_some_and(|segment| {
            matches!(segment.ident.to_string().as_str(), "test" | "tokio_test")
        })
    })
}

fn directory_names(path: &Path) -> BTreeSet<String> {
    fs::read_dir(path)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| entry.path().is_dir())
        .filter_map(|entry| entry.file_name().into_string().ok())
        .collect()
}

fn authored_item_ids(content_root: &Path) -> BTreeSet<String> {
    let mut ids = BTreeSet::new();
    let Ok(packs) = fs::read_dir(content_root) else {
        return ids;
    };
    for pack in packs.flatten().filter(|entry| entry.path().is_dir()) {
        let path = pack.path().join("items.json");
        let Ok(source) = fs::read_to_string(path) else {
            continue;
        };
        let Ok(serde_json::Value::Array(items)) = serde_json::from_str(&source) else {
            continue;
        };
        ids.extend(items.iter().filter_map(|item| {
            item.get("id")
                .and_then(serde_json::Value::as_str)
                .map(str::to_string)
        }));
    }
    ids
}

fn collect_engine_files(current: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(current) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_engine_files(&path, out);
        } else if path.extension().and_then(|extension| extension.to_str()) == Some("rs")
            && !path
                .file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.ends_with("_tests.rs") || name == "test_fixtures.rs")
        {
            out.push(path);
        }
    }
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
        std::env::temp_dir().join(format!("cinder-engine-coupling-{nonce}"))
    }

    fn write(root: &Path, relative: &str, source: &str) {
        let path = root.join(relative);
        fs::create_dir_all(path.parent().expect("fixture parent")).expect("create fixture dirs");
        fs::write(path, source).expect("write fixture");
    }

    #[test]
    fn reports_authored_ids_and_literal_semantic_lookups_but_skips_tests() {
        let root = fixture_root();
        write(
            &root,
            "content/lyra/items.json",
            r#"[{"id":"mana_crystal"}]"#,
        );
        write(
            &root,
            "cinder-core/src/engine/runtime.rs",
            r#"
fn coupled(content: &ContentPack) {
    let _ = content.skill("strike");
    let _ = "mana_crystal";
    let _ = "lyra";
}
#[cfg(test)]
mod tests {
    #[test]
    fn literals_are_allowed() {
        let _ = "mana_crystal";
    }
}
"#,
        );

        let warnings = check_engine_content_coupling(&root);

        fs::remove_dir_all(&root).expect("remove fixture");
        assert_eq!(warnings.len(), 3, "{warnings:#?}");
    }

    #[test]
    fn accepts_content_resolved_through_authored_configuration() {
        let root = fixture_root();
        write(
            &root,
            "content/lyra/items.json",
            r#"[{"id":"mana_crystal"}]"#,
        );
        write(
            &root,
            "cinder-core/src/engine/runtime.rs",
            "fn generic(content: &ContentPack, item_id: &str) { let _ = content.item(item_id); }",
        );

        let warnings = check_engine_content_coupling(&root);

        fs::remove_dir_all(&root).expect("remove fixture");
        assert!(warnings.is_empty(), "{warnings:#?}");
    }

    #[test]
    fn reports_retired_semantic_actor_tag_branches() {
        let root = fixture_root();
        write(&root, "content/lyra/items.json", "[]");
        write(
            &root,
            "cinder-core/src/engine/runtime.rs",
            r#"
fn coupled(actor: &ActorDefinition) -> bool {
    actor.tags.iter().any(|tag| tag == "boss" || tag == "guardian")
}
"#,
        );

        let warnings = check_engine_content_coupling(&root);

        fs::remove_dir_all(&root).expect("remove fixture");
        assert_eq!(warnings.len(), 1, "{warnings:#?}");
        assert!(warnings[0].reason.contains("ActorCapability"));
    }
}
