//! World parameters of the simulation. Defaults are teaching-scale estimates; values marked
//! "Parity" were fitted to reference runs captured during development (fixtures/parity).
//! Every run may override any field through `SimInput.calibration`, and nodes may override
//! capacity and price through their config. Engine mechanics below are fixed.

use crate::types::{CalibrationOverrides, EdgeKind};
use serde::{Deserialize, Serialize};

/// Virtual time step. 1,000 ticks simulate 10 s.
pub const TICK_MS: f64 = 10.0;
/// One timeline frame every 10 ticks (100 ms).
pub const FRAME_EVERY_TICKS: u32 = 10;
/// Target number of sampled request traces per run.
pub const TRACE_TARGET: u32 = 300;

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Calibration {
    pub web_rps_per_vcpu: f64,
    pub web_service_ms: f64,
    pub web_queue_per_gb: f64,
    pub web_cost_per_vcpu: f64,
    pub web_cost_per_extra_vcpu: f64,
    pub lb_rps_per_replica: f64,
    pub lb_service_ms: f64,
    pub lb_queue_seconds: f64,
    pub lb_cost_per_replica: f64,
    pub lb_max_utilization_for_latency: f64,
    pub pg_qps_per_instance: f64,
    pub pg_service_ms: f64,
    pub pg_queue_seconds: f64,
    pub pg_cost_per_instance: f64,
    pub pg_failover_ms: f64,
    pub pg_max_utilization_for_latency: f64,
    pub edge_delay_http_ms: f64,
    pub edge_delay_db_ms: f64,
    pub edge_delay_cache_ms: f64,
    pub edge_delay_msg_ms: f64,
    pub cache_ops_per_instance: f64,
    pub cache_service_ms: f64,
    pub cache_queue_seconds: f64,
    pub cache_items_per_gb: f64,
    pub cache_key_space: f64,
    pub cache_key_skew: f64,
    pub cache_cost_per_gb: f64,
    pub kv_ops_per_node: f64,
    pub kv_service_ms: f64,
    pub kv_queue_seconds: f64,
    pub kv_cost_per_node: f64,
    pub queue_rps_per_instance: f64,
    pub queue_service_ms: f64,
    pub queue_cost_per_instance: f64,
    pub worker_jobs_per_vcpu: f64,
    pub worker_service_ms: f64,
    pub worker_queue_seconds: f64,
    pub cdn_rps_per_node: f64,
    pub cdn_service_ms: f64,
    pub cdn_cost_per_month: f64,
    pub obj_rps_per_node: f64,
    pub obj_service_ms: f64,
    pub obj_queue_seconds: f64,
    pub obj_cost_per_month: f64,
    pub gw_rps_per_replica: f64,
    pub gw_service_ms: f64,
    pub gw_queue_seconds: f64,
    pub gw_cost_per_replica: f64,
    pub tp_service_ms: f64,
    pub tp_rps_limit: f64,
    pub tp_cost_per_month: f64,
    pub third_party_slow_factor: f64,
    pub slow_instance_factor: f64,
    pub db_overload_share: f64,
    pub db_stall_ms: f64,
    pub autoscale_interval_ms: f64,
    pub autoscale_warmup_ms: f64,
    pub autoscale_cooldown_ms: f64,
    pub retry_base_ms: f64,
    pub cb_failure_rate: f64,
    pub cb_window_ms: f64,
    pub cb_open_ms: f64,
    pub cb_probe_share: f64,
    pub conn_setup_ms: f64,
}

