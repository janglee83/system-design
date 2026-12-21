//! The default `step()`: a queue with `instances x rps` capacity (the 1a model, moved verbatim
//! so 1a results stay byte-identical).

use super::state::{NodeState, StepCtx, R, S, W};
use crate::calibration::TICK_MS;
use crate::types::SimEvent;
use std::collections::BTreeMap;

pub fn serve_queue(n: &mut NodeState, ctx: &mut StepCtx) {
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
