//! In-memory caches: `redis` (instances are replicas of one data set) and `memcached`
//! (instances are shards; losing one loses its keys). Plan 1b R7.

use super::{meta, num, Capacity, ComponentMeta, ComponentModel, ConfigField, Role};
use crate::calibration::Calibration;
use crate::types::{EdgeKind, FaultKind, Node};

const DEFAULT_MEMORY_GB: f64 = 4.0;

/// How a cache spreads its data over its instances.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Layout {
    /// Every instance holds every key (Redis primary + replicas).
    Replicated,
    /// Keys are split over the instances (Memcached client-side sharding).
    Sharded,
}

pub struct Cache {
    kind: &'static str,
    pub layout: Layout,
}

pub const REDIS: Cache = Cache {
    kind: "redis",
    layout: Layout::Replicated,
};
pub const MEMCACHED: Cache = Cache {
    kind: "memcached",
    layout: Layout::Sharded,
};

/// Share of lookups a cache answers when all its instances are up:
/// `min(1, items / keySpace)^(1 - keySkew)`.
pub fn base_hit_ratio(memory_gb: f64, cal: &Calibration) -> f64 {
    let items = memory_gb * cal.cache_items_per_gb;
    let held = (items / cal.cache_key_space).min(1.0);
    libm::pow(held, 1.0 - cal.cache_key_skew)
}

pub fn memory_gb(node: &Node) -> f64 {
    num(node, "memoryGb", DEFAULT_MEMORY_GB)
}

impl ComponentModel for Cache {
    fn kind(&self) -> &'static str {
        self.kind
    }
    fn meta(&self) -> ComponentMeta {
        meta(
            self.kind,
            "data",
            Role::Cache,
            &[EdgeKind::Cache],
            false,
            vec![ConfigField::number(
                "memoryGb",
                DEFAULT_MEMORY_GB,
                1.0,
                256.0,
            )],
            &[FaultKind::CacheDown],
        )
    }
    fn capacity_per_instance(&self, _node: &Node, cal: &Calibration) -> Capacity {
        Capacity {
            rps: cal.cache_ops_per_instance,
            service_ms: cal.cache_service_ms,
            max_queue: cal.cache_ops_per_instance * cal.cache_queue_seconds,
            latency_knee: None,
        }
    }
    fn cache_layout(&self) -> Option<Layout> {
        Some(self.layout)
    }
    fn cost_per_month(&self, node: &Node, cal: &Calibration) -> f64 {
        cal.cache_cost_per_gb * memory_gb(node) * f64::from(self.instances(node))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hit_ratio_grows_with_memory_and_saturates() {
        let cal = Calibration::default();
        let small = base_hit_ratio(1.0, &cal);
        let big = base_hit_ratio(4.0, &cal);
        assert!(small < big && big < 1.0, "{small} {big}");
        assert!((big - libm::pow(0.4, 0.2)).abs() < 1e-12);
        assert_eq!(base_hit_ratio(64.0, &cal), 1.0);
    }

    #[test]
    fn redis_replicates_and_memcached_shards() {
        assert_eq!(REDIS.cache_layout(), Some(Layout::Replicated));
        assert_eq!(MEMCACHED.cache_layout(), Some(Layout::Sharded));
    }

    #[test]
    fn cost_is_per_gb_per_instance() {
        let cal = Calibration::default();
        let n = crate::test_util::node("c", "redis", 2, &[("memoryGb", 8.0)]);
        assert_eq!(REDIS.cost_per_month(&n, &cal), 6.0 * 8.0 * 2.0);
    }
}
