//! Claims: sidecar files `content/claims/<item-id>.json` that state the directional effects a
//! lesson or challenge promises, checked on the engine across seeds. The app never reads them
//! and the content format is unchanged. See
//! docs/superpowers/specs/2026-12-21-content-workflow-design.md §5.2.

use crate::controls::{check_controls, Resolved};
use crate::engine_input::{lesson_input, mode_input, normalized};
use crate::report::{Readiness, RunSummary};
use crate::tree::ContentTree;
use crate::types::{Challenge, Experiment, LessonKind};
use crate::workflow_issue::{wcodes, WorkflowIssue};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sim_core::{metric_value, simulate, ConfigValue, SimResult};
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
    load_claims_from(&dir.join("claims"))
}

/// Read claims files from `claims_dir` itself (the CLI's `--claims <dir>`). Reported paths
/// still read `claims/<file>`.
pub fn load_claims_from(claims_dir: &Path) -> std::io::Result<ClaimsSet> {
    let mut set = ClaimsSet::default();
    let read = match std::fs::read_dir(claims_dir) {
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

    /// `PASS <id>` per item without a blocking issue, then `WARN|FAIL <id> <issue>` lines,
    /// then `N items: P passed, F failed, W warnings`.
    pub fn to_text(&self) -> String {
        let mut out = String::new();
        for item in &self.items {
            if !item.issues.iter().any(|i| i.blocking) {
                out.push_str(&format!("PASS {}\n", item.id));
            }
        }
        for item in &self.items {
            for i in &item.issues {
                let tag = if i.blocking { "FAIL" } else { "WARN" };
                out.push_str(&format!("{tag} {} {}\n", item.id, i.to_text()));
            }
        }
        out.push_str(&format!(
            "{} items: {} passed, {} failed, {} warnings\n",
            self.items.len(),
            self.passed,
            self.failed,
            self.warnings
        ));
        out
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

/// The engine side of one item: how to build the input of a named run.
enum Target<'a> {
    Lesson {
        exp: &'a Experiment,
        controls: Resolved<'a>,
    },
    Challenge(&'a Challenge),
}

/// Runs one item's inputs, each (label, seed) at most once, and keeps them in first-use order.
struct Runner<'a> {
    target: Target<'a>,
    cache: BTreeMap<(String, u32), Result<SimResult, String>>,
    order: Vec<(String, u32)>,
}

/// A run plus an optional single control override (sweeps).
type Override<'b> = Option<(&'b str, &'b ConfigValue)>;

impl<'a> Runner<'a> {
    fn new(target: Target<'a>) -> Self {
        Runner {
            target,
            cache: BTreeMap::new(),
            order: vec![],
        }
    }

    fn exists(&self, r: &RunRef) -> bool {
        match (&self.target, r) {
            (Target::Lesson { .. }, RunRef::Defaults) => true,
            (Target::Lesson { exp, .. }, RunRef::Choice(c)) => {
                exp.choices.iter().any(|x| &x.id == c)
            }
            (Target::Challenge(c), RunRef::Mode(m, _)) => c.modes.iter().any(|x| &x.id == m),
            _ => false,
        }
    }

    fn label(r: &RunRef, over: Override<'_>) -> String {
        match over {
            None => r.label(),
            Some((c, v)) => format!("{}+{c}={}", r.label(), show(v)),
        }
    }

    fn input(&self, r: &RunRef, over: Override<'_>) -> Option<Value> {
        match (&self.target, r) {
            (Target::Lesson { exp, controls }, RunRef::Defaults | RunRef::Choice(_)) => {
                let mut set = match r {
                    RunRef::Choice(id) => exp.choices.iter().find(|c| &c.id == id)?.set.clone(),
                    _ => BTreeMap::new(),
                };
                if let Some((c, v)) = over {
                    set.insert(c.to_string(), v.clone());
                }
                Some(lesson_input(&exp.base, controls, &set))
            }
            (Target::Challenge(c), RunRef::Mode(m, d)) => {
                let mode = c.modes.iter().find(|x| &x.id == m)?;
                let graph = match d {
                    DesignKind::Reference => &mode.reference.graph,
                    DesignKind::Naive => &mode.naive.graph,
                };
                Some(mode_input(&normalized(&c.start), mode, graph))
            }
            _ => None,
        }
    }

    /// The result of run `r` (with `over`) at `seed`. The seed replaces any seed the item sets.
    fn run(&mut self, r: &RunRef, over: Override<'_>, seed: u32) -> Result<&SimResult, String> {
        let key = (Self::label(r, over), seed);
        if !self.cache.contains_key(&key) {
            let result = match self.input(r, over) {
                None => Err("unknown run".to_string()),
                Some(mut v) => {
                    v["seed"] = Value::from(seed);
                    serde_json::from_value(v)
                        .map_err(|e| e.to_string())
                        .and_then(|i| simulate(&i).map_err(|_| "engine rejected".to_string()))
                }
            };
            self.cache.insert(key.clone(), result);
            self.order.push(key.clone());
        }
        self.cache[&key].as_ref().map_err(Clone::clone)
    }

    fn metric(
        &mut self,
        r: &RunRef,
        over: Override<'_>,
        seed: u32,
        metric: &str,
    ) -> Result<f64, String> {
        let res = self.run(r, over, seed)?;
        metric_value(&res.metrics, metric).ok_or_else(|| "not measured".to_string())
    }

    fn summaries(&self) -> Vec<RunSummary> {
        self.order
            .iter()
            .filter_map(|k| {
                let r = self.cache[k].as_ref().ok()?;
                Some(RunSummary::of(format!("{}@seed{}", k.0, k.1), r))
            })
            .collect()
    }
}

/// A control value for labels and details: whole numbers without `.0`.
fn show(v: &ConfigValue) -> String {
    match serde_json::to_value(v) {
        Ok(Value::Number(n)) => match n.as_f64() {
            Some(f) if f.fract() == 0.0 && f.abs() < 1e15 => format!("{}", f as i64),
            _ => n.to_string(),
        },
        Ok(other) => other.to_string(),
        Err(_) => String::new(),
    }
}

fn holds(op: CmpOp, left: f64, right: f64) -> bool {
    match op {
        CmpOp::Lt => left < right,
        CmpOp::Le => left <= right,
        CmpOp::Gt => left > right,
        CmpOp::Ge => left >= right,
    }
}

/// `left op right'` with the factor or delta applied; returns the adjusted right side shown in
/// failures. For `<`/`<=` a delta is added to the left side, so it is subtracted from the right.
fn adjusted(c: &CompareClaim, right: f64) -> f64 {
    match (c.factor, c.delta, c.op) {
        (Some(f), _, _) => f * right,
        (_, Some(d), CmpOp::Lt | CmpOp::Le) => right - d,
        (_, Some(d), CmpOp::Gt | CmpOp::Ge) => right + d,
        _ => right,
    }
}

fn check_compare(
    path: &str,
    c: &CompareClaim,
    seeds: &[u32],
    runner: &mut Runner<'_>,
) -> Option<WorkflowIssue> {
    let fail = |seed: u32, detail: String| {
        let d = if seeds.len() > 1 {
            format!("{detail} seed={seed}")
        } else {
            detail
        };
        WorkflowIssue::new(wcodes::CLAIM_COMPARE_FAILS, path)
            .id(c.id.clone())
            .field(c.metric.clone())
            .detail(d)
    };
    for &seed in seeds {
        let left = runner.metric(&c.left, None, seed, &c.metric);
        let right = runner.metric(&c.right, None, seed, &c.metric);
        match (left, right) {
            (Ok(l), Ok(r)) => {
                let rhs = adjusted(c, r);
                if !holds(c.op, l, rhs) {
                    return Some(fail(seed, format!("right={rhs}")).measured(l));
                }
            }
            (Err(e), _) | (_, Err(e)) => return Some(fail(seed, e)),
        }
    }
    None
}

fn trend_holds(t: Trend, series: &[f64]) -> bool {
    series.windows(2).all(|w| match t {
        Trend::Increasing => w[1] > w[0],
        Trend::Decreasing => w[1] < w[0],
        Trend::NonIncreasing => w[1] <= w[0],
        Trend::NonDecreasing => w[1] >= w[0],
    })
}

fn check_sweep(
    path: &str,
    c: &SweepClaim,
    seeds: &[u32],
    runner: &mut Runner<'_>,
) -> Option<WorkflowIssue> {
    let issue = |code: &str| WorkflowIssue::new(code, path).id(c.id.clone());
    let options = match &runner.target {
        Target::Challenge(_) => {
            return Some(
                issue(wcodes::CLAIM_PARSE)
                    .field("type")
                    .detail("sweeps are for lessons"),
            )
        }
        Target::Lesson { exp, .. } => match exp.controls.iter().find(|x| x.id == c.control) {
            None => {
                return Some(
                    issue(wcodes::CLAIM_UNKNOWN_CONTROL)
                        .field("control")
                        .detail(c.control.clone()),
                )
            }
            Some(ctrl) => ctrl.options.clone(),
        },
    };
    for &seed in seeds {
        let mut series = vec![];
        for o in &options {
            match runner.metric(&c.from, Some((&c.control, o)), seed, &c.metric) {
                Ok(v) => series.push(v),
                Err(e) => {
                    return Some(
                        issue(wcodes::CLAIM_TREND_FAILS)
                            .field(c.metric.clone())
                            .detail(e),
                    )
                }
            }
        }
        if !trend_holds(c.trend, &series) {
            let shown: Vec<String> = options
                .iter()
                .zip(&series)
                .map(|(o, v)| format!("{}={v}", show(o)))
                .collect();
            let mut detail = format!("{}: {}", c.control, shown.join(", "));
            if seeds.len() > 1 {
                detail.push_str(&format!(" seed={seed}"));
            }
            return Some(
                issue(wcodes::CLAIM_TREND_FAILS)
                    .field(c.metric.clone())
                    .detail(detail),
            );
        }
    }
    None
}

/// Is `measured` within `pct` % of `threshold`? Availability is compared as unavailability
/// (1 − value): 1.0 against 0.98 is far (0 vs 0.02), not "2 % away". A threshold of 0 has no
/// relative margin and never warns.
fn thin(metric: &str, measured: f64, threshold: f64, pct: f64) -> bool {
    let (m, v) = if metric == "availability" {
        (1.0 - measured, 1.0 - threshold)
    } else {
        (measured, threshold)
    };
    v != 0.0 && ((m - v) / v).abs() * 100.0 < pct
}

/// Every run the item's goals are graded on: each choice, or each mode's two designs.
fn graded_runs(t: &Target<'_>) -> Vec<(RunRef, Vec<sim_core::Goal>)> {
    match t {
        Target::Lesson { exp, .. } => exp
            .choices
            .iter()
            .map(|c| (RunRef::Choice(c.id.clone()), exp.goals.clone()))
            .collect(),
        Target::Challenge(c) => c
            .modes
            .iter()
            .flat_map(|m| {
                let goals = crate::challenge::goals_for(c, m);
                [DesignKind::Reference, DesignKind::Naive]
                    .map(|d| (RunRef::Mode(m.id.clone(), d), goals.clone()))
            })
            .collect(),
    }
}

/// Seed 1 is the baseline. Every other seed must give each goal the same outcome
/// (`claim.seed-flip`), and a baseline value within `margin_pct` % of a non-zero threshold
/// warns (`claim.thin-margin`).
fn check_robustness(path: &str, file: &ClaimsFile, runner: &mut Runner<'_>) -> Vec<WorkflowIssue> {
    let mut issues = vec![];
    for (r, goals) in graded_runs(&runner.target) {
        let label = r.label();
        let Ok(base) = runner
            .run(&r, None, 1)
            .map(|res| sim_core::grade(res, &goals))
        else {
            continue; // the validator reports a run the engine rejects
        };
        for (g, res) in goals.iter().zip(&base.goals) {
            let Some(m) = res.measured else { continue };
            if thin(&g.metric, m, g.value, file.margin_pct) {
                issues.push(
                    WorkflowIssue::new(wcodes::CLAIM_THIN_MARGIN, path)
                        .id(label.clone())
                        .field(g.id.clone())
                        .measured(m)
                        .detail(format!("threshold {}", g.value)),
                );
            }
        }
        for &seed in file.seeds.iter().filter(|s| **s != 1) {
            let Ok(v) = runner
                .run(&r, None, seed)
                .map(|res| sim_core::grade(res, &goals))
            else {
                continue;
            };
            for (b, g) in base.goals.iter().zip(&v.goals) {
                if b.passed != g.passed {
                    let mut i = WorkflowIssue::new(wcodes::CLAIM_SEED_FLIP, path)
                        .id(label.clone())
                        .field(g.id.clone())
                        .detail(format!(
                            "seed={seed} {} (seed 1 {})",
                            if g.passed { "passes" } else { "fails" },
                            if b.passed { "passes" } else { "fails" }
                        ));
                    if let Some(m) = g.measured {
                        i = i.measured(m);
                    }
                    issues.push(i);
                }
            }
        }
    }
    issues
}

fn check_file(path: &str, file: &ClaimsFile, runner: &mut Runner<'_>) -> Vec<WorkflowIssue> {
    let mut issues = check_robustness(path, file, runner);
    for claim in &file.claims {
        if let (Claim::Sweep(c), Target::Challenge(_)) = (claim, &runner.target) {
            issues.extend(check_sweep(path, c, &file.seeds, runner));
            continue;
        }
        let refs: Vec<(&str, &RunRef)> = match claim {
            Claim::Compare(c) => vec![("left", &c.left), ("right", &c.right)],
            Claim::Sweep(c) => vec![("from", &c.from)],
        };
        let unknown: Vec<WorkflowIssue> = refs
            .iter()
            .filter(|(_, r)| !runner.exists(r))
            .map(|(field, r)| {
                WorkflowIssue::new(wcodes::CLAIM_UNKNOWN_RUN, path)
                    .id(claim.id())
                    .field(*field)
                    .detail(r.label())
            })
            .collect();
        if !unknown.is_empty() {
            issues.extend(unknown);
            continue;
        }
        match claim {
            Claim::Compare(c) => issues.extend(check_compare(path, c, &file.seeds, runner)),
            Claim::Sweep(c) => issues.extend(check_sweep(path, c, &file.seeds, runner)),
        }
    }
    issues
}

/// Check every claims file of `set` against `tree`. With `strict`, a missing claims file for an
/// experiment lesson or challenge is blocking. Items that fail validation or are blocked are
/// skipped (no runs, no issues): `content validate` reports them.
pub fn check_claims(tree: &ContentTree, set: &ClaimsSet, strict: bool) -> ClaimsReport {
    let subjects = subjects(tree);
    let analysis = crate::analyze(tree);
    let planned = crate::checks::Ctx::new(analysis.parsed.levels.as_ref()).planned;
    let runnable = |id: &str| {
        analysis.report.items.iter().any(|i| {
            i.id == id
                && !i.issues.iter().any(|x| x.blocking)
                && i.readiness == Some(Readiness::Ready)
        })
    };
    let target = |id: &str| -> Option<Target<'_>> {
        if let Some(l) = analysis.parsed.lessons.iter().find(|l| l.id == id) {
            let exp = l.doc.as_ref()?.experiment.as_ref()?;
            let (_, controls) = check_controls(&l.file("lesson.json"), exp, &planned);
            return Some(Target::Lesson {
                exp,
                controls: controls?,
            });
        }
        let c = analysis.parsed.challenges.iter().find(|c| c.id == id)?;
        Some(Target::Challenge(c.doc.as_ref()?))
    };

    let mut items: Vec<ClaimsItem> = set
        .files
        .par_iter()
        .map(|(stem, text)| {
            let path = claims_path(stem);
            let mut item = ClaimsItem {
                id: stem.clone(),
                issues: vec![],
                runs: vec![],
            };
            let file = match parse_file(stem, text) {
                Err(issues) => {
                    item.issues = issues;
                    return item;
                }
                Ok(f) => f,
            };
            match subjects.get(stem) {
                None => item
                    .issues
                    .push(WorkflowIssue::new(wcodes::CLAIM_UNKNOWN_ITEM, path)),
                Some(Subject::Reading) => item.issues.push(
                    WorkflowIssue::new(wcodes::CLAIM_UNKNOWN_ITEM, path).detail("reading lesson"),
                ),
                Some(_) if !runnable(stem) => {}
                Some(_) => {
                    if let Some(t) = target(stem) {
                        let mut runner = Runner::new(t);
                        item.issues = check_file(&path, &file, &mut runner);
                        item.runs = runner.summaries();
                    }
                }
            }
            item
        })
        .collect();
    for (id, subject) in &subjects {
        let needs_claims = matches!(subject, Subject::Experiment | Subject::Challenge);
        let blocked = analysis
            .report
            .items
            .iter()
            .any(|i| &i.id == id && i.readiness == Some(Readiness::Blocked));
        if needs_claims && !blocked && !set.files.contains_key(id) {
            items.push(ClaimsItem {
                id: id.clone(),
                issues: vec![
                    WorkflowIssue::new(wcodes::CLAIM_MISSING, claims_path(id)).blocking(strict)
                ],
                runs: vec![],
            });
        }
    }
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

    fn set_of(files: &[serde_json::Value]) -> ClaimsSet {
        let mut set = ClaimsSet::default();
        for f in files {
            set.files
                .insert(f["item"].as_str().unwrap().to_string(), f.to_string());
        }
        set
    }

    fn item<'a>(r: &'a ClaimsReport, id: &str) -> &'a ClaimsItem {
        r.items.iter().find(|i| i.id == id).unwrap()
    }

    // Measured on the good tree (seed 1): choice:A p95 4.6757…, choice:B and choice:C p95
    // 953.86…; mode:standard/reference p95 4.6757…, mode:standard/naive p95 953.86….

    #[test]
    fn good_compare_claims_pass_and_record_runs() {
        let shop = json!({"formatVersion": 1, "item": "c-l0-fx-shop", "claims": [
            {"id": "ref-faster", "type": "compare", "left": "mode:standard/reference",
             "right": "mode:standard/naive", "metric": "p95", "op": "<", "factor": 0.1},
            {"id": "ref-cheaper-in-chaos", "type": "compare", "left": "mode:chaos/naive",
             "right": "mode:chaos/reference", "metric": "costPerMonth", "op": "<"}
        ]});
        let r = check_claims(&good_tree(), &set_of(&[good_file(), shop]), false);
        assert_eq!(r.failed, 0, "{r:#?}");
        let labels: Vec<&str> = item(&r, "l0-fx-capacity")
            .runs
            .iter()
            .map(|x| x.label.as_str())
            .collect();
        assert!(labels.contains(&"choice:A@seed1"), "{labels:?}");
        assert!(labels.contains(&"choice:B@seed1"), "{labels:?}");
    }

    #[test]
    fn a_compare_that_does_not_hold_fails_with_both_values() {
        let mut v = good_file();
        v["claims"][0]["op"] = json!(">");
        let r = check_claims(&good_tree(), &set_of(&[v]), false);
        let i = &item(&r, "l0-fx-capacity").issues[0];
        assert_eq!(i.code, wcodes::CLAIM_COMPARE_FAILS);
        assert_eq!(i.id.as_deref(), Some("a-faster"));
        assert_eq!(i.field.as_deref(), Some("p95"));
        assert!((i.measured.unwrap() - 4.6757).abs() < 0.01);
        assert!(
            i.detail.as_deref().unwrap().starts_with("right=95.38"),
            "{i:?}"
        ); // 0.1 × 953.86
    }

    #[test]
    fn delta_and_factor_shift_the_right_side() {
        // A + 900 < B holds (4.7 + 900 < 953.9); A + 950 < B does not.
        let mut v = good_file();
        v["claims"][0].as_object_mut().unwrap().remove("factor");
        v["claims"][0]["delta"] = json!(900);
        assert_eq!(
            check_claims(&good_tree(), &set_of(&[v.clone()]), false).failed,
            0
        );
        v["claims"][0]["delta"] = json!(950);
        assert_eq!(check_claims(&good_tree(), &set_of(&[v]), false).failed, 1);
        // B > A + 900 holds; B > A + 950 does not.
        let mut g = good_file();
        g["claims"][0] = json!({"id": "b-slower", "type": "compare", "left": "choice:B",
            "right": "choice:A", "metric": "p95", "op": ">", "delta": 900});
        assert_eq!(
            check_claims(&good_tree(), &set_of(&[g.clone()]), false).failed,
            0
        );
        g["claims"][0]["delta"] = json!(950);
        assert_eq!(check_claims(&good_tree(), &set_of(&[g]), false).failed, 1);
    }

    #[test]
    fn runs_that_do_not_exist_are_unknown() {
        for (left, right) in [
            ("choice:F", "choice:A"),
            ("mode:standard/reference", "choice:A"),
        ] {
            let mut v = good_file();
            v["claims"][0]["left"] = json!(left);
            v["claims"][0]["right"] = json!(right);
            let r = check_claims(&good_tree(), &set_of(&[v]), false);
            let i = &item(&r, "l0-fx-capacity").issues[0];
            assert_eq!(i.code, wcodes::CLAIM_UNKNOWN_RUN, "{left}");
            assert_eq!(i.field.as_deref(), Some("left"));
        }
        let shop = json!({"formatVersion": 1, "item": "c-l0-fx-shop", "claims": [
            {"id": "x1", "type": "compare", "left": "mode:nope/reference",
             "right": "mode:standard/naive", "metric": "p95", "op": "<"},
            {"id": "x2", "type": "compare", "left": "defaults",
             "right": "mode:standard/naive", "metric": "p95", "op": "<"}
        ]});
        let r = check_claims(&good_tree(), &set_of(&[shop]), false);
        // The fixture's chaos reference costs 92.5 against a budget of 100: a real thin margin.
        let codes: Vec<&str> = item(&r, "c-l0-fx-shop")
            .issues
            .iter()
            .map(|i| i.code.as_str())
            .filter(|c| *c != wcodes::CLAIM_THIN_MARGIN)
            .collect();
        assert_eq!(
            codes,
            vec![wcodes::CLAIM_UNKNOWN_RUN, wcodes::CLAIM_UNKNOWN_RUN]
        );
    }

    #[test]
    fn defaults_is_every_control_at_its_default() {
        // Defaults: cpu 1, timeout 1000, the same settings as choice C.
        let mut v = good_file();
        v["claims"][0] = json!({"id": "d-like-c", "type": "compare", "left": "defaults",
            "right": "choice:A", "metric": "p95", "op": ">", "factor": 10});
        let r = check_claims(&good_tree(), &set_of(&[v]), false);
        assert_eq!(r.failed, 0, "{r:#?}");
    }

    #[test]
    fn a_metric_that_is_not_measured_fails() {
        let mut v = good_file();
        v["claims"][0]["metric"] = json!("staleReads");
        let r = check_claims(&good_tree(), &set_of(&[v]), false);
        let i = &item(&r, "l0-fx-capacity").issues[0];
        assert_eq!(i.code, wcodes::CLAIM_COMPARE_FAILS);
        assert_eq!(i.detail.as_deref(), Some("not measured"));
    }

    #[test]
    fn blocked_and_invalid_items_are_skipped() {
        let mut t = good_tree();
        crate::test_util::edit_json(&mut t, "l0-fx-capacity", |v| {
            v["experiment"]["base"]["graph"]["nodes"][1]["kind"] = json!("redis")
        });
        let r = check_claims(&t, &set_of(&[good_file()]), false);
        let it = item(&r, "l0-fx-capacity");
        assert!(it.issues.is_empty() && it.runs.is_empty(), "{it:?}");
        let mut t = good_tree();
        crate::test_util::edit_json(&mut t, "l0-fx-capacity", |v| {
            v["experiment"]["goals"][0]["value"] = json!(1)
        });
        let r = check_claims(&t, &set_of(&[good_file()]), false);
        let it = item(&r, "l0-fx-capacity");
        assert!(it.issues.is_empty() && it.runs.is_empty(), "{it:?}");
    }

    fn sweep(control: &str, from: &str, metric: &str, trend: &str) -> serde_json::Value {
        let mut v = good_file();
        v["claims"][0] = json!({"id": "sw", "type": "sweep", "control": control,
            "from": from, "metric": metric, "trend": trend});
        v
    }

    #[test]
    fn a_sweep_that_holds_passes_and_runs_every_option_in_order() {
        let r = check_claims(
            &good_tree(),
            &set_of(&[sweep("cpu", "choice:B", "p95", "non-increasing")]),
            false,
        );
        assert_eq!(r.failed, 0, "{r:#?}");
        // The choices run first (seed robustness), then the sweep's own runs.
        let labels: Vec<&str> = item(&r, "l0-fx-capacity")
            .runs
            .iter()
            .map(|x| x.label.as_str())
            .filter(|l| l.contains('+'))
            .collect();
        assert_eq!(
            labels,
            vec![
                "choice:B+cpu=1@seed1",
                "choice:B+cpu=2@seed1",
                "choice:B+cpu=4@seed1"
            ]
        );
    }

    #[test]
    fn a_sweep_against_the_data_fails_with_the_series() {
        let r = check_claims(
            &good_tree(),
            &set_of(&[sweep("cpu", "choice:B", "p95", "increasing")]),
            false,
        );
        let i = &item(&r, "l0-fx-capacity").issues[0];
        assert_eq!(i.code, wcodes::CLAIM_TREND_FAILS);
        assert_eq!(i.id.as_deref(), Some("sw"));
        assert_eq!(i.field.as_deref(), Some("p95"));
        let d = i.detail.as_deref().unwrap();
        assert!(d.starts_with("cpu: 1=953.86"), "{d}");
        assert!(d.contains(", 2=4.67"), "{d}");
    }

    #[test]
    fn strict_and_loose_trends() {
        // requestsRejected over cpu from B: 21391, 0, 0 -> non-increasing holds, decreasing not.
        let ok = sweep("cpu", "choice:B", "requestsRejected", "non-increasing");
        assert_eq!(check_claims(&good_tree(), &set_of(&[ok]), false).failed, 0);
        let strict = sweep("cpu", "choice:B", "requestsRejected", "decreasing");
        assert_eq!(
            check_claims(&good_tree(), &set_of(&[strict]), false).failed,
            1
        );
        let up = sweep("cpu", "choice:B", "throughputRps", "non-decreasing");
        assert_eq!(check_claims(&good_tree(), &set_of(&[up]), false).failed, 0);
    }

    #[test]
    fn unknown_control_and_sweeps_on_challenges() {
        let r = check_claims(
            &good_tree(),
            &set_of(&[sweep("ram", "choice:B", "p95", "increasing")]),
            false,
        );
        let i = &item(&r, "l0-fx-capacity").issues[0];
        assert_eq!(i.code, wcodes::CLAIM_UNKNOWN_CONTROL);
        assert_eq!(i.field.as_deref(), Some("control"));
        let shop = json!({"formatVersion": 1, "item": "c-l0-fx-shop", "claims": [
            {"id": "sw", "type": "sweep", "control": "cpu", "from": "mode:standard/reference",
             "metric": "p95", "trend": "increasing"}]});
        let r = check_claims(&good_tree(), &set_of(&[shop]), false);
        let i = item(&r, "c-l0-fx-shop")
            .issues
            .iter()
            .find(|i| i.code != wcodes::CLAIM_THIN_MARGIN)
            .unwrap();
        assert_eq!(i.code, wcodes::CLAIM_PARSE);
        assert_eq!(i.detail.as_deref(), Some("sweeps are for lessons"));
    }

    fn metric_of(r: &ClaimsReport, id: &str, label: &str, metric: &str) -> f64 {
        let run = item(r, id).runs.iter().find(|x| x.label == label).unwrap();
        sim_core::metric_value(&run.metrics, metric).unwrap()
    }

    #[test]
    fn every_choice_runs_for_every_seed() {
        let mut v = good_file();
        v["seeds"] = json!([1, 2, 3]);
        let r = check_claims(&good_tree(), &set_of(&[v]), false);
        let labels: BTreeSet<&str> = item(&r, "l0-fx-capacity")
            .runs
            .iter()
            .map(|x| x.label.as_str())
            .collect();
        for c in ["A", "B", "C"] {
            for s in 1..=3 {
                assert!(
                    labels.contains(format!("choice:{c}@seed{s}").as_str()),
                    "{labels:?}"
                );
            }
        }
    }

    #[test]
    fn a_goal_whose_outcome_changes_with_the_seed_is_a_seed_flip() {
        // Poisson arrivals: requestsTotal differs per seed. Put a goal exactly at choice A's
        // seed-1 total, on the side that seed 1 passes; some other seed then fails it.
        let mut v = good_file();
        v["seeds"] = json!([1, 2, 3, 4, 5]);
        let r = check_claims(&good_tree(), &set_of(&[v.clone()]), false);
        let totals: Vec<f64> = (1..=5)
            .map(|s| {
                metric_of(
                    &r,
                    "l0-fx-capacity",
                    &format!("choice:A@seed{s}"),
                    "requestsTotal",
                )
            })
            .collect();
        assert!(
            totals.iter().any(|t| *t != totals[0]),
            "engine is seed-insensitive here: {totals:?}"
        );
        let op = if totals.iter().any(|t| *t < totals[0]) {
            ">="
        } else {
            "<="
        };
        let mut t = good_tree();
        crate::test_util::edit_json(&mut t, "l0-fx-capacity", |l| {
            l["experiment"]["goals"].as_array_mut().unwrap().push(
                json!({"id": "volume", "metric": "requestsTotal", "op": op, "value": totals[0]}),
            );
        });
        let r = check_claims(&t, &set_of(&[v]), false);
        let flips: Vec<&WorkflowIssue> = item(&r, "l0-fx-capacity")
            .issues
            .iter()
            .filter(|i| i.code == wcodes::CLAIM_SEED_FLIP)
            .collect();
        assert!(!flips.is_empty(), "{r:#?}");
        assert_eq!(flips[0].id.as_deref(), Some("choice:A"));
        assert_eq!(flips[0].field.as_deref(), Some("volume"));
        assert!(flips[0].detail.as_deref().unwrap().starts_with("seed="));
        assert!(flips[0].blocking);
    }

    #[test]
    fn a_goal_measured_close_to_its_threshold_warns() {
        // Choice A p95 4.6757 against a goal of 5 is 6.5 % away: inside the default 10 %.
        let mut t = good_tree();
        crate::test_util::edit_json(&mut t, "l0-fx-capacity", |l| {
            l["experiment"]["goals"][0]["value"] = json!(5)
        });
        let r = check_claims(&t, &set_of(&[good_file()]), false);
        let i = item(&r, "l0-fx-capacity")
            .issues
            .iter()
            .find(|i| i.code == wcodes::CLAIM_THIN_MARGIN)
            .unwrap();
        assert_eq!(i.id.as_deref(), Some("choice:A"));
        assert_eq!(i.field.as_deref(), Some("fast"));
        assert!(!i.blocking);
        assert!((i.measured.unwrap() - 4.6757).abs() < 0.01);
        assert_eq!(r.failed, 0);
        // marginPct 5 is tighter than 6.5 %: no warning. Goals at 0 have no relative margin.
        let mut v = good_file();
        v["marginPct"] = json!(5);
        let r = check_claims(&t, &set_of(&[v]), false);
        assert!(item(&r, "l0-fx-capacity").issues.is_empty(), "{r:#?}");
    }

    #[test]
    fn missing_claims_warn_or_block_under_strict() {
        let r = check_claims(&good_tree(), &ClaimsSet::default(), false);
        let ids: Vec<&str> = r.items.iter().map(|i| i.id.as_str()).collect();
        assert_eq!(ids, vec!["c-l0-fx-shop", "l0-fx-capacity"]); // never the reading lesson
        assert!(r
            .items
            .iter()
            .all(|i| i.issues[0].code == wcodes::CLAIM_MISSING && !i.issues[0].blocking));
        assert_eq!(r.failed, 0);
        assert_eq!(r.warnings, 2);
        let strict = check_claims(&good_tree(), &ClaimsSet::default(), true);
        assert_eq!(strict.failed, 2);
        // A blocked item is exempt: it cannot be run yet.
        let mut t = good_tree();
        crate::test_util::edit_json(&mut t, "l0-fx-capacity", |v| {
            v["experiment"]["base"]["graph"]["nodes"][1]["kind"] = json!("redis")
        });
        let r = check_claims(&t, &ClaimsSet::default(), true);
        assert_eq!(
            r.items.iter().map(|i| i.id.as_str()).collect::<Vec<_>>(),
            vec!["c-l0-fx-shop"]
        );
    }

    #[test]
    fn same_report_with_one_thread_or_many() {
        let mut v = good_file();
        v["seeds"] = json!([1, 2, 3]);
        let shop = json!({"formatVersion": 1, "item": "c-l0-fx-shop", "seeds": [1, 2], "claims": [
            {"id": "ref-faster", "type": "compare", "left": "mode:standard/reference",
             "right": "mode:standard/naive", "metric": "p95", "op": "<"}]});
        let set = set_of(&[v, shop]);
        let pool = |n| {
            rayon::ThreadPoolBuilder::new()
                .num_threads(n)
                .build()
                .unwrap()
        };
        let one = pool(1).install(|| check_claims(&good_tree(), &set, true));
        let many = pool(4).install(|| check_claims(&good_tree(), &set, true));
        assert_eq!(
            serde_json::to_string(&one).unwrap(),
            serde_json::to_string(&many).unwrap()
        );
    }

    #[test]
    fn margin_rule() {
        assert!(thin("p95", 46.0, 50.0, 10.0));
        assert!(!thin("p95", 40.0, 50.0, 10.0));
        assert!(!thin("requestsRejected", 0.0, 0.0, 10.0)); // no relative margin at 0
        assert!(!thin("availability", 1.0, 0.98, 10.0)); // 0 vs 0.02 unavailable
        assert!(thin("availability", 0.979, 0.98, 10.0)); // 0.021 vs 0.02
        assert!(!thin("p95", 46.0, 50.0, 0.0));
    }
}
