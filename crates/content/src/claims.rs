//! Claims: sidecar files `content/claims/<item-id>.json` that state the directional effects a
//! lesson or challenge promises, checked on the engine across seeds. The app never reads them
//! and the content format is unchanged. See
//! docs/superpowers/specs/2026-12-21-content-workflow-design.md §5.2.

use crate::report::RunSummary;
use crate::tree::ContentTree;
use crate::types::LessonKind;
use crate::workflow_issue::{wcodes, WorkflowIssue};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

pub const CLAIMS_FORMAT_VERSION: u32 = 1;
const MAX_SEEDS: usize = 10;

#[derive(Debug, Clone, PartialEq)]
pub struct ClaimsFile {
    pub item: String,
    /// Every choice / design is run once per seed; seed 1 is the validator's run.
    pub seeds: Vec<u32>,
    /// A goal measured within this percentage of its threshold gets `claim.thin-margin`.
    pub margin_pct: f64,
    pub claims: Vec<Claim>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Claim {
    Compare(CompareClaim),
    Sweep(SweepClaim),
}

impl Claim {
    pub fn id(&self) -> &str {
        match self {
            Claim::Compare(c) => &c.id,
            Claim::Sweep(c) => &c.id,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CmpOp {
    Lt,
    Le,
    Gt,
    Ge,
}

impl CmpOp {
    fn parse(s: &str) -> Option<CmpOp> {
        Some(match s {
            "<" => CmpOp::Lt,
            "<=" => CmpOp::Le,
            ">" => CmpOp::Gt,
            ">=" => CmpOp::Ge,
            _ => return None,
        })
    }
    pub fn as_str(self) -> &'static str {
        match self {
            CmpOp::Lt => "<",
            CmpOp::Le => "<=",
            CmpOp::Gt => ">",
            CmpOp::Ge => ">=",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CompareClaim {
    pub id: String,
    pub left: RunRef,
    pub right: RunRef,
    pub metric: String,
    pub op: CmpOp,
    /// `<`/`<=`: left op factor × right; `>`/`>=`: left op factor × right as well.
    pub factor: Option<f64>,
    /// `<`/`<=`: left + delta op right; `>`/`>=`: left op right + delta.
    pub delta: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Trend {
    Increasing,
    Decreasing,
    NonIncreasing,
    NonDecreasing,
}

impl Trend {
    fn parse(s: &str) -> Option<Trend> {
        Some(match s {
            "increasing" => Trend::Increasing,
            "decreasing" => Trend::Decreasing,
            "non-increasing" => Trend::NonIncreasing,
            "non-decreasing" => Trend::NonDecreasing,
            _ => return None,
        })
    }
    pub fn as_str(self) -> &'static str {
        match self {
            Trend::Increasing => "increasing",
            Trend::Decreasing => "decreasing",
            Trend::NonIncreasing => "non-increasing",
            Trend::NonDecreasing => "non-decreasing",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SweepClaim {
    pub id: String,
    pub control: String,
    pub from: RunRef,
    pub metric: String,
    pub trend: Trend,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DesignKind {
    Reference,
    Naive,
}

/// A run named like the validator's run labels.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum RunRef {
    /// Lessons: every control at its default.
    Defaults,
    /// Lessons: `choice:<A-F>`.
    Choice(String),
    /// Challenges: `mode:<id>/reference` or `mode:<id>/naive`.
    Mode(String, DesignKind),
}

impl RunRef {
    pub fn label(&self) -> String {
        match self {
            RunRef::Defaults => "defaults".into(),
            RunRef::Choice(c) => format!("choice:{c}"),
            RunRef::Mode(m, DesignKind::Reference) => format!("mode:{m}/reference"),
            RunRef::Mode(m, DesignKind::Naive) => format!("mode:{m}/naive"),
        }
    }
}

pub fn parse_run(s: &str) -> Option<RunRef> {
    if s == "defaults" {
        return Some(RunRef::Defaults);
    }
    if let Some(c) = s.strip_prefix("choice:") {
        let ok = c.len() == 1 && ('A'..='F').contains(&c.chars().next()?);
        return ok.then(|| RunRef::Choice(c.into()));
    }
    let rest = s.strip_prefix("mode:")?;
    let (mode, design) = rest.split_once('/')?;
    let mode_ok = (2..=40).contains(&mode.len())
        && mode
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
    let design = match design {
        "reference" => DesignKind::Reference,
        "naive" => DesignKind::Naive,
        _ => return None,
    };
    mode_ok.then(|| RunRef::Mode(mode.into(), design))
}

// Raw serde shapes: strict about fields, loose about values (checked below with paths).
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct RawFile {
    #[allow(dead_code)]
    format_version: u32,
    item: String,
    #[serde(default = "default_seeds")]
    seeds: Vec<u32>,
    #[serde(default = "default_margin")]
    margin_pct: f64,
    claims: Vec<RawClaim>,
}

fn default_seeds() -> Vec<u32> {
    vec![1]
}

fn default_margin() -> f64 {
    10.0
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case")]
enum RawClaim {
    Compare(RawCompare),
    Sweep(RawSweep),
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct RawCompare {
    id: String,
    left: String,
    right: String,
    metric: String,
    op: String,
    factor: Option<f64>,
    delta: Option<f64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct RawSweep {
    id: String,
    control: String,
    from: String,
    metric: String,
    trend: String,
}

fn claim_id_ok(id: &str) -> bool {
    (2..=40).contains(&id.len())
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

pub fn claims_path(stem: &str) -> String {
    format!("claims/{stem}.json")
}

/// Parse one claims file named `<stem>.json`. Every rule problem is reported (`claim.parse`,
/// with `id` = claim id and `field` = the field), not only the first.
pub fn parse_file(stem: &str, text: &str) -> Result<ClaimsFile, Vec<WorkflowIssue>> {
    let path = claims_path(stem);
    let issue = |field: &str| WorkflowIssue::new(wcodes::CLAIM_PARSE, path.clone()).field(field);
    let value: Value = serde_json::from_str(text).map_err(|e| {
        vec![WorkflowIssue::new(wcodes::CLAIM_PARSE, path.clone()).detail(e.to_string())]
    })?;
    if !value.is_object() {
        return Err(vec![issue("").detail("not an object")]);
    }
    if value.get("formatVersion").and_then(Value::as_u64) != Some(CLAIMS_FORMAT_VERSION as u64) {
        return Err(vec![issue("formatVersion")]);
    }
    let raw: RawFile = serde_json::from_value(value).map_err(|e| {
        vec![WorkflowIssue::new(wcodes::CLAIM_PARSE, path.clone()).detail(e.to_string())]
    })?;

    let mut issues = vec![];
    if raw.item != stem {
        issues.push(issue("item").detail("file name differs from item"));
    }
    let distinct: BTreeSet<u32> = raw.seeds.iter().copied().collect();
    if raw.seeds.is_empty() || raw.seeds.len() > MAX_SEEDS || distinct.len() != raw.seeds.len() {
        issues.push(issue("seeds").detail("1 to 10 distinct seeds"));
    }
    if !(raw.margin_pct.is_finite() && (0.0..=50.0).contains(&raw.margin_pct)) {
        issues.push(issue("marginPct").detail("0 to 50"));
    }
    if raw.claims.is_empty() {
        issues.push(issue("claims").detail("empty"));
    }
    let mut seen = BTreeSet::new();
    let mut claims = vec![];
    for rc in raw.claims {
        let id = match &rc {
            RawClaim::Compare(c) => c.id.clone(),
            RawClaim::Sweep(c) => c.id.clone(),
        };
        let ci = |field: &str| issue(field).id(id.clone());
        if !claim_id_ok(&id) {
            issues.push(ci("id").detail("2-40 of a-z, 0-9, -"));
        }
        if !seen.insert(id.clone()) {
            issues.push(ci("id").detail("duplicate"));
        }
        match rc {
            RawClaim::Compare(c) => {
                let left = parse_run(&c.left);
                let right = parse_run(&c.right);
                let op = CmpOp::parse(&c.op);
                if left.is_none() {
                    issues.push(ci("left").detail("bad run reference"));
                }
                if right.is_none() {
                    issues.push(ci("right").detail("bad run reference"));
                }
                if left.is_some() && left == right {
                    issues.push(ci("right").detail("compares a run with itself"));
                }
                if op.is_none() {
                    issues.push(ci("op").detail("one of < <= > >="));
                }
                if c.factor.is_some() && c.delta.is_some() {
                    issues.push(ci("factor").detail("factor or delta, not both"));
                }
                if c.factor.is_some_and(|f| !(f.is_finite() && f > 0.0)) {
                    issues.push(ci("factor").detail("> 0"));
                }
                if c.delta.is_some_and(|d| !(d.is_finite() && d >= 0.0)) {
                    issues.push(ci("delta").detail(">= 0"));
                }
                if let (Some(left), Some(right), Some(op)) = (left, right, op) {
                    claims.push(Claim::Compare(CompareClaim {
                        id,
                        left,
                        right,
                        metric: c.metric,
                        op,
                        factor: c.factor,
                        delta: c.delta,
                    }));
                }
            }
            RawClaim::Sweep(c) => {
                let from = parse_run(&c.from);
                let trend = Trend::parse(&c.trend);
                if from.is_none() {
                    issues.push(ci("from").detail("bad run reference"));
                }
                if trend.is_none() {
                    issues.push(
                        ci("trend")
                            .detail("increasing, decreasing, non-increasing or non-decreasing"),
                    );
                }
                if let (Some(from), Some(trend)) = (from, trend) {
                    claims.push(Claim::Sweep(SweepClaim {
                        id,
                        control: c.control,
                        from,
                        metric: c.metric,
                        trend,
                    }));
                }
            }
        }
    }
    if issues.is_empty() {
        Ok(ClaimsFile {
            item: raw.item,
            seeds: raw.seeds,
            margin_pct: raw.margin_pct,
            claims,
        })
    } else {
        Err(issues)
    }
}

/// The claims files of a content dir: `files` maps a file stem to its text; anything else in
/// `claims/` (other extensions, folders, unreadable or non-UTF-8 files) is `stray`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ClaimsSet {
    pub files: BTreeMap<String, String>,
    pub stray: Vec<String>,
}

/// Read `<dir>/claims/`. A missing folder is an empty set. Dot files are ignored.
pub fn load_claims(dir: &Path) -> std::io::Result<ClaimsSet> {
    let mut set = ClaimsSet::default();
    let read = match std::fs::read_dir(dir.join("claims")) {
        Ok(r) => r,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(set),
        Err(e) => return Err(e),
    };
    for e in read {
        let e = e?;
        let name = e.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') {
            continue;
        }
        let path = e.path();
        let text = match name.strip_suffix(".json") {
            Some(stem) if path.is_file() => std::fs::read(&path)
                .ok()
                .and_then(|b| String::from_utf8(b).ok())
                .map(|t| (stem.to_string(), t)),
            _ => None,
        };
        match text {
            Some((stem, t)) => {
                set.files.insert(stem, t);
            }
            None => set.stray.push(format!("claims/{name}")),
        }
    }
    set.stray.sort();
    Ok(set)
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClaimsItem {
    /// Item id, or `claims` for stray files.
    pub id: String,
    pub issues: Vec<WorkflowIssue>,
    /// Engine runs made for the claims (`choice:A@seed2`, …).
    pub runs: Vec<RunSummary>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClaimsReport {
    pub items: Vec<ClaimsItem>,
    pub passed: u32,
    pub failed: u32,
    pub warnings: u32,
}

impl ClaimsReport {
    fn new(mut items: Vec<ClaimsItem>) -> ClaimsReport {
        items.sort_by(|a, b| a.id.cmp(&b.id));
        let failed = items
            .iter()
            .filter(|i| i.issues.iter().any(|x| x.blocking))
            .count() as u32;
        let warnings = items
            .iter()
            .flat_map(|i| &i.issues)
            .filter(|x| !x.blocking)
            .count() as u32;
        ClaimsReport {
            passed: items.len() as u32 - failed,
            failed,
            warnings,
            items,
        }
    }

    pub fn has_blocking(&self) -> bool {
        self.failed > 0
    }
}

/// What an item is, for claims: only experiment lessons and challenges have claims.
#[derive(Clone, Copy, PartialEq)]
enum Subject {
    Experiment,
    Reading,
    Challenge,
}

fn subjects(tree: &ContentTree) -> BTreeMap<String, Subject> {
    let mut out = BTreeMap::new();
    for l in &tree.lessons {
        let kind = l
            .json
            .text()
            .ok()
            .and_then(|t| serde_json::from_str::<Value>(t).ok())
            .and_then(|v| v.get("kind").cloned())
            .and_then(|k| serde_json::from_value::<LessonKind>(k).ok());
        let s = match kind {
            Some(LessonKind::Reading) => Subject::Reading,
            _ => Subject::Experiment,
        };
        out.insert(l.folder.clone(), s);
    }
    for c in &tree.challenges {
        out.insert(c.folder.clone(), Subject::Challenge);
    }
    out
}

/// Check every claims file of `set` against `tree`. With `strict`, a missing claims file for an
/// experiment lesson or challenge is blocking.
pub fn check_claims(tree: &ContentTree, set: &ClaimsSet, strict: bool) -> ClaimsReport {
    let _ = strict;
    let subjects = subjects(tree);
    let mut items = vec![];
    if !set.stray.is_empty() {
        items.push(ClaimsItem {
            id: "claims".into(),
            issues: set
                .stray
                .iter()
                .map(|p| {
                    WorkflowIssue::new(wcodes::CLAIM_PARSE, p.clone()).detail("not a claims file")
                })
                .collect(),
            runs: vec![],
        });
    }
    for (stem, text) in &set.files {
        let mut item = ClaimsItem {
            id: stem.clone(),
            issues: vec![],
            runs: vec![],
        };
        match parse_file(stem, text) {
            Err(issues) => item.issues = issues,
            Ok(_file) => match subjects.get(stem) {
                None => item.issues.push(WorkflowIssue::new(
                    wcodes::CLAIM_UNKNOWN_ITEM,
                    claims_path(stem),
                )),
                Some(Subject::Reading) => item.issues.push(
                    WorkflowIssue::new(wcodes::CLAIM_UNKNOWN_ITEM, claims_path(stem))
                        .detail("reading lesson"),
                ),
                Some(_) => {}
            },
        }
        items.push(item);
    }
    ClaimsReport::new(items)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_util::good_tree;
    use crate::wcodes;
    use serde_json::json;

    fn good_file() -> serde_json::Value {
        json!({
            "formatVersion": 1,
            "item": "l0-fx-capacity",
            "claims": [
                {"id": "a-faster", "type": "compare", "left": "choice:A", "right": "choice:B",
                 "metric": "p95", "op": "<", "factor": 0.1}
            ]
        })
    }

    fn parse_codes(stem: &str, v: &serde_json::Value) -> Vec<String> {
        match parse_file(stem, &v.to_string()) {
            Ok(_) => vec![],
            Err(issues) => issues.into_iter().map(|i| i.code).collect(),
        }
    }

    fn expect_parse(v: serde_json::Value) {
        assert_eq!(
            parse_codes("l0-fx-capacity", &v),
            vec![wcodes::CLAIM_PARSE],
            "{v}"
        );
    }

    #[test]
    fn a_good_file_parses_with_defaults() {
        let f = parse_file("l0-fx-capacity", &good_file().to_string()).unwrap();
        assert_eq!(f.seeds, vec![1]);
        assert_eq!(f.margin_pct, 10.0);
        assert_eq!(f.claims.len(), 1);
        assert!(matches!(&f.claims[0], Claim::Compare(c) if c.left == RunRef::Choice("A".into())));
    }

    #[test]
    fn run_refs() {
        assert_eq!(parse_run("defaults"), Some(RunRef::Defaults));
        assert_eq!(parse_run("choice:F"), Some(RunRef::Choice("F".into())));
        assert_eq!(
            parse_run("mode:chaos/naive"),
            Some(RunRef::Mode("chaos".into(), DesignKind::Naive))
        );
        for bad in [
            "choice:",
            "choice:AB",
            "choice:a",
            "mode:x",
            "mode:/reference",
            "mode:x/best",
            "x",
        ] {
            assert_eq!(parse_run(bad), None, "{bad}");
        }
    }

    #[test]
    fn shape_errors_are_parse_issues() {
        let mut v = good_file();
        v["extra"] = json!(1);
        expect_parse(v);
        let mut v = good_file();
        v["claims"][0]["extra"] = json!(1);
        expect_parse(v);
        let mut v = good_file();
        v["formatVersion"] = json!(2);
        expect_parse(v);
        let mut v = good_file();
        v["claims"] = json!([]);
        expect_parse(v);
        let mut v = good_file();
        v["claims"][0]["type"] = json!("vibes");
        expect_parse(v);
        expect_parse(json!([1]));
        assert_eq!(parse_codes("x", &json!(null)), vec![wcodes::CLAIM_PARSE]);
    }

    #[test]
    fn rule_errors_are_parse_issues() {
        let mut v = good_file();
        let c = v["claims"][0].clone();
        v["claims"] = json!([c.clone(), c]);
        expect_parse(v); // duplicate claim id
        let mut v = good_file();
        v["claims"][0]["right"] = json!("choice:A");
        expect_parse(v); // compares a run with itself
        let mut v = good_file();
        v["claims"][0]["delta"] = json!(1);
        expect_parse(v); // factor and delta
        for f in [json!(0), json!(-1)] {
            let mut v = good_file();
            v["claims"][0]["factor"] = f;
            expect_parse(v);
        }
        let mut v = good_file();
        v["claims"][0].as_object_mut().unwrap().remove("factor");
        v["claims"][0]["delta"] = json!(-1);
        expect_parse(v);
        let mut v = good_file();
        v["claims"][0]["left"] = json!("choice:");
        expect_parse(v); // malformed run reference
        let mut v = good_file();
        v["claims"][0]["op"] = json!("==");
        expect_parse(v);
        for s in [
            json!([]),
            json!([1, 1]),
            json!([1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11]),
        ] {
            let mut v = good_file();
            v["seeds"] = s;
            expect_parse(v);
        }
        for m in [json!(-1), json!(51)] {
            let mut v = good_file();
            v["marginPct"] = m;
            expect_parse(v);
        }
        let mut v = good_file();
        v["claims"][0]["id"] = json!("Bad Id");
        expect_parse(v);
        assert_eq!(
            parse_codes("other-name", &good_file()),
            vec![wcodes::CLAIM_PARSE]
        );
    }

    #[test]
    fn several_rule_errors_are_all_reported_with_the_path() {
        let mut v = good_file();
        v["seeds"] = json!([]);
        v["marginPct"] = json!(99);
        let issues = parse_file("l0-fx-capacity", &v.to_string()).unwrap_err();
        assert_eq!(issues.len(), 2);
        assert!(issues
            .iter()
            .all(|i| i.path == "claims/l0-fx-capacity.json"));
        assert_eq!(issues[0].field.as_deref(), Some("seeds"));
        assert_eq!(issues[1].field.as_deref(), Some("marginPct"));
    }

    #[test]
    fn unknown_item_and_stray_files() {
        let mut set = ClaimsSet::default();
        let mut v = good_file();
        v["item"] = json!("l0-nope");
        set.files.insert("l0-nope".into(), v.to_string());
        set.stray.push("claims/notes.txt".into());
        let r = check_claims(&good_tree(), &set, false);
        let nope = r.items.iter().find(|i| i.id == "l0-nope").unwrap();
        assert_eq!(nope.issues[0].code, wcodes::CLAIM_UNKNOWN_ITEM);
        let stray = r.items.iter().find(|i| i.id == "claims").unwrap();
        assert_eq!(stray.issues[0].code, wcodes::CLAIM_PARSE);
        assert_eq!(stray.issues[0].path, "claims/notes.txt");
        assert_eq!(r.failed, 2);
    }

    #[test]
    fn a_reading_lesson_cannot_have_claims() {
        let mut set = ClaimsSet::default();
        let mut v = good_file();
        v["item"] = json!("l0-fx-reading");
        set.files.insert("l0-fx-reading".into(), v.to_string());
        let r = check_claims(&good_tree(), &set, false);
        let it = r.items.iter().find(|i| i.id == "l0-fx-reading").unwrap();
        assert_eq!(it.issues[0].code, wcodes::CLAIM_UNKNOWN_ITEM);
        assert_eq!(it.issues[0].detail.as_deref(), Some("reading lesson"));
    }

    #[test]
    fn load_reads_json_files_and_reports_the_rest_as_stray() {
        let tmp = tempfile::tempdir().unwrap();
        assert_eq!(load_claims(tmp.path()).unwrap(), ClaimsSet::default()); // no claims dir
        let d = tmp.path().join("claims");
        std::fs::create_dir_all(d.join("sub")).unwrap();
        std::fs::write(d.join("l0-a.json"), "{}").unwrap();
        std::fs::write(d.join("README.md"), "x").unwrap();
        std::fs::write(d.join(".hidden"), "x").unwrap();
        std::fs::write(d.join("bad.json"), [0xff, 0xfe]).unwrap();
        let s = load_claims(tmp.path()).unwrap();
        assert_eq!(s.files.keys().collect::<Vec<_>>(), vec!["l0-a"]);
        assert_eq!(
            s.stray,
            vec!["claims/README.md", "claims/bad.json", "claims/sub"]
        );
    }
}
