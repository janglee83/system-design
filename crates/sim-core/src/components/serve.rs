//! The default `step()`: a queue with `instances x rps` capacity (the 1a model, moved verbatim
//! so 1a results stay byte-identical).

use super::state::{NodeState, StepCtx, R, S, W};
use crate::calibration::TICK_MS;
use crate::types::SimEvent;
use std::collections::BTreeMap;

pub fn serve_queue(n: &mut NodeState, ctx: &mut StepCtx) {
    if let Some(until) = n.stall_until {
        if ctx.now_ms < until {
            stall(n, until - ctx.now_ms);
            if n.rejected > 0.0 && !n.overload_reported {
                n.overload_reported = true;
                let mut params = BTreeMap::new();
                params.insert("busy".to_string(), n.busy);
                ctx.events.push(SimEvent {
                    at_ms: ctx.now_ms as u32,
                    node: Some(n.id.clone()),
                    code: "node.overloaded".into(),
                    params,
                });
            }
            return;
        }
        n.stall_until = None;
        ctx.events.push(SimEvent {
            at_ms: ctx.now_ms as u32,
            node: Some(n.id.clone()),
            code: "db.resumed".into(),
            params: BTreeMap::new(),
        });
    }
    if n.slow > 0 && n.instances_up > 0 {
        serve_pools(n, ctx);
        return;
    }
    let now = ctx.now_ms;
    let writes_down = n.role == super::Role::Database && !n.primary_up;
    if writes_down {
        n.fail_down[W] = 1.0;
    }
    let in_write = if writes_down { 0.0 } else { n.inflow[W] };
    let arriving = n.inflow[R] + in_write + n.inflow[S];

    let instances = f64::from(n.instances_up);
    let cap_rps = n.cap.rps * instances;
    let per_tick = cap_rps * TICK_MS / 1000.0;
    // Requests may wait longer than the client timeout; the client books them as timed out.
    // Every role: a server does not know its callers' timeout, so only its own queue size
    // bounds the wait (reference evidence for the web tier; see fixtures/parity).
    let queue_limit = n.cap.max_queue * instances;

    let total = n.queue + arriving;
    let served = total.min(per_tick);
    let remaining = total - served;
    let rejected = (remaining - queue_limit).max(0.0);
    n.queue = remaining - rejected;
    n.rejected = rejected;
    n.busy = if per_tick > 0.0 {
        served / per_tick
    } else {
        0.0
    };

    n.wait_ms = if cap_rps > 0.0 {
        n.queue / cap_rps * 1000.0
    } else {
        0.0
    };
    n.lat_ms = match n.cap.latency_knee {
        // Web tier: fixed service time plus FIFO queue wait (parity: fixtures/parity).
        None => n.cap.service_ms + n.wait_ms,
        // Balancers and databases: service time inflated by utilization, capped so it
        // stays finite, plus queue wait.
        Some(cap) => {
            let rho = if per_tick > 0.0 {
                (arriving / per_tick).min(cap)
            } else {
                cap
            };
            n.cap.service_ms / (1.0 - rho) + n.wait_ms
        }
    };

    // Overflow rejects newly arriving requests (queued ones were already admitted), so the
    // fraction is taken over arrivals, not queue + arrivals. Capped at 1 in case the queue
    // limit shrank (instances lost) and also dropped previously queued work.
    let reject_frac = if arriving > 0.0 {
        (rejected / arriving).min(1.0)
    } else {
        0.0
    };
    n.fail_reject[R] = reject_frac;
    n.fail_reject[W] = if writes_down { 0.0 } else { reject_frac };
    n.fail_reject[S] = reject_frac;

    let read_share = if arriving > 0.0 {
        n.inflow[R] / arriving
    } else {
        1.0
    };
    let static_share = if arriving > 0.0 {
        n.inflow[S] / arriving
    } else {
        0.0
    };
    n.served[R] = served * read_share;
    n.served[S] = served * static_share;
    // Remainder, so the classes always add up to `served`.
    n.served[W] = served - n.served[R] - n.served[S];

    if rejected > 0.0 && !n.overload_reported {
        n.overload_reported = true;
        let mut params = BTreeMap::new();
        params.insert("busy".to_string(), n.busy);
        ctx.events.push(SimEvent {
            at_ms: now as u32,
            node: Some(n.id.clone()),
            code: "node.overloaded".into(),
            params,
        });
    }
}

/// One pool of instances: capacity per tick, queue limit and service time.
struct Pool {
    per_tick: f64,
    limit: f64,
    service_ms: f64,
}

