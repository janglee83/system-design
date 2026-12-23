//! `third-party`: someone else's API your services call (payments, email, SMS). It answers
//! with a fixed internet latency, refuses calls beyond the account's rate limit (no queue),
//! and is the target of `third-party-down` and `third-party-slow` (plan 1b R11).

use super::{meta, Capacity, ComponentMeta, ComponentModel, Role};
use crate::calibration::Calibration;
use crate::types::{EdgeKind, FaultKind, Node};

pub struct ThirdParty;

impl ComponentModel for ThirdParty {
    fn kind(&self) -> &'static str {
        "third-party"
    }
    fn meta(&self) -> ComponentMeta {
        meta(
            "third-party",
            "general",
            Role::External,
            &[EdgeKind::Http],
            false,
            vec![],
            &[FaultKind::ThirdPartyDown, FaultKind::ThirdPartySlow],
        )
    }
    fn capacity_per_instance(&self, _node: &Node, cal: &Calibration) -> Capacity {
        Capacity {
            rps: cal.tp_rps_limit,
            service_ms: cal.tp_service_ms,
            max_queue: 0.0,
            latency_knee: None,
        }
    }
    fn cost_per_month(&self, node: &Node, cal: &Calibration) -> f64 {
        cal.tp_cost_per_month * f64::from(self.instances(node))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn external_api_has_no_queue_and_takes_both_faults() {
        let cal = Calibration::default();
        let n = crate::test_util::node("pay", "third-party", 1, &[]);
        let cap = ThirdParty.capacity_per_instance(&n, &cal);
        assert_eq!(
            (cap.rps, cap.service_ms, cap.max_queue),
            (2_000.0, 120.0, 0.0)
        );
        assert_eq!(
            ThirdParty.meta().faults,
            vec![FaultKind::ThirdPartyDown, FaultKind::ThirdPartySlow]
        );
    }
}
