//! `queue`: a message broker (plan 1b R8). It accepts messages into a backlog of at most
//! `maxDepth` per instance and answers the publisher at enqueue latency; the engine drains the
//! backlog to its consumers at most their free capacity each tick (`Routing::Queue`).

use super::state::{NodeState, StepCtx, CLASSES};
use super::{meta, num, Capacity, ComponentMeta, ComponentModel, ConfigField, Role};
use crate::calibration::{Calibration, TICK_MS};
use crate::types::{EdgeKind, FaultKind, Node, SimEvent};
use std::collections::BTreeMap;

const DEFAULT_MAX_DEPTH: f64 = 100_000.0;

pub struct Queue;

impl ComponentModel for Queue {
    fn kind(&self) -> &'static str {
        "queue"
    }
    fn meta(&self) -> ComponentMeta {
        meta(
            "queue",
            "data",
            Role::Queue,
            &[EdgeKind::Msg],
            false,
            vec![ConfigField::integer(
                "maxDepth",
                DEFAULT_MAX_DEPTH,
                1.0,
                10_000_000.0,
            )],
            &[FaultKind::BrokerDown],
        )
    }
    fn capacity_per_instance(&self, node: &Node, cal: &Calibration) -> Capacity {
        Capacity {
            rps: cal.queue_rps_per_instance,
            service_ms: cal.queue_service_ms,
            // For a queue this is the backlog it can hold, not a wait before service.
            max_queue: num(node, "maxDepth", DEFAULT_MAX_DEPTH),
            latency_knee: None,
        }
    }
    fn cost_per_month(&self, node: &Node, cal: &Calibration) -> f64 {
        cal.queue_cost_per_instance * f64::from(self.instances(node))
    }
    /// Accepts what fits in the backlog; the rest is refused (the publisher sees a rejection
    /// and the message is lost). Draining happens in the engine, which knows the consumers.
    fn step(&self, n: &mut NodeState, ctx: &mut StepCtx) {
        let arriving: f64 = n.inflow.iter().sum();
        let instances = f64::from(n.instances_up);
        let per_tick = n.cap.rps * instances * TICK_MS / 1000.0;
        let room = (n.cap.max_queue * instances - n.queue).max(0.0);
        // A broker also caps how fast it takes messages in.
        let accepted = arriving.min(room).min(per_tick);
        let rejected = arriving - accepted;
        n.queue += accepted;
        n.rejected = rejected;
        n.busy = if per_tick > 0.0 {
            (arriving / per_tick).min(1.0)
        } else {
            0.0
        };
        n.wait_ms = 0.0;
        n.lat_ms = n.cap.service_ms;
        let frac = if arriving > 0.0 {
            rejected / arriving
        } else {
            0.0
        };
        n.fail_reject = [frac; CLASSES];
        n.served = [0.0; CLASSES];
        n.lost_messages += rejected;
        if rejected > 0.0 && !n.overload_reported {
            n.overload_reported = true;
            let mut params = BTreeMap::new();
            params.insert("depth".to_string(), n.queue);
            ctx.events.push(SimEvent {
                at_ms: ctx.now_ms as u32,
                node: Some(n.id.clone()),
                code: "queue.full".into(),
                params,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backlog_limit_and_cost() {
        let cal = Calibration::default();
        let n = crate::test_util::node("q", "queue", 2, &[("maxDepth", 500.0)]);
        assert_eq!(Queue.capacity_per_instance(&n, &cal).max_queue, 500.0);
        assert_eq!(Queue.cost_per_month(&n, &cal), 30.0);
        assert_eq!(Queue.meta().accepts, vec![EdgeKind::Msg]);
    }
}
