use std::path::Path;

use crate::hygiene;

pub fn run(limit: usize, complexity: usize) {
    let root = Path::new(".");
    let length_warnings = hygiene::check_file_lengths(root, limit);
    for w in &length_warnings {
        println!(
            "warning: {} has {} lines, exceeding the {}-line soft limit",
            w.path.display(),
            w.lines,
            limit
        );
    }

    let complexity_warnings = hygiene::check_complexity(root, complexity);
    for cw in &complexity_warnings {
        println!(
            "warning: {}:{} '{}' has cyclomatic complexity {}, exceeding the {} limit (max nesting: {})",
            cw.path.display(),
            cw.line,
            cw.fn_name,
            cw.complexity,
            complexity,
            cw.max_nesting
        );
    }

    let test_warnings = hygiene::check_test_placement(root);
    for tw in &test_warnings {
        println!("warning: [{}] {}", tw.path.display(), tw.reason);
    }

    let coupling_warnings = hygiene::check_engine_content_coupling(root);
    for warning in &coupling_warnings {
        println!(
            "warning: {}:{} {}",
            warning.path.display(),
            warning.line,
            warning.reason
        );
    }

    println!(
        "\nFile length warnings: {}. Complexity warnings: {}. Placement warnings: {}. Coupling warnings: {}.",
        length_warnings.len(),
        complexity_warnings.len(),
        test_warnings.len(),
        coupling_warnings.len()
    );

    if !length_warnings.is_empty()
        || !complexity_warnings.is_empty()
        || !test_warnings.is_empty()
        || !coupling_warnings.is_empty()
    {
        std::process::exit(1);
    }
}
