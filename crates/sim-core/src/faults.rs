//! Fault injection. Faults fire at the first tick whose start time is >= atMs.

use crate::capabilities::SUPPORTED_FAULTS;
use crate::components::Role;
use crate::engine::Engine;
use crate::types::{Fault, FaultKind, SimEvent};
use std::collections::BTreeMap;

pub(crate) struct FaultQueue {
    /// Sorted descending so `due` can pop from the end.
    pending: Vec<Fault>,
}

impl FaultQueue {
    pub fn new(faults: &[Fault]) -> Self {
        let mut pending = faults.to_vec();
        pending.sort_by(|a, b| {
            (b.at_ms, b.kind, b.target.as_deref()).cmp(&(a.at_ms, a.kind, a.target.as_deref()))
        });
        FaultQueue { pending }
    }

    pub fn due(&mut self, now_ms: f64) -> Vec<Fault> {
        let mut out = Vec::new();
        while let Some(f) = self.pending.last() {
            if f64::from(f.at_ms) <= now_ms {
                out.push(self.pending.pop().expect("checked"));
            } else {
                break;
            }
        }
        out
    }
}

fn event(at_ms: f64, node: Option<&str>, code: &str, params: &[(&str, f64)]) -> SimEvent {
    SimEvent {
        at_ms: at_ms as u32,
        node: node.map(String::from),
        code: code.into(),
        params: params
            .iter()
            .map(|(k, v)| (k.to_string(), *v))
            .collect::<BTreeMap<_, _>>(),
    }
}

