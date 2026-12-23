//! Golden reports of the content-workflow commands (content-workflow spec §5).

use content::claims::{check_claims, load_claims, load_claims_from, ClaimsReport};
use content::tree::FileText;
use content::{load_dir, wcodes, ContentTree};
use std::collections::BTreeSet;
use std::path::PathBuf;

fn fixtures() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
}

fn codes(r: &ClaimsReport) -> BTreeSet<String> {
    r.items
        .iter()
        .flat_map(|i| &i.issues)
        .map(|i| i.code.clone())
        .collect()
}

#[test]
fn good_claims_pass_without_issues() {
    let dir = fixtures().join("good");
    let r = check_claims(&load_dir(&dir).unwrap(), &load_claims(&dir).unwrap(), true);
    assert!(!r.has_blocking(), "{}", r.to_text());
    assert_eq!(r.warnings, 0, "{}", r.to_text());
    insta::assert_snapshot!("claims-good", r.to_text());
}

/// The good tree with two goal edits on `l0-fx-capacity`: `fast` at 5 ms (choice A's 4.68 ms
/// is then a thin margin) and a `volume` goal on `requestsTotal` set exactly at choice A's
/// seed-1 total, on the side seed 1 passes, so another seed flips it (Poisson arrivals).
fn edited_tree() -> ContentTree {
    let dir = fixtures().join("good");
    let mut tree = load_dir(&dir).unwrap();
    // Choice A's totals per seed, read from a first run of the good claims with 5 seeds.
    let mut probe = load_claims(&dir).unwrap();
    let f = probe.files.get_mut("l0-fx-capacity").unwrap();
    *f = f.replace("\"seeds\": [1, 2, 3]", "\"seeds\": [1, 2, 3, 4, 5]");
    let r = check_claims(&tree, &probe, false);
    let runs = &r
        .items
        .iter()
        .find(|i| i.id == "l0-fx-capacity")
        .unwrap()
        .runs;
    let total = |s: u32| {
        let run = runs
            .iter()
            .find(|x| x.label == format!("choice:A@seed{s}"))
            .unwrap();
        sim_core::metric_value(&run.metrics, "requestsTotal").unwrap()
    };
    let t1 = total(1);
    let op = if (2..=5).any(|s| total(s) < t1) {
        ">="
    } else {
        "<="
    };
    let lesson = tree
        .lessons
        .iter_mut()
        .find(|l| l.folder == "l0-fx-capacity")
        .unwrap();
    let mut v: serde_json::Value = serde_json::from_str(lesson.json.text().unwrap()).unwrap();
    v["experiment"]["goals"][0]["value"] = 5.into();
    v["experiment"]["goals"].as_array_mut().unwrap().push(
        serde_json::json!({"id": "volume", "metric": "requestsTotal", "op": op, "value": t1}),
    );
    lesson.json = FileText::Text(serde_json::to_string_pretty(&v).unwrap());
    tree
}

#[test]
fn broken_claims_cover_every_claim_code() {
    let r = check_claims(
        &edited_tree(),
        &load_claims_from(&fixtures().join("claims-broken")).unwrap(),
        false,
    );
    let seen = codes(&r);
    for code in wcodes::CLAIM_CODES {
        assert!(
            seen.contains(code),
            "no fixture produces {code}\n{}",
            r.to_text()
        );
    }
    insta::assert_snapshot!("claims-broken", r.to_text());
}
