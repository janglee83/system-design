//! Per-node run state, shared by the tick loop and each kind's `step()` hook.

use super::{Capacity, Role, Routing};
use crate::types::{EdgeKind, SimEvent};

/// Request classes carried through the fluid model: read, write and static (plan 1b R9).
pub const CLASSES: usize = 3;
pub const R: usize = 0;
pub const W: usize = 1;
pub const S: usize = 2;

pub struct NodeState {
    pub(crate) id: String,
    pub(crate) kind: &'static str,
    /// Share of a gateway's calls this node's routes receive (`routeShare`, R24).
    pub(crate) route_share: f64,
    pub(crate) role: Role,
    pub(crate) routing: Routing,
    pub(crate) is_entry: bool,
    pub(crate) cap: Capacity,
    pub(crate) cost: f64,
    pub(crate) instances_total: u32,
    pub(crate) instances_up: u32,
    /// Databases only: false while the primary is lost (writes fail).
    pub(crate) primary_up: bool,
    /// Databases only: when a replica will be promoted after losing the primary.
    pub(crate) promote_at_ms: Option<f64>,
    pub(crate) children: Vec<(usize, EdgeKind)>,
    pub(crate) queue: f64,
    // Forward pass, reset every tick.
    pub(crate) inflow: [f64; CLASSES],
    pub(crate) served: [f64; CLASSES],
    pub(crate) rejected: f64,
    pub(crate) busy: f64,
    pub(crate) wait_ms: f64,
    pub(crate) lat_ms: f64,
    pub(crate) fail_reject: [f64; CLASSES],
    pub(crate) fail_down: [f64; CLASSES],
    // Reverse pass, recomputed every tick.
    pub(crate) ok: [f64; CLASSES],
    pub(crate) okd: [f64; CLASSES],
    pub(crate) path_lat: [f64; CLASSES],
    /// Clients only: path latency of the previous tick. Latency moves between the previous and
    /// the current value during a tick, so requests booked this tick spread over that window.
    pub(crate) prev_path_lat: Option<[f64; CLASSES]>,
    pub(crate) overload_reported: bool,
    /// Caches only: hit ratio with every instance up, and whether keys are sharded (R7).
    pub(crate) base_hit: f64,
    pub(crate) sharded: bool,
    /// Balancers: 0 round robin, 1 least connections, 2 two choices (R12).
    pub(crate) algo: u8,
    /// Arrivals this tick by the algorithm of the parent that sent them (R12).
    pub(crate) in_algo: [f64; 3],
    /// Instances slowed by instance-slow, their factor, and their own queue (R10).
    pub(crate) slow: u32,
    pub(crate) slow_factor: f64,
    pub(crate) slow_queue: f64,
    /// Set once a degrading fault (third-party-slow) has been applied, so it does not compound.
    pub(crate) degraded: bool,
    /// Databases: serving is paused until this time (db-stalled, R10).
    pub(crate) stall_until: Option<f64>,
    /// Autoscaled nodes only (R16).
    pub(crate) autoscaler: Option<crate::dynamics::autoscale::Autoscaler>,
    /// Clients with retries only (R13).
    pub(crate) retry: Option<crate::dynamics::retries::RetryState>,
    /// Services and gateways with `circuitBreaker` on (R14).
    pub(crate) breaker: Option<crate::dynamics::breaker::Breaker>,
    /// Entries: per-client limit in requests per minute (0 = off) and this tick's throttled
    /// share of arrivals (R15).
    pub(crate) rate_limit_rpm: f64,
    pub(crate) throttle: f64,
    /// Behaviors (R17): id generator (and whether it cannot work here), presence, fan-out.
    pub(crate) id_gen: crate::behaviors::IdGen,
    pub(crate) id_fails: bool,
    pub(crate) presence: Option<crate::behaviors::Presence>,
    pub(crate) fanout: crate::behaviors::Fanout,
    /// Clients: extra latency per request for opening a connection (keepAlive off, R24).
    pub(crate) setup_ms: f64,
    /// Health checks (R20). Targets: time a balancer needs to notice a lost instance, the
    /// times lost instances will be noticed, and whether the last deep check passed.
    /// Balancers: deep checks on, fail open on.
    pub(crate) detect_ms: f64,
    pub(crate) undetected: Vec<f64>,
    pub(crate) deep_healthy: bool,
    pub(crate) deep_check: bool,
    pub(crate) fail_open: bool,
    /// Queues only: messages refused for a full backlog or lost with the last broker (R8).
    pub(crate) lost_messages: f64,
}

impl NodeState {
    /// Share of this node's arrivals that land on its slow instances: by instance count for
    /// round robin, by capacity for least connections, half and half for two choices.
    pub fn slow_share(&self) -> f64 {
        let up = f64::from(self.instances_up);
        let slow = f64::from(self.slow.min(self.instances_up));
        if slow <= 0.0 || up <= 0.0 {
            return 0.0;
        }
        let by_count = slow / up;
        let slow_cap = slow / self.slow_factor;
        let by_cap = slow_cap / (up - slow + slow_cap);
        let total: f64 = self.in_algo.iter().sum();
        if total <= 0.0 {
            return by_count;
        }
        (self.in_algo[0] * by_count
            + self.in_algo[1] * by_cap
            + self.in_algo[2] * 0.5 * (by_count + by_cap))
            / total
    }
    /// Caches only: share of lookups this cache can answer with the instances it has now.
    pub fn hit_ratio(&self) -> f64 {
        if self.instances_up == 0 || self.instances_total == 0 {
            0.0
        } else if self.sharded {
            self.base_hit * f64::from(self.instances_up) / f64::from(self.instances_total)
        } else {
            self.base_hit
        }
    }
}

/// What a `step()` hook may see and emit besides its own node.
pub struct StepCtx<'a> {
    pub now_ms: f64,
    pub events: &'a mut Vec<SimEvent>,
}
