//! `sim-cli content queue|claims|lint` (content-workflow spec §5).
use assert_cmd::Command;
use std::path::PathBuf;

fn fixtures(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../content/tests/fixtures")
        .join(name)
}

fn cli() -> Command {
    Command::cargo_bin("sim-cli").unwrap()
}

fn stdout(args: &[&str], dir: &PathBuf, code: i32) -> String {
    let out = cli().args(args).arg(dir).assert().code(code);
    String::from_utf8(out.get_output().stdout.clone()).unwrap()
}

#[test]
fn queue_text_lists_items_then_batches() {
    let s = stdout(&["content", "queue"], &fixtures("good"), 0);
    assert_eq!(
        s,
        "authored l0-fx-capacity\n\
         authored l0-fx-reading\n\
         waits-gap l0-fx-planned missing=component:redis gaps=fx-gap\n\
         authored c-l0-fx-shop\n\
         4 items: 3 authored, 0 eligible, 0 waits-planned, 1 waits-gap; 0 batches\n"
    );
}

#[test]
fn queue_json_parses_and_level_filter_applies() {
    let s = stdout(
        &["content", "queue", "--json", "--level", "L0"],
        &fixtures("good"),
        0,
    );
    let v: serde_json::Value = serde_json::from_str(&s).unwrap();
    assert_eq!(v["items"].as_array().unwrap().len(), 4);
    assert_eq!(v["batches"].as_array().unwrap().len(), 0);
    let s1 = stdout(
        &["content", "queue", "--json", "--level", "L1"],
        &fixtures("good"),
        0,
    );
    let v1: serde_json::Value = serde_json::from_str(&s1).unwrap();
    assert!(v1["items"].as_array().unwrap().is_empty());
}

#[test]
fn queue_rejects_bad_arguments_and_unreadable_dirs() {
    let out = cli()
        .args(["content", "queue", "--level", "L9"])
        .arg(fixtures("good"))
        .assert()
        .code(2);
    let err = String::from_utf8(out.get_output().stderr.clone()).unwrap();
    assert!(err.contains("unknown level"), "{err}");
    cli()
        .args(["content", "queue", "--batch-size", "0"])
        .arg(fixtures("good"))
        .assert()
        .code(2);
    cli()
        .args(["content", "queue", "/no/such/dir"])
        .assert()
        .code(2);
}

#[test]
fn queue_on_a_tree_with_blocking_issues_prints_the_report_and_exits_one() {
    let s = stdout(&["content", "queue"], &fixtures("broken"), 1);
    assert!(s.contains("FAIL "), "{s}");
}

#[test]
fn queue_output_is_deterministic() {
    let a = stdout(&["content", "queue", "--json"], &fixtures("good"), 0);
    let b = stdout(&["content", "queue", "--json"], &fixtures("good"), 0);
    assert_eq!(a, b);
}
