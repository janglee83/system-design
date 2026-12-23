//! What this engine build can simulate. Content tooling uses it to tell "not built yet" apart
//! from "broken": a lesson needing anything outside these lists is `blocked`, not failing.

use crate::types::FaultKind;
use std::collections::BTreeMap;

/// Fault kinds the engine applies. Every other kind parses but only emits `fault.unsupported`.
pub const SUPPORTED_FAULTS: &[FaultKind] = &[
    FaultKind::TrafficSurge3x,
    FaultKind::InstanceDown,
    FaultKind::InstanceSlow,
    FaultKind::LbNodeDown,
    FaultKind::CacheDown,
    FaultKind::DbOverloaded,
    FaultKind::DbPrimaryDown,
    FaultKind::DbReplicaDown,
    FaultKind::DbStalled,
    FaultKind::KvNodeDown,
    FaultKind::BrokerDown,
    FaultKind::ObjectStorageDown,
    FaultKind::ThirdPartyDown,
    FaultKind::ThirdPartySlow,
];

/// Metric keys (as in `grade::metric_value`) every run reports. The optional metrics
/// (`duplicateIds`, `staleReads`, ...) need components that are not built yet and stay null.
pub const MEASURED_METRICS: [&str; 16] = [
    "p50",
    "p95",
    "p99",
    "availability",
    "throughputRps",
    "costPerMonth",
    "spofCount",
    "exposedBackends",
    "peakBusy",
    "peakDbConnections",
    "cacheOps",
    "requestsTotal",
    "requestsOk",
    "requestsRejected",
    "requestsTimedOut",
    "requestsUnreachable",
];

/// Metric keys the engine measures when the design uses the feature behind them; `null`
/// otherwise (plan 1b R4).
pub const CONDITIONAL_METRICS: &[&str] = &[
    "cacheHitRatio",
    "cdnHitRatio",
    "duplicateIds",
    "inboxWritesPerSec",
    "lostMessages",
    "outOfOrderIds",
    "peakInstances",
    "peakQueueDepth",
    "requestsThrottled",
    "retriesSent",
    "staleOnline",
    "statusFlaps",
];

/// `workload.params` keys the engine reads.
pub const WORKLOAD_PARAMS: &[&str] = &[
    "dropMs",
    "dropsPerUserPerMin",
    "friendsPerUser",
    "leavesPerSec",
    "staticObjects",
    "staticShare",
];

/// Dynamic features (spec 6.3) this build simulates, beside database failover.
pub const DYNAMIC: &[&str] = &["autoscaling", "circuit-breaker", "rate-limiting", "retries"];

/// Behaviors (spec 6.4) this build simulates.
pub const BEHAVIORS: &[&str] = &["fanout", "id_generator", "presence"];

/// Top-level `calibration` override keys (`CalibrationOverrides`, camelCase), sorted.
pub const CALIBRATION_FIELDS: [&str; 64] = [
    "autoscaleCooldownMs",
    "autoscaleIntervalMs",
    "autoscaleWarmupMs",
    "cacheCostPerGb",
    "cacheItemsPerGb",
    "cacheKeySkew",
    "cacheKeySpace",
    "cacheOpsPerInstance",
    "cacheQueueSeconds",
    "cacheServiceMs",
    "cbFailureRate",
    "cbOpenMs",
    "cbProbeShare",
    "cbWindowMs",
    "cdnCostPerMonth",
    "cdnRpsPerNode",
    "cdnServiceMs",
    "connSetupMs",
    "dbOverloadShare",
    "dbStallMs",
    "edgeDelayCacheMs",
    "edgeDelayDbMs",
    "edgeDelayHttpMs",
    "edgeDelayMsgMs",
    "gwCostPerReplica",
    "gwQueueSeconds",
    "gwRpsPerReplica",
    "gwServiceMs",
    "kvCostPerNode",
    "kvOpsPerNode",
    "kvQueueSeconds",
    "kvServiceMs",
    "lbCostPerReplica",
    "lbMaxUtilizationForLatency",
    "lbQueueSeconds",
    "lbRpsPerReplica",
    "lbServiceMs",
    "objCostPerMonth",
    "objQueueSeconds",
    "objRpsPerNode",
    "objServiceMs",
    "pgCostPerInstance",
    "pgFailoverMs",
    "pgMaxUtilizationForLatency",
    "pgQpsPerInstance",
    "pgQueueSeconds",
    "pgServiceMs",
    "queueCostPerInstance",
    "queueRpsPerInstance",
    "queueServiceMs",
    "retryBaseMs",
    "slowInstanceFactor",
    "thirdPartySlowFactor",
    "tpCostPerMonth",
    "tpRpsLimit",
    "tpServiceMs",
    "webCostPerExtraVcpu",
    "webCostPerVcpu",
    "webQueuePerGb",
    "webRpsPerVcpu",
    "webServiceMs",
    "workerJobsPerVcpu",
    "workerQueueSeconds",
    "workerServiceMs",
];

