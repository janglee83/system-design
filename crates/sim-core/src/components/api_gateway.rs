//! `api-gateway`: the public front door for an API. Like a balancer it spreads requests over
//! its http children, but by route: each child's `routeShare` is the share of API calls its
//! paths receive (plan 1b R24). Children that all leave `routeShare` at 0 share equally.

use super::{meta, Capacity, ComponentMeta, ComponentModel, ConfigField, Role};
use crate::calibration::Calibration;
use crate::types::{EdgeKind, FaultKind, Node};

pub struct ApiGateway;

impl ComponentModel for ApiGateway {
    fn kind(&self) -> &'static str {
        "api-gateway"
    }
    fn meta(&self) -> ComponentMeta {
        meta(
            "api-gateway",
            "general",
            Role::Balancer,
            &[EdgeKind::Http],
            true,
            vec![
                ConfigField::toggle("circuitBreaker", false),
                super::rate_limit_field(),
            ],
            &[FaultKind::LbNodeDown],
        )
    }
    fn capacity_per_instance(&self, _node: &Node, cal: &Calibration) -> Capacity {
        Capacity {
            rps: cal.gw_rps_per_replica,
            service_ms: cal.gw_service_ms,
            max_queue: cal.gw_rps_per_replica * cal.gw_queue_seconds,
            latency_knee: Some(cal.lb_max_utilization_for_latency),
        }
    }
    fn cost_per_month(&self, node: &Node, cal: &Calibration) -> f64 {
        cal.gw_cost_per_replica * f64::from(self.instances(node))
    }
}

/// Weights for a gateway's up children from their route shares; equal when all are 0.
pub fn route_weights(shares: &[f64]) -> Vec<f64> {
    let total: f64 = shares.iter().sum();
    if total > 0.0 {
        shares.iter().map(|s| s / total).collect()
    } else {
        vec![1.0 / shares.len() as f64; shares.len()]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn route_shares_normalise_and_zero_means_equal() {
        assert_eq!(route_weights(&[0.8, 0.2]), vec![0.8, 0.2]);
        assert_eq!(route_weights(&[3.0, 1.0]), vec![0.75, 0.25]);
        assert_eq!(route_weights(&[0.0, 0.0]), vec![0.5, 0.5]);
        assert!(ApiGateway.meta().is_entry);
    }
}