/// Serves `arriving` plus `queue` in one pool; returns (served, rejected, new queue, latency).
fn run_pool(p: &Pool, queue: f64, arriving: f64) -> (f64, f64, f64, f64) {
    let total = queue + arriving;
    let served = total.min(p.per_tick);
    let remaining = total - served;
    let rejected = (remaining - p.limit).max(0.0);
    let left = remaining - rejected;
    let rate = p.per_tick * 1000.0 / TICK_MS;
    let wait = if rate > 0.0 {
        left / rate * 1000.0
    } else {
        0.0
    };
    (served, rejected, left, p.service_ms + wait)
}

/// A node with slow instances (instance-slow, plan 1b R10): fast and slow instances keep
/// separate queues; the parents' balancing algorithms decide how arrivals split (R12).
/// Latency is the arrival-weighted mean of the two pools (R6).
fn serve_pools(n: &mut NodeState, ctx: &mut StepCtx) {
    let writes_down = n.role == super::Role::Database && !n.primary_up;
    if writes_down {
        n.fail_down[W] = 1.0;
    }
    let in_write = if writes_down { 0.0 } else { n.inflow[W] };
    let arriving = n.inflow[R] + in_write + n.inflow[S];
    let up = n.instances_up;
    let slow = n.slow.min(up);
    let fast = up - slow;
    let share = n.slow_share();
    let per = n.cap.rps * TICK_MS / 1000.0;
    let fast_pool = Pool {
        per_tick: per * f64::from(fast),
        limit: n.cap.max_queue * f64::from(fast),
        service_ms: n.cap.service_ms,
    };
    let slow_pool = Pool {
        per_tick: per * f64::from(slow) / n.slow_factor,
        limit: n.cap.max_queue * f64::from(slow),
        service_ms: n.cap.service_ms * n.slow_factor,
    };
    let (a_slow, a_fast) = (arriving * share, arriving * (1.0 - share));
    let (sf, rf, qf, lf) = run_pool(&fast_pool, n.queue, a_fast);
    let (ss, rs, qs, ls) = run_pool(&slow_pool, n.slow_queue, a_slow);
    n.queue = qf;
    n.slow_queue = qs;
    let served = sf + ss;
    let rejected = rf + rs;
    n.rejected = rejected;
    let per_tick = fast_pool.per_tick + slow_pool.per_tick;
    n.busy = if per_tick > 0.0 {
        served / per_tick
    } else {
        0.0
    };
    n.lat_ms = if arriving > 0.0 {
        (lf * a_fast + ls * a_slow) / arriving
    } else {
        lf
    };
    n.wait_ms = (n.lat_ms - n.cap.service_ms).max(0.0);
    let reject_frac = if arriving > 0.0 {
        (rejected / arriving).min(1.0)
    } else {
        0.0
    };
    n.fail_reject[R] = reject_frac;
    n.fail_reject[W] = if writes_down { 0.0 } else { reject_frac };
    n.fail_reject[S] = reject_frac;
    let (rs_share, ss_share) = if arriving > 0.0 {
        (n.inflow[R] / arriving, n.inflow[S] / arriving)
    } else {
        (1.0, 0.0)
    };
    n.served[R] = served * rs_share;
    n.served[S] = served * ss_share;
    n.served[W] = served - n.served[R] - n.served[S];
    if rejected > 0.0 && !n.overload_reported {
        n.overload_reported = true;
        let mut params = BTreeMap::new();
        params.insert("busy".to_string(), n.busy);
        ctx.events.push(SimEvent {
            at_ms: ctx.now_ms as u32,
            node: Some(n.id.clone()),
            code: "node.overloaded".into(),
            params,
        });
    }
}

/// A stalled node serves nothing: arrivals wait (up to the queue limit) and their latency
/// includes the rest of the stall (db-stalled, plan 1b R10).
fn stall(n: &mut NodeState, left_ms: f64) {
    let arriving: f64 = n.inflow.iter().sum();
    let instances = f64::from(n.instances_up);
    let limit = n.cap.max_queue * instances;
    let total = n.queue + arriving;
    let rejected = (total - limit).max(0.0);
    n.queue = total - rejected;
    n.rejected = rejected;
    n.busy = 1.0;
    let cap_rps = n.cap.rps * instances;
    let drain_ms = if cap_rps > 0.0 {
        n.queue / cap_rps * 1000.0
    } else {
        0.0
    };
    n.wait_ms = left_ms + drain_ms;
    n.lat_ms = n.cap.service_ms + n.wait_ms;
    let frac = if arriving > 0.0 {
        (rejected / arriving).min(1.0)
    } else {
        0.0
    };
    n.fail_reject = [frac; super::state::CLASSES];
    n.served = [0.0; super::state::CLASSES];
}
