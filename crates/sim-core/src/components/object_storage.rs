//! `object-storage`: a managed bucket for files (photos, video, static assets). Services send
//! static requests to it (`storage` stage, plan 1b R9); a CDN can use it as its origin. An
//! `object-storage-down` fault is a regional outage: the whole bucket stops answering.

use super::{meta, Capacity, ComponentMeta, ComponentModel, Role};
use crate::calibration::Calibration;
use crate::types::{EdgeKind, FaultKind, Node};

pub struct ObjectStorage;

impl ComponentModel for ObjectStorage {
    fn kind(&self) -> &'static str {
        "object-storage"
    }
    fn meta(&self) -> ComponentMeta {
        meta(
            "object-storage",
            "data",
            Role::Storage,
            &[EdgeKind::Http],
            false,
            vec![],
            &[FaultKind::ObjectStorageDown],
        )
    }
    fn capacity_per_instance(&self, _node: &Node, cal: &Calibration) -> Capacity {
        Capacity {
            rps: cal.obj_rps_per_node,
            service_ms: cal.obj_service_ms,
            max_queue: cal.obj_rps_per_node * cal.obj_queue_seconds,
            latency_knee: None,
        }
    }
    fn cost_per_month(&self, node: &Node, cal: &Calibration) -> f64 {
        cal.obj_cost_per_month * f64::from(self.instances(node))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn storage_takes_http_and_its_own_outage() {
        let m = ObjectStorage.meta();
        assert_eq!(m.role, Role::Storage);
        assert_eq!(m.accepts, vec![EdgeKind::Http]);
        assert_eq!(m.faults, vec![FaultKind::ObjectStorageDown]);
        let cal = Calibration::default();
        let n = crate::test_util::node("s3", "object-storage", 1, &[]);
        assert_eq!(
            ObjectStorage.cost_per_month(&n, &cal),
            cal.obj_cost_per_month
        );
    }
}