impl Default for Calibration {
    fn default() -> Self {
        Calibration {
            // Parity (all fixtures in fixtures/parity): 9,000 rps per vCPU = 36 workers x 4 ms.
            // Run 807734e1 (scale-web-tier-surge-pass) showed 53.33% CPU at 4,800 rps per
            // instance; scale-web-tier-surge-direct-2cpu-2gb rejects exactly the surge excess
            // over 18,000 rps.
            web_rps_per_vcpu: 9_000.0,
            // Parity: every fixture; latency = 4 ms of service + queue wait.
            web_service_ms: 4.0,
            // Requests one GB of memory holds in the server, waiting or in service. Waiting room
            // = this x GB - workers (rps x service). Parity: 1 vCPU/2 GB waits up to 906 ms and
            // rejects 21,844 (scale-web-tier-surge-direct), 1 vCPU/4 GB waits up to 1,816 ms
            // (scale-web-tier-surge-direct-1cpu-4gb), 2 vCPU/2 GB rejects 3,880.
            web_queue_per_gb: 4_096.0,
            // Parity: one 1-vCPU instance costs $22.5/month (scale-web-tier-surge-pass:
            // 5 x 22.5 + 2 LB x 25 = 162.5).
            web_cost_per_vcpu: 22.5,
            // Parity: a 2-vCPU instance costs $50/month (scale-web-tier-surge-direct-2cpu-2gb),
            // so each vCPU after the first adds 27.5.
            web_cost_per_extra_vcpu: 27.5,
            lb_rps_per_replica: 60_000.0,
            // Parity: a balancer hop adds 3 ms in total (scale-web-tier-surge-lb5-1cpu-2gb 913.25
            // vs scale-web-tier-surge-direct-1cpu-2gb-noretry 910.25; scale-web-tier-surge-pass
            // p95 7 = 4 ms service + 3): 2 ms here plus one more 0.5 ms HTTP edge.
            lb_service_ms: 2.0,
            lb_queue_seconds: 0.05,
            lb_cost_per_replica: 25.0,
            // Balancer latency = lbServiceMs / (1 - min(utilization, this)) + queue wait, so a
            // balancer near saturation slows down before it rejects. No reference evidence (the
            // captures never load a balancer past 40%); 0.95 caps the knee at 20x service time.
            lb_max_utilization_for_latency: 0.95,
            pg_qps_per_instance: 5_000.0,
            pg_service_ms: 3.0,
            pg_queue_seconds: 0.5,
            pg_cost_per_instance: 180.0,
            // Time from losing the primary to a replica accepting writes.
            pg_failover_ms: 600.0,
            // Database latency = pgServiceMs / (1 - min(utilization, this)) + queue wait: the
            // warning knee before overload. No reference evidence; 0.95 caps it at 20x service.
            pg_max_utilization_for_latency: 0.95,
            // Same-region, same-AZ network delay per hop.
            edge_delay_http_ms: 0.5,
            edge_delay_db_ms: 0.8,
            edge_delay_cache_ms: 0.3,
            edge_delay_msg_ms: 1.0,
            // Operations per second one cache instance (Redis/Memcached) serves. Teaching estimate: an in-memory
            // key lookup is about 10 us of CPU, so 100k ops/s per instance.
            cache_ops_per_instance: 100_000.0,
            // Time of one cache lookup on an idle instance (in-memory, same zone).
            cache_service_ms: 0.5,
            // Seconds of traffic a cache instance can hold waiting before it rejects lookups.
            cache_queue_seconds: 0.05,
            // Items one GB of cache memory holds (about 1 KB per item with overhead).
            cache_items_per_gb: 1_000_000.0,
            // Distinct keys the application reads. With 4 GB (4 M items) a cache holds 40% of them.
            cache_key_space: 10_000_000.0,
            // Zipf exponent of key popularity. Hit ratio = (cached / key space)^(1 - skew): popular keys
            // fill a small cache first, so 40% of the keys answer about 83% of the reads at 0.8.
            cache_key_skew: 0.8,
            // Monthly price of one GB of cache memory, per instance.
            cache_cost_per_gb: 6.0,
            // Operations per second one key-value node serves (single-key reads and writes, no joins).
            kv_ops_per_node: 20_000.0,
            // Time of one key-value operation on an idle node.
            kv_service_ms: 1.0,
            // Seconds of traffic a key-value node can hold waiting before it rejects.
            kv_queue_seconds: 0.2,
            // Monthly price of one key-value node.
            kv_cost_per_node: 60.0,
            // Messages per second one broker instance accepts. Teaching estimate for a single-node broker.
            queue_rps_per_instance: 50_000.0,
            // Time to accept (enqueue and acknowledge) one message: what the publisher waits for.
            queue_service_ms: 2.0,
            // Monthly price of one broker instance.
            queue_cost_per_instance: 15.0,
            // Background jobs per second one worker vCPU finishes (jobs are heavier than web requests).
            worker_jobs_per_vcpu: 200.0,
            // Time of one background job on an idle worker.
            worker_service_ms: 50.0,
            // Seconds of jobs a worker holds locally (prefetched or waiting) before it refuses more.
            worker_queue_seconds: 0.1,
            // Requests per second one CDN entry (a provider's edge network) absorbs; effectively unlimited
            // at lesson scale.
            cdn_rps_per_node: 1_000_000.0,
            // Time for the edge to answer: edges sit close to users, so a hit is one short round trip.
            cdn_service_ms: 5.0,
            // Monthly price of one CDN entry at lesson traffic (flat; bandwidth pricing is a later gap).
            cdn_cost_per_month: 20.0,
            // Reads per second one object-storage endpoint serves (order of a cloud bucket prefix's GET rate).
            obj_rps_per_node: 5_500.0,
            // Time to fetch one object (first byte) from object storage.
            obj_service_ms: 20.0,
            // Seconds of requests an object-storage endpoint holds before it throttles.
            obj_queue_seconds: 0.05,
            // Monthly price of one object-storage bucket at lesson scale (storage and requests, flat).
            obj_cost_per_month: 25.0,
            // Requests per second one API gateway node handles (auth check, routing, small transforms):
            // about half a plain balancer, since it does more per request.
            gw_rps_per_replica: 30_000.0,
            // Time a gateway adds to each request on an idle node.
            gw_service_ms: 3.0,
            // Seconds of traffic a gateway node can hold waiting before it rejects.
            gw_queue_seconds: 0.05,
            // Monthly price of one gateway node.
            gw_cost_per_replica: 35.0,
            // Latency of one call to an external API (payments, email, SMS) over the public internet.
            tp_service_ms: 120.0,
            // Calls per second the provider allows your account; beyond it calls are refused (HTTP 429).
            tp_rps_limit: 2_000.0,
            // Monthly fee of the provider plan at lesson traffic (flat).
            tp_cost_per_month: 50.0,
            // How many times slower an external API answers during a third-party-slow fault.
            third_party_slow_factor: 10.0,
            // How many times longer a request takes on an instance hit by instance-slow (a noisy neighbour,
            // a failing disk, GC pauses): its capacity drops by the same factor.
            slow_instance_factor: 5.0,
            // Share of a database's capacity eaten by runaway work (a heavy report, a missing index) during
            // db-overloaded, for the rest of the run.
            db_overload_share: 0.8,
            // How long a database stops answering during db-stalled (a lock pile-up or a long checkpoint);
            // work queues meanwhile and drains when it resumes.
            db_stall_ms: 3_000.0,
            // How often an autoscaler looks at average busy and decides (one metrics period).
            autoscale_interval_ms: 1_000.0,
            // Time from launching an instance to it taking traffic (boot, app start, health checks).
            // Real VMs take one to a few minutes; 20 s keeps lessons short while a surge can still
            // outrun the autoscaler.
            autoscale_warmup_ms: 20_000.0,
            // Quiet time after any scaling action before the autoscaler may remove an instance.
            autoscale_cooldown_ms: 10_000.0,
            // Wait before the first retry; exponential backoff doubles it for each further attempt.
            retry_base_ms: 100.0,
            // Share of failed downstream calls in one window that opens a circuit breaker.
            cb_failure_rate: 0.5,
            // Length of the window a circuit breaker counts failures over.
            cb_window_ms: 1_000.0,
            // How long an open breaker fails calls fast before it lets probes through (half-open).
            cb_open_ms: 2_000.0,
            // Share of calls a half-open breaker lets through to test whether the dependency recovered.
            cb_probe_share: 0.1,
            // Extra time a request pays when the client opens a new connection for it: DNS lookup, TCP
            // handshake and TLS handshake, about one round trip each at 20 ms.
            conn_setup_ms: 60.0,
        }
    }
}

