//! Issues of the content-workflow commands (`content claims`, `content lint`). They are kept
//! apart from `ContentIssue`, whose codes are fixed at the 20 of the content-format spec §6.
//! See docs/superpowers/specs/2026-12-21-content-workflow-design.md §5.

use serde::{Deserialize, Serialize};

pub mod wcodes {
    pub const CLAIM_PARSE: &str = "claim.parse";
    pub const CLAIM_UNKNOWN_ITEM: &str = "claim.unknown-item";
    pub const CLAIM_UNKNOWN_RUN: &str = "claim.unknown-run";
    pub const CLAIM_UNKNOWN_CONTROL: &str = "claim.unknown-control";
    pub const CLAIM_COMPARE_FAILS: &str = "claim.compare-fails";
    pub const CLAIM_TREND_FAILS: &str = "claim.trend-fails";
    pub const CLAIM_SEED_FLIP: &str = "claim.seed-flip";
    pub const CLAIM_THIN_MARGIN: &str = "claim.thin-margin";
    pub const CLAIM_MISSING: &str = "claim.missing";

    pub const CLAIM_CODES: [&str; 9] = [
        CLAIM_PARSE,
        CLAIM_UNKNOWN_ITEM,
        CLAIM_UNKNOWN_RUN,
        CLAIM_UNKNOWN_CONTROL,
        CLAIM_COMPARE_FAILS,
        CLAIM_TREND_FAILS,
        CLAIM_SEED_FLIP,
        CLAIM_THIN_MARGIN,
        CLAIM_MISSING,
    ];

    pub const LINT_NUMBER_PARITY: &str = "lint.number-parity";
    pub const LINT_BANNED_TERM: &str = "lint.banned-term";
    pub const LINT_LONG_QUOTE: &str = "lint.long-quote";
    pub const LINT_OVERLAP: &str = "lint.overlap";
    pub const LINT_LENGTH: &str = "lint.length";
    pub const LINT_UNTRANSLATED: &str = "lint.untranslated";

    pub const LINT_CODES: [&str; 6] = [
        LINT_NUMBER_PARITY,
        LINT_BANNED_TERM,
        LINT_LONG_QUOTE,
        LINT_OVERLAP,
        LINT_LENGTH,
        LINT_UNTRANSLATED,
    ];

    /// Codes that are warnings by default. `claim.missing` turns blocking under `--strict`.
    pub const WARNINGS: [&str; 4] = [
        CLAIM_THIN_MARGIN,
        CLAIM_MISSING,
        LINT_LENGTH,
        LINT_UNTRANSLATED,
    ];
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkflowIssue {
    pub code: String,
    /// File the issue is about, relative to the content dir.
    pub path: String,
    /// Claim id, keyed item, choice or matched term.
    pub id: Option<String>,
    /// Metric, goal id, control or section heading.
    pub field: Option<String>,
    pub blocking: bool,
    pub measured: Option<f64>,
    /// Short fixed detail or the values that explain the failure.
    pub detail: Option<String>,
}

impl WorkflowIssue {
    /// A new issue, blocking unless the code is in `wcodes::WARNINGS`.
    pub fn new(code: &str, path: impl Into<String>) -> Self {
        debug_assert!(
            wcodes::CLAIM_CODES.contains(&code) || wcodes::LINT_CODES.contains(&code),
            "unknown workflow code {code}"
        );
        WorkflowIssue {
            code: code.into(),
            path: path.into(),
            id: None,
            field: None,
            blocking: !wcodes::WARNINGS.contains(&code),
            measured: None,
            detail: None,
        }
    }
    pub fn id(mut self, v: impl Into<String>) -> Self {
        self.id = Some(v.into());
        self
    }
    pub fn field(mut self, v: impl Into<String>) -> Self {
        self.field = Some(v.into());
        self
    }
    pub fn measured(mut self, v: f64) -> Self {
        self.measured = Some(v);
        self
    }
    pub fn detail(mut self, v: impl Into<String>) -> Self {
        self.detail = Some(v.into());
        self
    }
    pub fn blocking(mut self, b: bool) -> Self {
        self.blocking = b;
        self
    }

    /// `<code> [id=…] [field=…] [measured=…] [detail]`, the tail of a report line.
    pub fn to_text(&self) -> String {
        let mut s = self.code.clone();
        s.push_str(&format!(" {}", self.path));
        if let Some(v) = &self.id {
            s.push_str(&format!(" id={v}"));
        }
        if let Some(v) = &self.field {
            s.push_str(&format!(" field={v}"));
        }
        if let Some(v) = self.measured {
            s.push_str(&format!(" measured={v}"));
        }
        if let Some(v) = &self.detail {
            s.push_str(&format!(" ({v})"));
        }
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn warnings_are_not_blocking_and_others_are() {
        assert!(!WorkflowIssue::new(wcodes::CLAIM_MISSING, "x").blocking);
        assert!(!WorkflowIssue::new(wcodes::LINT_LENGTH, "x").blocking);
        assert!(WorkflowIssue::new(wcodes::CLAIM_SEED_FLIP, "x").blocking);
        assert!(WorkflowIssue::new(wcodes::LINT_OVERLAP, "x").blocking);
    }

    #[test]
    fn text_form_lists_set_fields_in_order() {
        let i = WorkflowIssue::new(wcodes::CLAIM_COMPARE_FAILS, "claims/a.json")
            .id("c1")
            .field("p95")
            .measured(4.5)
            .detail("right=3");
        assert_eq!(
            i.to_text(),
            "claim.compare-fails claims/a.json id=c1 field=p95 measured=4.5 (right=3)"
        );
    }
}
