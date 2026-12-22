//! `kv-store`: a partitioned key-value database. `replicas` is the node count; every key is
//! copied to the other nodes, so data stays available while one node is up, and capacity
//! scales with the nodes up. No auto-increment (the `db-sequence` id generator fails on it).

use super::{meta, Capacity, ComponentMeta, ComponentModel, Role};
use crate::calibration::Calibration;
use crate::types::{EdgeKind, FaultKind, Node};

pub struct KvStore;

impl ComponentModel for KvStore {
    fn kind(&self) -> &'static str {
        "kv-store"
    }
    fn meta(&self) -> ComponentMeta {
        meta(
            "kv-store",
            "data",
            Role::Database,
            &[EdgeKind::Db],
            false,
            vec![],
            &[FaultKind::KvNodeDown],
        )
    }
    fn capacity_per_instance(&self, _node: &Node, cal: &Calibration) -> Capacity {
        Capacity {
            rps: cal.kv_ops_per_node,
            service_ms: cal.kv_service_ms,
            max_queue: cal.kv_ops_per_node * cal.kv_queue_seconds,
            latency_knee: None,
        }
    }
    fn cost_per_month(&self, node: &Node, cal: &Calibration) -> f64 {
        cal.kv_cost_per_node * f64::from(self.instances(node))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capacity_and_cost_follow_the_node_count() {
        let cal = Calibration::default();
        let n = crate::test_util::node("kv", "kv-store", 3, &[]);
        assert_eq!(KvStore.instances(&n), 3);
        assert_eq!(KvStore.cost_per_month(&n, &cal), 3.0 * cal.kv_cost_per_node);
        assert_eq!(
            KvStore.capacity_per_instance(&n, &cal).rps,
            cal.kv_ops_per_node
        );
        assert!(KvStore.meta().faults.contains(&FaultKind::KvNodeDown));
    }
}