macro_rules! apply_overrides {
    ($cal:ident, $o:ident, $($field:ident),* $(,)?) => {
        $( if let Some(v) = $o.$field { $cal.$field = v; } )*
    };
}

impl Calibration {
    /// Defaults with the given overrides applied. Call `invalid_overrides` first.
    pub fn resolve(overrides: Option<&CalibrationOverrides>) -> Calibration {
        let mut c = Calibration::default();
        if let Some(o) = overrides {
            apply_overrides!(
                c,
                o,
                web_rps_per_vcpu,
                web_service_ms,
                web_queue_per_gb,
                web_cost_per_vcpu,
                web_cost_per_extra_vcpu,
                lb_rps_per_replica,
                lb_service_ms,
                lb_queue_seconds,
                lb_cost_per_replica,
                lb_max_utilization_for_latency,
                pg_qps_per_instance,
                pg_service_ms,
                pg_queue_seconds,
                pg_cost_per_instance,
                pg_failover_ms,
                pg_max_utilization_for_latency,
                edge_delay_http_ms,
                edge_delay_db_ms,
                edge_delay_cache_ms,
                edge_delay_msg_ms,
                cache_ops_per_instance,
                cache_service_ms,
                cache_queue_seconds,
                cache_items_per_gb,
                cache_key_space,
                cache_key_skew,
                cache_cost_per_gb,
                kv_ops_per_node,
                kv_service_ms,
                kv_queue_seconds,
                kv_cost_per_node,
                queue_rps_per_instance,
                queue_service_ms,
                queue_cost_per_instance,
                worker_jobs_per_vcpu,
                worker_service_ms,
                worker_queue_seconds,
                cdn_rps_per_node,
                cdn_service_ms,
                cdn_cost_per_month,
                obj_rps_per_node,
                obj_service_ms,
                obj_queue_seconds,
                obj_cost_per_month,
                gw_rps_per_replica,
                gw_service_ms,
                gw_queue_seconds,
                gw_cost_per_replica,
                tp_service_ms,
                tp_rps_limit,
                tp_cost_per_month,
                third_party_slow_factor,
                slow_instance_factor,
                db_overload_share,
                db_stall_ms,
                autoscale_interval_ms,
                autoscale_warmup_ms,
                autoscale_cooldown_ms,
                retry_base_ms,
                cb_failure_rate,
                cb_window_ms,
                cb_open_ms,
                cb_probe_share,
                conn_setup_ms,
            );
        }
        c
    }

