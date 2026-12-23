//! `content queue`: which roadmap stubs can be written on today's engine, grouped into batches.
//! A view over `curriculum()`, so readiness is computed in one place. See
//! docs/superpowers/specs/2026-12-21-content-workflow-design.md §4.1 and §5.1.

use crate::curriculum::{curriculum, Curriculum};
use crate::report::{ItemKind, Report};
use crate::tree::ContentTree;
use crate::types::{LessonKind, LevelId};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum QueueStatus {
    /// Has a folder.
    Authored,
    /// A stub that can be written on today's engine: a reading lesson, or every need available
    /// and no engine gap naming it (ruling R-5).
    Eligible,
    /// A stub that needs a feature listed in `engine.planned`.
    WaitsPlanned,
    /// A stub that one or more `engineGaps` name.
    WaitsGap,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QueueItem {
    pub id: String,
    pub level: LevelId,
    pub kind: ItemKind,
    /// `Some` for lessons.
    pub lesson_kind: Option<LessonKind>,
    pub status: QueueStatus,
    /// Engine features the item needs and the engine lacks (`component:redis`, …).
    pub missing: Vec<String>,
    /// `engineGaps` ids that name the item.
    pub gaps: Vec<String>,
    pub prerequisites: Vec<String>,
    /// Research note ids (lessons only).
    pub research: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Queue {
    pub items: Vec<QueueItem>,
    /// Eligible items grouped in order; empty when nothing is eligible.
    pub batches: Vec<Batch>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Batch {
    /// 1-based.
    pub index: usize,
    pub items: Vec<String>,
    /// Research note id -> the item in this batch that refreshes it (the first that lists it).
    /// Only that item's research owner edits the note; the others read it afterwards.
    pub research_owners: BTreeMap<String, String>,
    /// Item -> prerequisites that are still stubs when the item is written (not authored and
    /// not earlier in this batch). The prose must not assume the learner has read them.
    pub prerequisite_stubs: BTreeMap<String, Vec<String>>,
}

impl QueueStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            QueueStatus::Authored => "authored",
            QueueStatus::Eligible => "eligible",
            QueueStatus::WaitsPlanned => "waits-planned",
            QueueStatus::WaitsGap => "waits-gap",
        }
    }
}

impl Queue {
    /// One line per item (`<status> <id> [missing=…] [gaps=…]`), then per batch its items, note
    /// owners and stub prerequisites, then a summary line.
    pub fn to_text(&self) -> String {
        let mut s = String::new();
        for i in &self.items {
            s.push_str(&format!("{} {}", i.status.as_str(), i.id));
            if !i.missing.is_empty() {
                s.push_str(&format!(" missing={}", i.missing.join(",")));
            }
            if !i.gaps.is_empty() {
                s.push_str(&format!(" gaps={}", i.gaps.join(",")));
            }
            s.push('\n');
        }
        for b in &self.batches {
            s.push_str(&format!("batch {}: {}\n", b.index, b.items.join(" ")));
            for (note, owner) in &b.research_owners {
                s.push_str(&format!("  research {note} <- {owner}\n"));
            }
            for (item, stubs) in &b.prerequisite_stubs {
                s.push_str(&format!(
                    "  stub-prerequisites {item}: {}\n",
                    stubs.join(",")
                ));
            }
        }
        let count = |st: QueueStatus| self.items.iter().filter(|i| i.status == st).count();
        s.push_str(&format!(
            "{} items: {} authored, {} eligible, {} waits-planned, {} waits-gap; {} batches\n",
            self.items.len(),
            count(QueueStatus::Authored),
            count(QueueStatus::Eligible),
            count(QueueStatus::WaitsPlanned),
            count(QueueStatus::WaitsGap),
            self.batches.len()
        ));
        s
    }
}

fn status(authored: bool, reading: bool, missing: &[String], gaps: &[String]) -> QueueStatus {
    if authored {
        QueueStatus::Authored
    } else if reading {
        QueueStatus::Eligible
    } else if !gaps.is_empty() {
        QueueStatus::WaitsGap
    } else if !missing.is_empty() {
        QueueStatus::WaitsPlanned
    } else {
        QueueStatus::Eligible
    }
}

