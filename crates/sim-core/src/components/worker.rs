//! `worker`: background compute that takes jobs from a queue (`msg` edges) or, called
//! synchronously, over `http`. Sized in vCPUs like the web tier, priced the same way.

use super::{meta, num, Capacity, ComponentMeta, ComponentModel, ConfigField, Role};
use crate::calibration::Calibration;
use crate::types::{EdgeKind, FaultKind, Node};

const DEFAULT_CPU: f64 = 1.0;

pub struct Worker;

impl ComponentModel for Worker {
    fn kind(&self) -> &'static str {
        "worker"
    }
    fn meta(&self) -> ComponentMeta {
        meta(
            "worker",
            "compute",
            Role::Service,
            &[EdgeKind::Msg, EdgeKind::Http],
            false,
            [
                ConfigField::integer("cpu", DEFAULT_CPU, 1.0, 16.0),
                ConfigField::number(super::ROUTE_SHARE, 0.0, 0.0, 1.0),
            ]
            .into_iter()
            .chain(super::autoscale_fields())
            .collect(),
            &[FaultKind::InstanceDown, FaultKind::InstanceSlow],
        )
    }
    fn capacity_per_instance(&self, node: &Node, cal: &Calibration) -> Capacity {
        let rps = cal.worker_jobs_per_vcpu * num(node, "cpu", DEFAULT_CPU);
        Capacity {
            rps,
            service_ms: cal.worker_service_ms,
            max_queue: rps * cal.worker_queue_seconds,
            latency_knee: None,
        }
    }
    fn cost_per_month(&self, node: &Node, cal: &Calibration) -> f64 {
        let extra = (num(node, "cpu", DEFAULT_CPU) - 1.0).max(0.0);
        (cal.web_cost_per_vcpu + cal.web_cost_per_extra_vcpu * extra)
            * f64::from(self.instances(node))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capacity_scales_with_cpu_and_cost_matches_the_web_tier() {
        let cal = Calibration::default();
        let n = crate::test_util::node("w", "worker", 2, &[("cpu", 2.0)]);
        assert_eq!(Worker.capacity_per_instance(&n, &cal).rps, 400.0);
        assert_eq!(Worker.cost_per_month(&n, &cal), 2.0 * 50.0);
        assert!(Worker.meta().accepts.contains(&EdgeKind::Msg));
    }
}
