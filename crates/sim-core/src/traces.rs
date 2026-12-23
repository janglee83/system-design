//! Sampled request traces: every Nth tick one virtual request walks the graph using that
//! tick's queue state. Uses its own PRNG stream so traffic numbers never depend on sampling.

use crate::components::{Routing, CLASSES, R, S, W};
use crate::engine::{Engine, StageKind};
use crate::types::{RequestClass, Trace, TraceAction, TraceOutcome, TraceStep};

fn class_index(c: RequestClass) -> usize {
    match c {
        RequestClass::Read => R,
        RequestClass::Write => W,
        RequestClass::Static => S,
    }
}

impl Engine<'_> {
    pub(crate) fn sample_trace(&mut self) {
        let Some(&client) = self.clients_slice().first() else {
            return;
        };
        let inflow = self.nodes[client].inflow;
        let generated: f64 = inflow[R] + inflow[W] + inflow[S];
        if generated <= 0.0 {
            return;
        }
        let start = self.now_ms;
        let write_ratio = self.input.workload.write_ratio;
        let mut class = if self.trace_rng.next_f64() < write_ratio {
            RequestClass::Write
        } else {
            RequestClass::Read
        };
        if class == RequestClass::Read
            && self.static_share > 0.0
            && self.trace_rng.next_f64() < self.static_share
        {
            class = RequestClass::Static;
        }

        let mut t = start;
        let mut steps = vec![TraceStep {
            t_ms: t,
            node_id: self.nodes[client].id.clone(),
            action: TraceAction::Send,
            wait_ms: 0.0,
            service_ms: 0.0,
        }];
        let outcome = self.walk(client, class_index(class), &mut t, &mut steps);

        let latency = t - start;
        let outcome = if outcome == TraceOutcome::Delivered && latency > self.timeout_ms() {
            TraceOutcome::Timeout
        } else {
            outcome
        };
        let id = self.traces.len() as u32;
        self.traces.push(Trace {
            id,
            class,
            start_ms: start,
            latency_ms: latency,
            outcome,
            steps,
        });
    }

    /// Walks one request from node `at` through its stages (one target per stage), depth
    /// first. A node with one stage behaves exactly like the 1a linear walk.
    fn walk(
        &mut self,
        at: usize,
        k: usize,
        t: &mut f64,
        steps: &mut Vec<TraceStep>,
    ) -> TraceOutcome {
        debug_assert!(k < CLASSES);
        let stages = self.tick_stages[at].clone();
        let hops: Vec<_> = stages.into_iter().filter(|s| s.frac[k] > 0.0).collect();
        // The node has served; an open or half-open circuit breaker fails its
        // downstream calls fast (R14).
        if let (Some(b), false) = (&self.nodes[at].breaker, hops.is_empty()) {
            let pass = b.pass(&self.cal);
            if pass < 1.0 && self.trace_rng.next_f64() >= pass {
                steps.push(TraceStep {
                    t_ms: *t,
                    node_id: self.nodes[at].id.clone(),
                    action: TraceAction::Open,
                    wait_ms: 0.0,
                    service_ms: 0.0,
                });
                return TraceOutcome::Rejected;
            }
        }

        // After a cache stage: a failed lookup always falls through; an answered one goes on
        // only on a miss (review fix: the miss roll depends on the lookup).
        let mut lookup: Option<(bool, f64)> = None;
        if hops.is_empty() {
            return match self.nodes[at].routing {
                Routing::Client | Routing::Split => TraceOutcome::Unreachable,
                _ => TraceOutcome::Delivered,
            };
        }
        for st in hops {
            // A stage only part of the class passes (cache misses): roll whether this one does.
            if st.frac[k] < 1.0 {
                let pass = match lookup.take() {
                    Some((false, _)) => 1.0,
                    Some((true, hit_ratio)) => 1.0 - hit_ratio,
                    None => st.frac[k],
                };
                if self.trace_rng.next_f64() >= pass {
                    continue;
                }
            }
            let pick = if st.targets.windows(2).all(|w| w[0].2 == w[1].2) {
                self.trace_rng.next_u32() as usize % st.targets.len()
            } else {
                let roll = self.trace_rng.next_f64();
                let mut acc = 0.0;
                st.targets
                    .iter()
                    .position(|&(_, _, w)| {
                        acc += w;
                        roll < acc
                    })
                    .unwrap_or(st.targets.len() - 1)
            };
            let (next, kind, _) = st.targets[pick];
            *t += self.cal.edge_delay_ms(kind);
            let n = &self.nodes[next];
            let (down, reject) = (n.fail_down[k], n.fail_reject[k]);
            let roll_down = self.trace_rng.next_f64();
            let roll_reject = self.trace_rng.next_f64();
            if roll_down < down || roll_reject < reject {
                let action = if roll_down < down {
                    TraceAction::Down
                } else if roll_reject < n.throttle {
                    TraceAction::Throttle
                } else {
                    TraceAction::Reject
                };
                steps.push(TraceStep {
                    t_ms: *t,
                    node_id: n.id.clone(),
                    action,
                    wait_ms: 0.0,
                    service_ms: 0.0,
                });
                // A failed cache lookup falls through to the next stage.
                if st.kind == StageKind::Cache {
                    lookup = Some((false, 0.0));
                    continue;
                }
                return if action == TraceAction::Down {
                    TraceOutcome::Unreachable
                } else {
                    TraceOutcome::Rejected
                };
            }
            let service = (n.lat_ms - n.wait_ms).max(0.0);
            steps.push(TraceStep {
                t_ms: *t,
                node_id: n.id.clone(),
                action: TraceAction::Serve,
                wait_ms: n.wait_ms,
                service_ms: service,
            });
            *t += n.lat_ms;
            if st.kind == StageKind::Cache {
                lookup = Some((true, n.hit_ratio()));
                continue;
            }
            let outcome = self.walk(next, k, t, steps);
            if outcome != TraceOutcome::Delivered {
                return outcome;
            }
        }
        TraceOutcome::Delivered
    }
}
#[cfg(test)]
mod tests {
    use crate::simulate;
    use crate::test_util::{edge, graph, input, node, web_tier};
    use crate::types::*;