fn items_of(c: &Curriculum, level: Option<LevelId>) -> Vec<QueueItem> {
    let mut out = vec![];
    for lv in c.levels.iter().filter(|l| level.is_none_or(|x| x == l.id)) {
        for l in &lv.lessons {
            out.push(QueueItem {
                id: l.id.clone(),
                level: lv.id,
                kind: ItemKind::Lesson,
                lesson_kind: Some(l.kind),
                status: status(
                    l.path.is_some(),
                    l.kind == LessonKind::Reading,
                    &l.engine.missing,
                    &l.engine_gaps,
                ),
                missing: l.engine.missing.clone(),
                gaps: l.engine_gaps.clone(),
                prerequisites: l.prerequisites.clone(),
                research: l.research.clone(),
            });
        }
        for ch in &lv.challenges {
            out.push(QueueItem {
                id: ch.id.clone(),
                level: lv.id,
                kind: ItemKind::Challenge,
                lesson_kind: None,
                status: status(
                    ch.path.is_some(),
                    false,
                    &ch.engine.missing,
                    &ch.engine_gaps,
                ),
                missing: ch.engine.missing.clone(),
                gaps: ch.engine_gaps.clone(),
                prerequisites: ch.prerequisites.clone(),
                research: vec![],
            });
        }
    }
    out
}

/// Classify every item of `tree` (optionally one level), in `levels.json` order: per level, its
/// lessons, then its challenges. `Err` is the validation report when the curriculum cannot be
/// built (a blocking validation issue).
pub fn queue(
    tree: &ContentTree,
    level: Option<LevelId>,
    batch_size: Option<usize>,
) -> Result<Queue, Report> {
    let c = curriculum(tree)?;
    let items = items_of(&c, level);
    // Prerequisites are looked up over the whole tree, not only the filtered level.
    let authored: BTreeSet<String> = items_of(&c, None)
        .into_iter()
        .filter(|i| i.status == QueueStatus::Authored)
        .map(|i| i.id)
        .collect();
    let batches = batches(&items, &authored, batch_size);
    Ok(Queue { items, batches })
}