    pub fn edge_delay_ms(&self, kind: EdgeKind) -> f64 {
        match kind {
            EdgeKind::Http => self.edge_delay_http_ms,
            EdgeKind::Db => self.edge_delay_db_ms,
            EdgeKind::Cache => self.edge_delay_cache_ms,
            EdgeKind::Msg => self.edge_delay_msg_ms,
        }
    }
}

/// camelCase names of overrides that cannot be used: non-finite values, capacities that are
/// not positive, times/costs/queues that are negative, latency knees and shares outside (0, 1),
/// skews outside [0, 1). Order: positive-only fields, non-negative fields, open-unit fields,
/// then [0, 1) fields, each in declaration order.
pub fn invalid_overrides(o: &CalibrationOverrides) -> Vec<&'static str> {
    let positive = [
        ("webRpsPerVcpu", o.web_rps_per_vcpu),
        ("lbRpsPerReplica", o.lb_rps_per_replica),
        ("pgQpsPerInstance", o.pg_qps_per_instance),
        ("cacheOpsPerInstance", o.cache_ops_per_instance),
        ("cacheItemsPerGb", o.cache_items_per_gb),
        ("cacheKeySpace", o.cache_key_space),
        ("kvOpsPerNode", o.kv_ops_per_node),
        ("queueRpsPerInstance", o.queue_rps_per_instance),
        ("workerJobsPerVcpu", o.worker_jobs_per_vcpu),
        ("cdnRpsPerNode", o.cdn_rps_per_node),
        ("objRpsPerNode", o.obj_rps_per_node),
        ("gwRpsPerReplica", o.gw_rps_per_replica),
        ("tpRpsLimit", o.tp_rps_limit),
        ("thirdPartySlowFactor", o.third_party_slow_factor),
        ("slowInstanceFactor", o.slow_instance_factor),
        ("autoscaleIntervalMs", o.autoscale_interval_ms),
        ("cbWindowMs", o.cb_window_ms),
    ];
    let non_negative = [
        ("webServiceMs", o.web_service_ms),
        ("webQueuePerGb", o.web_queue_per_gb),
        ("webCostPerVcpu", o.web_cost_per_vcpu),
        ("webCostPerExtraVcpu", o.web_cost_per_extra_vcpu),
        ("lbServiceMs", o.lb_service_ms),
        ("lbQueueSeconds", o.lb_queue_seconds),
        ("lbCostPerReplica", o.lb_cost_per_replica),
        ("pgServiceMs", o.pg_service_ms),
        ("pgQueueSeconds", o.pg_queue_seconds),
        ("pgCostPerInstance", o.pg_cost_per_instance),
        ("pgFailoverMs", o.pg_failover_ms),
        ("edgeDelayHttpMs", o.edge_delay_http_ms),
        ("edgeDelayDbMs", o.edge_delay_db_ms),
        ("edgeDelayCacheMs", o.edge_delay_cache_ms),
        ("edgeDelayMsgMs", o.edge_delay_msg_ms),
        ("cacheServiceMs", o.cache_service_ms),
        ("cacheQueueSeconds", o.cache_queue_seconds),
        ("cacheCostPerGb", o.cache_cost_per_gb),
        ("kvServiceMs", o.kv_service_ms),
        ("kvQueueSeconds", o.kv_queue_seconds),
        ("kvCostPerNode", o.kv_cost_per_node),
        ("queueServiceMs", o.queue_service_ms),
        ("queueCostPerInstance", o.queue_cost_per_instance),
        ("workerServiceMs", o.worker_service_ms),
        ("workerQueueSeconds", o.worker_queue_seconds),
        ("cdnServiceMs", o.cdn_service_ms),
        ("cdnCostPerMonth", o.cdn_cost_per_month),
        ("objServiceMs", o.obj_service_ms),
        ("objQueueSeconds", o.obj_queue_seconds),
        ("objCostPerMonth", o.obj_cost_per_month),
        ("gwServiceMs", o.gw_service_ms),
        ("gwQueueSeconds", o.gw_queue_seconds),
        ("gwCostPerReplica", o.gw_cost_per_replica),
        ("tpServiceMs", o.tp_service_ms),
        ("tpCostPerMonth", o.tp_cost_per_month),
        ("dbStallMs", o.db_stall_ms),
        ("autoscaleWarmupMs", o.autoscale_warmup_ms),
        ("autoscaleCooldownMs", o.autoscale_cooldown_ms),
        ("retryBaseMs", o.retry_base_ms),
        ("cbOpenMs", o.cb_open_ms),
        ("connSetupMs", o.conn_setup_ms),
    ];
    let unit_open = [
        (
            "lbMaxUtilizationForLatency",
            o.lb_max_utilization_for_latency,
        ),
        (
            "pgMaxUtilizationForLatency",
            o.pg_max_utilization_for_latency,
        ),
        ("dbOverloadShare", o.db_overload_share),
        ("cbFailureRate", o.cb_failure_rate),
        ("cbProbeShare", o.cb_probe_share),
    ];
    // Shares that may be zero but must stay below one (a key skew of 1 would divide by zero).
    let unit_low = [("cacheKeySkew", o.cache_key_skew)];
    let mut bad = Vec::new();
    for (name, value) in positive {
        if let Some(v) = value {
            if !(v.is_finite() && v > 0.0) {
                bad.push(name);
            }
        }
    }
    for (name, value) in non_negative {
        if let Some(v) = value {
            if !(v.is_finite() && v >= 0.0) {
                bad.push(name);
            }
        }
    }
    for (name, value) in unit_open {
        if let Some(v) = value {
            if !(v.is_finite() && v > 0.0 && v < 1.0) {
                bad.push(name);
            }
        }
    }
    for (name, value) in unit_low {
        if let Some(v) = value {
            if !(v.is_finite() && (0.0..1.0).contains(&v)) {
                bad.push(name);
            }
        }
    }
    bad
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{CalibrationOverrides, EdgeKind};

    #[test]
    fn defaults_are_the_parity_fitted_values() {
        let c = Calibration::default();
        assert_eq!(c.web_rps_per_vcpu, 9_000.0);
        assert_eq!(c.web_cost_per_vcpu, 22.5);
        assert_eq!(c.edge_delay_ms(EdgeKind::Db), 0.8);
    }

    #[test]
    fn resolve_applies_only_the_given_fields() {
        let o = CalibrationOverrides {
            web_rps_per_vcpu: Some(3_000.0),
            edge_delay_http_ms: Some(40.0),
            ..Default::default()
        };
        let c = Calibration::resolve(Some(&o));
        assert_eq!(c.web_rps_per_vcpu, 3_000.0);
        assert_eq!(c.edge_delay_ms(EdgeKind::Http), 40.0);
        assert_eq!(c.web_cost_per_vcpu, 22.5);
        assert_eq!(Calibration::resolve(None), Calibration::default());
    }

    #[test]
    fn invalid_overrides_are_named() {
        let o = CalibrationOverrides {
            web_rps_per_vcpu: Some(0.0),
            pg_cost_per_instance: Some(-1.0),
            lb_service_ms: Some(f64::NAN),
            web_cost_per_extra_vcpu: Some(f64::INFINITY),
            edge_delay_db_ms: Some(0.0), // zero delay is allowed
            lb_max_utilization_for_latency: Some(1.0),
            pg_max_utilization_for_latency: Some(0.0),
            ..Default::default()
        };
        assert_eq!(
            invalid_overrides(&o),
            vec![
                "webRpsPerVcpu",
                "webCostPerExtraVcpu",
                "lbServiceMs",
                "pgCostPerInstance",
                "lbMaxUtilizationForLatency",
                "pgMaxUtilizationForLatency",
            ]
        );
        for bad in [f64::NAN, f64::INFINITY, -0.5, 1.5] {
            let o = CalibrationOverrides {
                pg_max_utilization_for_latency: Some(bad),
                ..Default::default()
            };
            assert_eq!(
                invalid_overrides(&o),
                vec!["pgMaxUtilizationForLatency"],
                "{bad}"
            );
        }
        let ok = CalibrationOverrides {
            lb_max_utilization_for_latency: Some(0.5),
            pg_max_utilization_for_latency: Some(0.99),
            ..Default::default()
        };
        assert!(invalid_overrides(&ok).is_empty());
        assert!(invalid_overrides(&CalibrationOverrides::default()).is_empty());
    }
}