    #[test]
    fn about_300_traces_starting_at_the_client() {
        let r = simulate(&input(web_tier(2, 2), 2_000.0)).unwrap();
        assert!((250..=350).contains(&r.traces.len()), "{}", r.traces.len());
        for (k, t) in r.traces.iter().enumerate() {
            assert_eq!(t.id, k as u32);
            assert_eq!(t.steps[0].node_id, "users");
            assert_eq!(t.steps[0].action, TraceAction::Send);
            assert!(t.latency_ms >= 0.0);
        }
        assert!(r
            .traces
            .iter()
            .all(|t| t.outcome == TraceOutcome::Delivered));
        let last = r.traces[0].steps.last().unwrap();
        assert_eq!(last.node_id, "web");
        assert_eq!(last.action, TraceAction::Serve);
    }

    #[test]
    fn overloaded_server_produces_rejected_traces_with_waiting_time() {
        let g = graph(
            vec![
                node("users", "client", 1, &[]),
                node("web", "web-server", 1, &[]),
            ],
            vec![edge("users", "web", EdgeKind::Http)],
        );
        let mut i = input(g, 8_000.0);
        i.workload.surge = Some(Surge {
            factor: 3.0,
            at_ms: 2_000,
            duration_ms: 6_000,
        });
        let r = simulate(&i).unwrap();
        assert!(r.traces.iter().any(|t| t.outcome == TraceOutcome::Rejected));
        let slow = r
            .traces
            .iter()
            .filter(|t| t.outcome == TraceOutcome::Delivered)
            .map(|t| t.latency_ms);
        assert!(
            slow.fold(0.0_f64, f64::max) > 100.0,
            "some delivered request waited in the queue"
        );
        let waited = r
            .traces
            .iter()
            .flat_map(|t| &t.steps)
            .any(|s| s.wait_ms > 50.0);
        assert!(waited);
    }

    #[test]
    fn balancer_with_no_children_gives_unreachable_traces() {
        let g = graph(
            vec![node("users", "client", 1, &[]), node("lb", "lb", 2, &[])],
            vec![edge("users", "lb", EdgeKind::Http)],
        );
        let r = simulate(&input(g, 1_000.0)).unwrap();
        assert!(!r.traces.is_empty());
        assert!(r
            .traces
            .iter()
            .all(|t| t.outcome == TraceOutcome::Unreachable));
    }

    #[test]
    fn no_traffic_means_no_traces() {
        assert!(simulate(&input(web_tier(1, 1), 0.0))
            .unwrap()
            .traces
            .is_empty());
    }

    #[test]
    fn traces_do_not_change_traffic_metrics_between_runs() {
        let i = input(web_tier(2, 3), 5_000.0);
        let a = simulate(&i).unwrap();
        let b = simulate(&i).unwrap();
        assert_eq!(a.traces, b.traces);
        assert_eq!(a.metrics, b.metrics);
    }
}