/// Group the eligible items in order. `None` or `Some(0)` puts every eligible item in one batch
/// (the CLI rejects 0 before calling).
fn batches(items: &[QueueItem], authored: &BTreeSet<String>, size: Option<usize>) -> Vec<Batch> {
    let eligible: Vec<&QueueItem> = items
        .iter()
        .filter(|i| i.status == QueueStatus::Eligible)
        .collect();
    if eligible.is_empty() {
        return vec![];
    }
    let size = size.filter(|n| *n > 0).unwrap_or(eligible.len());
    eligible
        .chunks(size)
        .enumerate()
        .map(|(n, chunk)| {
            let mut research_owners = BTreeMap::new();
            let mut prerequisite_stubs = BTreeMap::new();
            let mut earlier: BTreeSet<&str> = BTreeSet::new();
            for it in chunk {
                for r in &it.research {
                    research_owners
                        .entry(r.clone())
                        .or_insert_with(|| it.id.clone());
                }
                let stubs: Vec<String> = it
                    .prerequisites
                    .iter()
                    .filter(|p| !authored.contains(*p) && !earlier.contains(p.as_str()))
                    .cloned()
                    .collect();
                if !stubs.is_empty() {
                    prerequisite_stubs.insert(it.id.clone(), stubs);
                }
                earlier.insert(&it.id);
            }
            Batch {
                index: n + 1,
                items: chunk.iter().map(|i| i.id.clone()).collect(),
                research_owners,
                prerequisite_stubs,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_util::{edit_levels, good_tree};
    use crate::types::LevelId;
    use serde_json::{json, Value};

    fn add_stub(v: &mut Value, level: &str, id: &str, kind: &str, needs: Value) {
        add_stub_with(
            v,
            level,
            id,
            kind,
            needs,
            &["l0-fx-capacity"],
            &["fx-capacity"],
        );
    }

    fn add_stub_with(
        v: &mut Value,
        level: &str,
        id: &str,
        kind: &str,
        needs: Value,
        prerequisites: &[&str],
        research: &[&str],
    ) {
        v["roadmap"]["lessons"].as_array_mut().unwrap().push(json!({
            "id": id, "titleVi": "Bài thử", "titleEn": "A test lesson", "kind": kind,
            "minutes": 10, "difficulty": 1, "prerequisites": prerequisites,
            "concepts": ["x"], "research": research, "needs": needs
        }));
        let lv = v["levels"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|l| l["id"] == level)
            .unwrap();
        lv["lessons"].as_array_mut().unwrap().push(json!(id));
    }

    fn status(q: &Queue, id: &str) -> QueueStatus {
        q.items.iter().find(|i| i.id == id).unwrap().status
    }

    #[test]
    fn stub_needing_a_planned_component_waits() {
        let mut t = good_tree();
        edit_levels(&mut t, |v| {
            add_stub(
                v,
                "L0",
                "l0-fx-later",
                "experiment",
                json!({"components": ["client", "redis"]}),
            )
        });
        let q = queue(&t, None, None).unwrap();
        let it = q.items.iter().find(|i| i.id == "l0-fx-later").unwrap();
        assert_eq!(it.status, QueueStatus::WaitsPlanned);
        assert_eq!(it.missing, vec!["component:redis"]);
        assert!(it.gaps.is_empty());
    }

    #[test]
    fn stub_named_by_a_gap_waits_unless_reading() {
        let mut t = good_tree();
        edit_levels(&mut t, |v| {
            add_stub(
                v,
                "L0",
                "l0-fx-exp",
                "experiment",
                json!({"components": ["client"]}),
            );
            add_stub(v, "L0", "l0-fx-read", "reading", json!({}));
            v["engineGaps"]["fx-gap2"] =
                json!({"description": "x", "neededBy": ["l0-fx-exp", "l0-fx-read"]});
        });
        let q = queue(&t, None, None).unwrap();
        assert_eq!(status(&q, "l0-fx-exp"), QueueStatus::WaitsGap);
        assert_eq!(status(&q, "l0-fx-read"), QueueStatus::Eligible);
        let exp = q.items.iter().find(|i| i.id == "l0-fx-exp").unwrap();
        assert_eq!(exp.gaps, vec!["fx-gap2"]);
    }

    #[test]
    fn a_gap_wins_over_planned_names() {
        // l0-fx-planned needs redis (planned) and fx-gap names it.
        let q = queue(&good_tree(), None, None).unwrap();
        let it = q.items.iter().find(|i| i.id == "l0-fx-planned").unwrap();
        assert_eq!(it.status, QueueStatus::WaitsGap);
        assert_eq!(it.missing, vec!["component:redis"]);
        assert_eq!(it.gaps, vec!["fx-gap"]);
    }

    #[test]
    fn stub_with_available_needs_is_eligible() {
        let mut t = good_tree();
        edit_levels(&mut t, |v| {
            add_stub(
                v,
                "L0",
                "l0-fx-now",
                "experiment",
                json!({"components": ["client", "web-server"]}),
            )
        });
        let q = queue(&t, None, None).unwrap();
        assert_eq!(status(&q, "l0-fx-now"), QueueStatus::Eligible);
    }

    #[test]
    fn authored_items_are_authored_and_level_filter_applies() {
        let q = queue(&good_tree(), Some(LevelId::L0), None).unwrap();
        assert!(q.items.iter().all(|i| i.level == LevelId::L0));
        assert_eq!(status(&q, "l0-fx-capacity"), QueueStatus::Authored);
        assert_eq!(status(&q, "c-l0-fx-shop"), QueueStatus::Authored);
        let q1 = queue(&good_tree(), Some(LevelId::L1), None).unwrap();
        assert!(q1.items.is_empty());
    }

    #[test]
    fn order_follows_levels_json_lessons_then_challenges() {
        let q = queue(&good_tree(), None, None).unwrap();
        let ids: Vec<&str> = q.items.iter().map(|i| i.id.as_str()).collect();
        assert_eq!(
            ids,
            vec![
                "l0-fx-capacity",
                "l0-fx-reading",
                "l0-fx-planned",
                "c-l0-fx-shop"
            ]
        );
    }

    #[test]
    fn json_uses_kebab_case_statuses() {
        let q = queue(&good_tree(), None, None).unwrap();
        let v = serde_json::to_value(&q).unwrap();
        let s: Vec<&str> = v["items"]
            .as_array()
            .unwrap()
            .iter()
            .map(|i| i["status"].as_str().unwrap())
            .collect();
        assert_eq!(s, vec!["authored", "authored", "waits-gap", "authored"]);
    }

    fn five_eligible() -> crate::tree::ContentTree {
        let mut t = good_tree();
        edit_levels(&mut t, |v| {
            for n in 1..=5 {
                add_stub(v, "L0", &format!("l0-fx-e{n}"), "reading", json!({}));
            }
        });
        t
    }

    #[test]
    fn batches_follow_order_and_size() {
        let q = queue(&five_eligible(), None, Some(2)).unwrap();
        let b: Vec<Vec<&str>> = q
            .batches
            .iter()
            .map(|b| b.items.iter().map(String::as_str).collect())
            .collect();
        assert_eq!(
            b,
            vec![
                vec!["l0-fx-e1", "l0-fx-e2"],
                vec!["l0-fx-e3", "l0-fx-e4"],
                vec!["l0-fx-e5"]
            ]
        );
        assert_eq!(
            q.batches.iter().map(|b| b.index).collect::<Vec<_>>(),
            vec![1, 2, 3]
        );
    }

    #[test]
    fn no_size_or_zero_means_one_batch_and_none_eligible_means_no_batch() {
        assert_eq!(
            queue(&five_eligible(), None, None).unwrap().batches.len(),
            1
        );
        assert_eq!(
            queue(&five_eligible(), None, Some(0))
                .unwrap()
                .batches
                .len(),
            1
        );
        assert!(queue(&good_tree(), None, Some(3))
            .unwrap()
            .batches
            .is_empty());
    }

    #[test]
    fn the_first_item_listing_a_note_owns_it() {
        let q = queue(&five_eligible(), None, Some(2)).unwrap();
        assert_eq!(q.batches[0].research_owners["fx-capacity"], "l0-fx-e1");
        assert_eq!(q.batches[1].research_owners["fx-capacity"], "l0-fx-e3");
    }

    #[test]
    fn stub_prerequisites_not_written_before_the_item_are_listed() {
        let mut t = good_tree();
        edit_levels(&mut t, |v| {
            add_stub(v, "L0", "l0-fx-a", "reading", json!({}));
            // Earlier in the same batch: not a stub by the time b is written.
            add_stub_with(v, "L0", "l0-fx-b", "reading", json!({}), &["l0-fx-a"], &[]);
            // l0-fx-planned waits for a gap: a stub prerequisite.
            add_stub_with(
                v,
                "L0",
                "l0-fx-c",
                "reading",
                json!({}),
                &["l0-fx-planned", "l0-fx-capacity"],
                &[],
            );
            // l0-fx-a is in the previous batch when the size is 2... still a stub then.
            add_stub_with(v, "L0", "l0-fx-d", "reading", json!({}), &["l0-fx-a"], &[]);
        });
        let q = queue(&t, None, None).unwrap();
        let b = &q.batches[0];
        assert!(!b.prerequisite_stubs.contains_key("l0-fx-b"));
        assert_eq!(b.prerequisite_stubs["l0-fx-c"], vec!["l0-fx-planned"]);
        assert!(!b.prerequisite_stubs.contains_key("l0-fx-d"));
        let q2 = queue(&t, None, Some(2)).unwrap();
        assert_eq!(q2.batches[1].items, vec!["l0-fx-c", "l0-fx-d"]);
        assert_eq!(q2.batches[1].prerequisite_stubs["l0-fx-d"], vec!["l0-fx-a"]);
    }

    #[test]
    fn level_filter_still_sees_authored_prerequisites_of_other_levels() {
        let mut t = good_tree();
        edit_levels(&mut t, |v| {
            let mut l1 = v["levels"][0].clone();
            l1["id"] = json!("L1");
            l1["lessons"] = json!([]);
            l1["challenges"] = json!(["c-l1-fx-exit"]);
            l1["exitCheck"]["challenge"] = json!("c-l1-fx-exit");
            v["levels"].as_array_mut().unwrap().push(l1);
            v["roadmap"]["challenges"]
                .as_array_mut()
                .unwrap()
                .push(json!({
                    "id": "c-l1-fx-exit", "titleVi": "Thử", "titleEn": "Test",
                    "prerequisites": ["l0-fx-capacity"], "allowedKinds": ["client", "web-server"],
                    "workload": {"profile": "mixed", "baseRps": 100, "writeRatio": 0.1},
                    "goals": [{"id": "fast", "metric": "p95", "op": "<=", "value": 50}],
                    "modes": [{"id": "standard", "budgetPerMonth": 100}],
                    "briefVi": "Thử.", "briefEn": "Test."
                }));
            add_stub(v, "L1", "l1-fx-next", "reading", json!({}));
        });
        let q = queue(&t, Some(LevelId::L1), None).unwrap();
        let ids: Vec<&str> = q.items.iter().map(|i| i.id.as_str()).collect();
        assert_eq!(ids, vec!["l1-fx-next", "c-l1-fx-exit"]);
        assert_eq!(q.batches[0].items, vec!["l1-fx-next", "c-l1-fx-exit"]);
        assert!(q.batches[0].prerequisite_stubs.is_empty());
        assert_eq!(q.batches[0].research_owners["fx-capacity"], "l1-fx-next");
    }

    #[test]
    fn text_shows_batches_owners_and_stub_prerequisites() {
        let mut t = good_tree();
        edit_levels(&mut t, |v| {
            add_stub_with(
                v,
                "L0",
                "l0-fx-c",
                "reading",
                json!({}),
                &["l0-fx-planned"],
                &["fx-capacity"],
            );
        });
        let text = queue(&t, None, Some(4)).unwrap().to_text();
        assert!(text.contains("eligible l0-fx-c\n"), "{text}");
        assert!(text.contains("batch 1: l0-fx-c\n  research fx-capacity <- l0-fx-c\n  stub-prerequisites l0-fx-c: l0-fx-planned\n"), "{text}");
        assert!(
            text.ends_with(
                "5 items: 3 authored, 1 eligible, 0 waits-planned, 1 waits-gap; 1 batches\n"
            ),
            "{text}"
        );
    }
}
