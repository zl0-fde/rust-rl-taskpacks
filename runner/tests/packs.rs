//! Integration tests against the real task packs in `../tasks`.
//!
//! Every pack must load and pass the layout checks. One full end-to-end
//! check (original fails, reference passes) runs here; the complete matrix
//! of every variant runs in CI with `taskpack verify --all --repeat 2`.

use std::path::{Path, PathBuf};

use taskpack::{check_variant, default_work_base, export_for_solver, load_tasks, Variant};

fn tasks_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../tasks")
}

#[test]
fn all_packs_load_with_alternatives_and_wrong_solutions() {
    let tasks = load_tasks(&tasks_dir()).expect("packs load");
    assert_eq!(tasks.len(), 5);
    let categories: Vec<&str> = tasks.iter().map(|t| t.meta.category.as_str()).collect();
    for c in ["bug", "feature", "refactor", "performance"] {
        assert!(categories.contains(&c), "no {c} task");
    }
    for t in &tasks {
        assert!(
            !t.alt_names().unwrap().is_empty(),
            "{}: no alternative solution",
            t.meta.id
        );
        assert!(
            !t.wrong_names().unwrap().is_empty(),
            "{}: no wrong solution",
            t.meta.id
        );
        assert!(t.meta.flags.is_empty(), "{}: flagged", t.meta.id);
    }
}

#[test]
fn export_hides_the_verifier() {
    let tasks = load_tasks(&tasks_dir()).unwrap();
    let out = default_work_base().join(format!("export-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&out);
    export_for_solver(&tasks[0], &out).unwrap();
    assert!(out.join("STATEMENT.md").is_file());
    assert!(out.join("src/lib.rs").is_file());
    assert!(
        !out.join("tests/verifier.rs").exists(),
        "hidden test leaked"
    );
    assert!(
        export_for_solver(&tasks[0], &out).is_err(),
        "must not overwrite"
    );
    std::fs::remove_dir_all(&out).unwrap();
}

#[test]
fn end_to_end_original_fails_reference_passes() {
    let tasks = load_tasks(&tasks_dir()).unwrap();
    let t = tasks
        .iter()
        .find(|t| t.meta.id == "t1-usage-buckets")
        .unwrap();
    let base = default_work_base();
    for v in [Variant::Original, Variant::Reference] {
        let r = check_variant(t, &v, 1, &base, false).unwrap();
        assert!(r.ok(), "{}: {:?}\n{}", v.label(), r.outcomes, r.last_output);
    }
}