/// Everything this engine build reads, for telling "not built yet" from "broken".
/// Every list is sorted, so output built from it is stable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Capabilities {
    /// Component kinds in the registry.
    pub components: Vec<String>,
    /// Fault kinds the engine applies (sorted by enum order).
    pub faults: Vec<FaultKind>,
    /// Metric keys the engine measures (`grade::metric_value` names): every run reports the
    /// always-measured ones; the conditional ones are `null` when the design lacks the feature.
    pub metrics: Vec<String>,
    /// `workload.params` keys the engine reads.
    pub workload_params: Vec<String>,
    /// `calibration` override keys.
    pub calibration_fields: Vec<String>,
    /// Component kind -> the `config` keys it declares.
    pub config_keys: BTreeMap<String, Vec<String>>,
    /// `config` keys every node accepts as per-node overrides.
    pub node_override_keys: Vec<String>,
    /// Dynamic features (`autoscaling`, `retries`, ...), sorted.
    pub dynamic: Vec<String>,
    /// Behaviors (`id_generator`, ...), sorted.
    pub behaviors: Vec<String>,
}

impl Capabilities {
    /// Supported fault kinds by their kebab-case names, sorted.
    pub fn fault_names(&self) -> Vec<&'static str> {
        let mut v: Vec<&'static str> = self.faults.iter().map(|f| f.as_str()).collect();
        v.sort_unstable();
        v
    }
}

fn sorted_strings<'a>(items: impl IntoIterator<Item = &'a str>) -> Vec<String> {
    let mut v: Vec<String> = items.into_iter().map(str::to_string).collect();
    v.sort();
    v.dedup();
    v
}