impl Engine<'_> {
    pub(crate) fn apply_due_faults(&mut self) {
        let now = self.now_ms;

        // Finish pending database promotions first.
        for n in &mut self.nodes {
            if let Some(at) = n.promote_at_ms {
                if at <= now {
                    n.promote_at_ms = None;
                    n.primary_up = true;
                    self.events.push(event(at, Some(&n.id), "db.promoted", &[]));
                }
            }
        }

        for f in self.fault_queue.due(now) {
            self.apply_fault(&f);
        }
    }

    /// A node the fault can hit: its kind lists the fault (`ComponentMeta.faults`, plan 1b
    /// R3) and it still has something to lose.
    fn eligible(&self, i: usize, kind: FaultKind) -> bool {
        let n = &self.nodes[i];
        self.models[i].meta().faults.contains(&kind)
            && n.instances_up > 0
            && (n.role != Role::Database || n.primary_up)
            // A replica to lose: the primary plus at least one more instance.
            && (kind != FaultKind::DbReplicaDown || n.instances_up >= 2)
    }

    fn pick_target(&mut self, f: &Fault) -> Option<usize> {
        match &f.target {
            Some(id) => {
                (0..self.nodes.len()).find(|&i| &self.nodes[i].id == id && self.eligible(i, f.kind))
            }
            None => {
                let candidates: Vec<usize> = (0..self.nodes.len())
                    .filter(|&i| self.eligible(i, f.kind))
                    .collect();
                if candidates.is_empty() {
                    None
                } else {
                    Some(candidates[self.fault_rng.next_u32() as usize % candidates.len()])
                }
            }
        }
    }

    fn apply_fault(&mut self, f: &Fault) {
        let now = self.now_ms;
        if f.kind == FaultKind::TrafficSurge3x {
            self.rate_multiplier *= 3.0;
            self.events
                .push(event(now, None, "fault.traffic-surge", &[("factor", 3.0)]));
            return;
        }
        if !SUPPORTED_FAULTS.contains(&f.kind) {
            self.events
                .push(event(now, f.target.as_deref(), "fault.unsupported", &[]));
            return;
        }
        let Some(i) = self.pick_target(f) else {
            self.events
                .push(event(now, f.target.as_deref(), "fault.no-target", &[]));
            return;
        };
        self.hit(i, f.kind);
    }

    /// Applies a node fault to node `i` (already checked to be a valid target).
    fn hit(&mut self, i: usize, kind: FaultKind) {
        let now = self.now_ms;
        let failover_ms = self.cal.pg_failover_ms;
        let slow_factor = self.cal.third_party_slow_factor;
        let n = &mut self.nodes[i];
        match kind {
            FaultKind::DbOverloaded => {
                // Runaway work keeps this share of the capacity for the rest of the run.
                let share = self.cal.db_overload_share;
                if !n.degraded {
                    n.degraded = true;
                    n.cap.rps *= 1.0 - share;
                }
                self.events.push(event(
                    now,
                    Some(&n.id),
                    "db.overloaded",
                    &[("share", share)],
                ));
                return;
            }
            FaultKind::DbStalled => {
                let until = now + self.cal.db_stall_ms;
                n.stall_until = Some(n.stall_until.map_or(until, |u| u.max(until)));
                self.events.push(event(
                    now,
                    Some(&n.id),
                    "db.stalled",
                    &[("ms", self.cal.db_stall_ms)],
                ));
                return;
            }
            _ => {}
        }
        if kind == FaultKind::InstanceSlow {
            n.slow = (n.slow + 1).min(n.instances_up);
            let slow = f64::from(n.slow);
            self.events
                .push(event(now, Some(&n.id), "instance.slow", &[("slow", slow)]));
            return;
        }
        if kind == FaultKind::ThirdPartySlow {
            // The provider keeps answering, only slower (R10). A second slow fault on the
            // same provider changes nothing (it is already degraded).
            if n.degraded {
                return;
            }
            n.degraded = true;
            n.cap.service_ms *= slow_factor;
            self.events.push(event(
                now,
                Some(&n.id),
                "third-party.slow",
                &[("factor", slow_factor)],
            ));
            return;
        }
        // A managed bucket or an external API fails as a whole; every other kind loses one
        // instance.
        if matches!(
            kind,
            FaultKind::ObjectStorageDown | FaultKind::ThirdPartyDown
        ) {
            n.instances_up = 0;
        } else {
            n.instances_up -= 1;
        }
        let remaining = f64::from(n.instances_up);
        if kind == FaultKind::InstanceDown && n.detect_ms > 0.0 {
            // Balancers keep sending to the lost instance until their checks notice (R20).
            n.undetected.push(now + n.detect_ms);
        }
        let code = match kind {
            FaultKind::InstanceDown => "instance.down",
            FaultKind::LbNodeDown => "lb.node-down",
            FaultKind::CacheDown => "cache.down",
            FaultKind::KvNodeDown => "kv.node-down",
            FaultKind::ObjectStorageDown => "object-storage.down",
            FaultKind::ThirdPartyDown => "third-party.down",
            FaultKind::BrokerDown => {
                if n.instances_up == 0 && n.queue > 0.0 {
                    // The last broker took its backlog with it.
                    let lost = n.queue;
                    n.lost_messages += lost;
                    n.queue = 0.0;
                    self.events.push(event(
                        now,
                        Some(&n.id),
                        "queue.backlog-lost",
                        &[("messages", lost)],
                    ));
                }
                "broker.down"
            }
            FaultKind::DbPrimaryDown => {
                n.primary_up = false;
                self.events.push(event(
                    now,
                    Some(&n.id),
                    "db.primary-down",
                    &[("replicas", remaining)],
                ));
                if n.instances_up > 0 {
                    n.promote_at_ms = Some(now + failover_ms);
                } else {
                    self.events
                        .push(event(now, Some(&n.id), "db.no-replica", &[]));
                }
                return;
            }
            // Handled before this match (no instance is lost), or not node faults at all.
            FaultKind::TrafficSurge3x | FaultKind::InstanceSlow | FaultKind::ThirdPartySlow => {
                return
            }
            // Not applied yet: SUPPORTED_FAULTS keeps them out of hit().
            FaultKind::DbReplicaDown => "db.replica-down",
            FaultKind::DbOverloaded | FaultKind::DbStalled => return,
        };
        self.events
            .push(event(now, Some(&n.id), code, &[("remaining", remaining)]));
    }
}

#[cfg(test)]
mod tests {
    use crate::simulate;
    use crate::test_util::{edge, input, node, web_tier};
    use crate::types::*;

    fn with_pg(read_replicas: f64) -> Graph {
        let mut g = web_tier(2, 3);
        g.nodes.push(node(
            "pg",
            "postgres",
            1,
            &[("readReplicas", read_replicas)],
        ));
        g.edges.push(edge("web", "pg", EdgeKind::Db));
        g
    }

    fn fault(kind: FaultKind, target: Option<&str>, at_ms: u32) -> Fault {
        Fault {
            kind,
            target: target.map(String::from),
            at_ms,
        }
    }

    fn codes(r: &SimResult) -> Vec<&str> {
        r.events.iter().map(|e| e.code.as_str()).collect()
    }

    #[test]
    fn losing_the_only_database_breaks_most_requests() {
        let mut i = input(with_pg(0.0), 2_000.0);
        i.faults = vec![fault(FaultKind::DbPrimaryDown, Some("pg"), 3_000)];
        let r = simulate(&i).unwrap();
        assert!(r.metrics.availability < 0.75, "{:?}", r.metrics);
        assert!(codes(&r).contains(&"db.primary-down"));
        assert!(codes(&r).contains(&"db.no-replica"));
    }

