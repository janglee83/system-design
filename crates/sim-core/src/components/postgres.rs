use super::{meta, num_or_zero, Capacity, ComponentMeta, ComponentModel, ConfigField, Role};
use crate::calibration::Calibration;
use crate::types::{EdgeKind, FaultKind, Node};

/// One primary (takes writes and reads) plus `readReplicas` read-only replicas.
/// `node.replicas` is ignored for this kind; use `readReplicas`.
pub struct Postgres;

impl Postgres {
    /// Capacity and price multiplier of the `size` tier (gap postgres-instance-size, R24):
    /// each step up doubles both; `medium` is the 1a instance.
    pub fn size_factor(node: &Node) -> f64 {
        match node
            .config
            .get("size")
            .and_then(crate::types::ConfigValue::as_str)
        {
            Some("small") => 0.5,
            Some("large") => 2.0,
            Some("xlarge") => 4.0,
            _ => 1.0,
        }
    }

    /// Validation limits this to 0..=5; the float-to-int cast saturates for anything larger.
    pub fn read_replicas(node: &Node) -> u32 {
        num_or_zero(node, "readReplicas", 0.0) as u32
    }
}

impl ComponentModel for Postgres {
    fn kind(&self) -> &'static str {
        "postgres"
    }
    fn meta(&self) -> ComponentMeta {
        meta(
            "postgres",
            "data",
            Role::Database,
            &[EdgeKind::Db],
            false,
            vec![
                ConfigField::integer("readReplicas", 0.0, 0.0, 5.0),
                ConfigField::choice("size", "medium", &["small", "medium", "large", "xlarge"]),
            ],
            &[
                FaultKind::DbOverloaded,
                FaultKind::DbPrimaryDown,
                FaultKind::DbReplicaDown,
                FaultKind::DbStalled,
            ],
        )
    }
    fn instances(&self, node: &Node) -> u32 {
        1u32.saturating_add(Self::read_replicas(node))
    }
    fn capacity_per_instance(&self, node: &Node, cal: &Calibration) -> Capacity {
        let f = Self::size_factor(node);
        // `medium` keeps the 1a arithmetic exactly (no multiplication by 1.0 reordering).
        let qps = if f == 1.0 {
            cal.pg_qps_per_instance
        } else {
            cal.pg_qps_per_instance * f
        };
        Capacity {
            rps: qps,
            service_ms: cal.pg_service_ms,
            max_queue: qps * cal.pg_queue_seconds,
            latency_knee: Some(cal.pg_max_utilization_for_latency),
        }
    }
    fn cost_per_month(&self, node: &Node, cal: &Calibration) -> f64 {
        let f = Self::size_factor(node);
        let unit = if f == 1.0 {
            cal.pg_cost_per_instance
        } else {
            cal.pg_cost_per_instance * f
        };
        unit * f64::from(self.instances(node))
    }
}