pub fn capabilities() -> Capabilities {
    let metas = crate::components::list_components();
    let config_keys = metas
        .iter()
        .map(|m| {
            let keys = sorted_strings(m.fields.iter().map(|f| f.key.as_str()));
            (m.kind.clone(), keys)
        })
        .collect();
    let mut faults = SUPPORTED_FAULTS.to_vec();
    faults.sort();
    Capabilities {
        components: sorted_strings(metas.iter().map(|m| m.kind.as_str())),
        faults,
        metrics: sorted_strings(MEASURED_METRICS.iter().chain(CONDITIONAL_METRICS).copied()),
        workload_params: sorted_strings(WORKLOAD_PARAMS.iter().copied()),
        calibration_fields: sorted_strings(CALIBRATION_FIELDS),
        config_keys,
        node_override_keys: sorted_strings(crate::components::NODE_OVERRIDE_KEYS),
        dynamic: sorted_strings(DYNAMIC.iter().copied()),
        behaviors: sorted_strings(BEHAVIORS.iter().copied()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::grade::metric_value;
    use crate::simulate;
    use crate::test_util::{input, web_tier};
    use crate::types::{Fault, FaultKind, Metrics};

    const ALL_FAULTS: [FaultKind; 14] = [
        FaultKind::TrafficSurge3x,
        FaultKind::InstanceDown,
        FaultKind::InstanceSlow,
        FaultKind::LbNodeDown,
        FaultKind::CacheDown,
        FaultKind::DbOverloaded,
        FaultKind::DbPrimaryDown,
        FaultKind::DbReplicaDown,
        FaultKind::DbStalled,
        FaultKind::BrokerDown,
        FaultKind::ObjectStorageDown,
        FaultKind::KvNodeDown,
        FaultKind::ThirdPartyDown,
        FaultKind::ThirdPartySlow,
    ];

    #[test]
    fn supported_faults_are_exactly_the_ones_the_engine_applies() {
        for kind in ALL_FAULTS {
            let mut i = input(web_tier(2, 3), 1_000.0);
            i.faults = vec![Fault {
                kind,
                target: None,
                at_ms: 1_000,
            }];
            let r = simulate(&i).unwrap();
            let unsupported = r.events.iter().any(|e| e.code == "fault.unsupported");
            assert_eq!(
                unsupported,
                !SUPPORTED_FAULTS.contains(&kind),
                "{kind:?}: capabilities and faults.rs disagree"
            );
        }
    }

    #[test]
    fn measured_metrics_are_present_and_the_rest_are_null() {
        let r = simulate(&input(web_tier(1, 1), 1_000.0)).unwrap();
        let keys = serde_json::to_value(Metrics::default()).unwrap();
        for key in keys.as_object().unwrap().keys() {
            let measured = metric_value(&r.metrics, key).is_some();
            assert_eq!(measured, MEASURED_METRICS.contains(&key.as_str()), "{key}");
        }
        // Conditional metrics are real metric keys and listed in capabilities.
        let caps = capabilities();
        for key in CONDITIONAL_METRICS {
            assert!(keys.get(*key).is_some(), "{key} is not a Metrics field");
            assert!(caps.metrics.iter().any(|m| m == key), "{key}");
        }
    }

    #[test]
    fn every_metric_is_measured_conditional_or_explicitly_not_yet() {
        // Metrics a later task or plan measures; shrink this list as they land.
        const NOT_YET: &[&str] = &[
            "lostUpdates",
            "writeConflicts",
            "duplicateWrites",
            "staleReads",
            "lostSessions",
        ];
        let keys = serde_json::to_value(Metrics::default()).unwrap();
        for key in keys.as_object().unwrap().keys() {
            let k = key.as_str();
            let listed = MEASURED_METRICS.contains(&k) || CONDITIONAL_METRICS.contains(&k);
            assert!(
                listed != NOT_YET.contains(&k),
                "{k}: list it in exactly one place"
            );
        }
    }

    #[test]
    fn capabilities_list_registry_kinds() {
        let c = capabilities();
        let kinds: Vec<String> = crate::list_components()
            .into_iter()
            .map(|m| m.kind)
            .collect();
        assert_eq!(c.components, kinds);
        assert_eq!(c.faults.len(), SUPPORTED_FAULTS.len());
        assert_eq!(
            c.workload_params,
            sorted_strings(WORKLOAD_PARAMS.iter().copied())
        );
    }

    fn sorted(v: &[String]) -> bool {
        v.windows(2).all(|w| w[0] < w[1])
    }

    #[test]
    fn calibration_fields_are_every_override_key() {
        let keys = serde_json::to_value(crate::types::CalibrationOverrides::default()).unwrap();
        let mut expected: Vec<String> = keys.as_object().unwrap().keys().cloned().collect();
        expected.sort();
        assert_eq!(capabilities().calibration_fields, expected);
    }

    #[test]
    fn config_keys_come_from_component_fields_and_overrides_are_listed() {
        let c = capabilities();
        assert_eq!(
            c.config_keys.keys().cloned().collect::<Vec<_>>(),
            c.components
        );
        let web = &c.config_keys["web-server"];
        for key in [
            "cpu",
            "memoryGb",
            "autoscale",
            "circuitBreaker",
            "idGenerator",
            "fanout",
        ] {
            assert!(web.iter().any(|k| k == key), "{key} missing from {web:?}");
        }
        for keys in c.config_keys.values() {
            assert!(sorted(keys));
        }
        assert_eq!(
            c.node_override_keys,
            vec!["costPerMonth", "rpsPerInstance", "serviceMs"]
        );
    }

    #[test]
    fn every_list_is_sorted_and_fault_names_are_kebab_case() {
        let c = capabilities();
        for list in [
            &c.components,
            &c.metrics,
            &c.workload_params,
            &c.calibration_fields,
            &c.dynamic,
            &c.behaviors,
        ] {
            assert!(sorted(list), "{list:?}");
        }
        assert!(c.faults.windows(2).all(|w| w[0] < w[1]));
        for kind in ALL_FAULTS {
            assert_eq!(
                serde_json::to_value(kind).unwrap(),
                serde_json::Value::String(kind.as_str().into())
            );
        }
        let mut names: Vec<&str> = SUPPORTED_FAULTS.iter().map(|f| f.as_str()).collect();
        names.sort_unstable();
        assert_eq!(c.fault_names(), names);
        assert!(names.contains(&"cache-down"));
    }
}
