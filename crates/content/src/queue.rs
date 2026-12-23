//! `content queue`: which roadmap stubs can be written on today's engine, grouped into batches.
//! A view over `curriculum()`, so readiness is computed in one place. See
//! docs/superpowers/specs/2026-12-21-content-workflow-design.md §4.1 and §5.1.

use crate::curriculum::{curriculum, Curriculum};
use crate::report::{ItemKind, Report};
use crate::tree::ContentTree;
use crate::types::{LessonKind, LevelId};
use serde::{Deserialize, Serialize};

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
    let _ = batch_size;
    let c = curriculum(tree)?;
    Ok(Queue {
        items: items_of(&c, level),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_util::{edit_levels, good_tree};
    use crate::types::LevelId;
    use serde_json::{json, Value};

    fn add_stub(v: &mut Value, level: &str, id: &str, kind: &str, needs: Value) {
        v["roadmap"]["lessons"].as_array_mut().unwrap().push(json!({
            "id": id, "titleVi": "Bài thử", "titleEn": "A test lesson", "kind": kind,
            "minutes": 10, "difficulty": 1, "prerequisites": ["l0-fx-capacity"],
            "concepts": ["x"], "research": ["fx-capacity"], "needs": needs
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
}