    #[test]
    fn a_read_replica_is_promoted_after_failover() {
        let mut i = input(with_pg(1.0), 2_000.0);
        i.faults = vec![fault(FaultKind::DbPrimaryDown, Some("pg"), 3_000)];
        let r = simulate(&i).unwrap();
        assert!(r.metrics.availability > 0.95, "{:?}", r.metrics);
        let promoted = r
            .events
            .iter()
            .find(|e| e.code == "db.promoted")
            .expect("promotion event");
        assert_eq!(promoted.at_ms, 3_600);
    }

    #[test]
    fn redundant_web_tier_survives_losing_one_instance() {
        let mut i = input(web_tier(2, 2), 2_000.0);
        i.faults = vec![fault(FaultKind::InstanceDown, Some("web"), 3_000)];
        let r = simulate(&i).unwrap();
        assert!(r.metrics.availability > 0.99, "{:?}", r.metrics);
        assert!(codes(&r).contains(&"instance.down"));
    }

    #[test]
    fn single_web_instance_down_makes_requests_unreachable() {
        let mut i = input(web_tier(2, 1), 2_000.0);
        i.faults = vec![fault(FaultKind::InstanceDown, None, 3_000)]; // auto-picks "web"
        let m = simulate(&i).unwrap().metrics;
        assert!(m.availability < 0.75, "{m:?}");
        assert!(m.requests_unreachable > 0.0);
    }

    #[test]
    fn traffic_surge_fault_triples_load_from_its_start() {
        let mut i = input(web_tier(2, 5), 1_000.0);
        i.faults = vec![fault(FaultKind::TrafficSurge3x, None, 3_000)];
        let m = simulate(&i).unwrap().metrics;
        // 3 s at 1,000 rps + 7 s at 3,000 rps = 24,000 requests.
        assert!(
            (m.requests_total - 24_000.0).abs() < 800.0,
            "{}",
            m.requests_total
        );
    }

    #[test]
    fn lb_node_down_reduces_balancer_instances() {
        let mut i = input(web_tier(1, 2), 2_000.0);
        i.faults = vec![fault(FaultKind::LbNodeDown, Some("lb"), 3_000)];
        let r = simulate(&i).unwrap();
        assert!(codes(&r).contains(&"lb.node-down"));
        assert!(r.metrics.availability < 0.75, "single LB replica lost");
    }

    // Review focus 4: bad targets never panic.
    #[test]
    fn missing_or_mismatched_targets_are_ignored_with_an_event() {
        let mut i = input(with_pg(0.0), 1_000.0);
        i.faults = vec![
            fault(FaultKind::InstanceDown, Some("ghost"), 1_000),
            fault(FaultKind::DbPrimaryDown, Some("web"), 1_000),
        ];
        let r = simulate(&i).unwrap();
        assert_eq!(
            codes(&r)
                .iter()
                .filter(|c| **c == "fault.no-target")
                .count(),
            2
        );
        assert!(r.metrics.availability > 0.999);
    }

    #[test]
    fn a_fault_with_no_matching_kind_in_the_design_is_skipped() {
        let mut i = input(web_tier(2, 2), 1_000.0);
        i.faults = vec![fault(FaultKind::DbStalled, None, 1_000)];
        let r = simulate(&i).unwrap();
        assert!(codes(&r).contains(&"fault.no-target"));
        assert!(r.metrics.availability > 0.999);
    }

    #[test]
    fn replica_down_needs_a_replica_and_stall_resumes() {
        let mut i = input(with_pg(0.0), 1_000.0);
        i.faults = vec![fault(FaultKind::DbReplicaDown, Some("pg"), 1_000)];
        assert!(codes(&simulate(&i).unwrap()).contains(&"fault.no-target"));
        let mut i = input(with_pg(1.0), 1_000.0);
        i.faults = vec![
            fault(FaultKind::DbReplicaDown, Some("pg"), 1_000),
            fault(FaultKind::DbStalled, Some("pg"), 2_000),
        ];
        let r = simulate(&i).unwrap();
        let c = codes(&r);
        assert!(c.contains(&"db.replica-down") && c.contains(&"db.stalled"));
        let resumed = r.events.iter().find(|e| e.code == "db.resumed").unwrap();
        assert_eq!(resumed.at_ms, 5_000);
    }

    #[test]
    fn fault_order_in_input_does_not_matter() {
        let a = fault(FaultKind::InstanceDown, None, 2_000);
        let b = fault(FaultKind::DbPrimaryDown, None, 2_000);
        let mut i1 = input(with_pg(1.0), 2_000.0);
        i1.faults = vec![a.clone(), b.clone()];
        let mut i2 = i1.clone();
        i2.faults = vec![b, a];
        assert_eq!(simulate(&i1).unwrap(), simulate(&i2).unwrap());
    }
}
