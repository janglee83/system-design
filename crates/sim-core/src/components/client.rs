use super::{meta, Capacity, ComponentMeta, ComponentModel, ConfigField, Role};
use crate::calibration::Calibration;
use crate::types::Node;

pub struct Client;

impl ComponentModel for Client {
    fn kind(&self) -> &'static str {
        "client"
    }
    fn meta(&self) -> ComponentMeta {
        meta(
            "client",
            "general",
            Role::Client,
            &[],
            false,
            vec![
                ConfigField::integer("retries", 0.0, 0.0, 5.0),
                ConfigField::choice("retryBackoff", "exponential", &["fixed", "exponential"]),
                ConfigField::toggle("keepAlive", true),
            ],
            &[],
        )
    }
    fn capacity_per_instance(&self, _node: &Node, _cal: &Calibration) -> Capacity {
        Capacity {
            rps: f64::INFINITY,
            service_ms: 0.0,
            max_queue: 0.0,
            latency_knee: None,
        }
    }
    fn cost_per_month(&self, _node: &Node, _cal: &Calibration) -> f64 {
        0.0
    }
}
