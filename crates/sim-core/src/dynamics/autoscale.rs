//! Autoscaling (spec 6.3, plan 1b R16): every `autoscaleIntervalMs` an autoscaled node looks
//! at its average busy. Above `targetBusy` it launches enough instances to bring busy back to
//! the target (up to `maxReplicas`); they take traffic after `autoscaleWarmupMs`. Below half
//! the target, after `autoscaleCooldownMs` of quiet, it removes one (never below `replicas`).

use crate::calibration::TICK_MS;
use crate::engine::Engine;
use crate::types::SimEvent;
use std::collections::BTreeMap;

/// Per-node autoscaler state.
#[derive(Debug, Clone, Default)]
pub struct Autoscaler {
    pub min: u32,
    pub max: u32,
    pub target: f64,
    /// Ready times of launched instances still warming up.
    pub pending: Vec<f64>,
    pub last_action_ms: f64,
    busy_sum: f64,
    busy_ticks: u32,
    /// Instance-milliseconds, for the time-averaged cost.
    pub instance_ms: f64,
    /// Price of one instance per month.
    pub unit_cost: f64,
}

impl Autoscaler {
    pub fn new(min: u32, max: u32, target: f64, unit_cost: f64) -> Self {
        Autoscaler {
            min,
            max: max.max(min),
            target,
            last_action_ms: f64::NEG_INFINITY,
            unit_cost,
            ..Autoscaler::default()
        }
    }
}

fn event(at_ms: f64, node: &str, code: &str, params: &[(&str, f64)]) -> SimEvent {
    SimEvent {
        at_ms: at_ms as u32,
        node: Some(node.to_string()),
        code: code.into(),
        params: params
            .iter()
            .map(|(k, v)| (k.to_string(), *v))
            .collect::<BTreeMap<_, _>>(),
    }
}

impl Engine<'_> {
    /// Runs after each tick's serving: bring warmed-up instances in, then decide.
    pub(crate) fn autoscale(&mut self) {
        let now = self.now_ms;
        let interval = self.cal.autoscale_interval_ms;
        let warmup = self.cal.autoscale_warmup_ms;
        let cooldown = self.cal.autoscale_cooldown_ms;
        let mut running = 0u64;
        let mut any = false;
        for n in &mut self.nodes {
            let Some(a) = n.autoscaler.as_mut() else {
                continue;
            };
            any = true;
            let ready = a.pending.iter().filter(|&&t| t <= now).count() as u32;
            if ready > 0 {
                a.pending.retain(|&t| t > now);
                n.instances_up += ready;
                n.instances_total += ready;
                let up = f64::from(n.instances_up);
                self.events
                    .push(event(now, &n.id, "autoscale.ready", &[("instances", up)]));
            }
            a.instance_ms += f64::from(n.instances_total) * TICK_MS;
            a.busy_sum += n.busy;
            a.busy_ticks += 1;
            running += u64::from(n.instances_up);
            let period_ticks = (interval / TICK_MS).max(1.0) as u32;
            if a.busy_ticks < period_ticks {
                continue;
            }
            let avg = a.busy_sum / f64::from(a.busy_ticks);
            a.busy_sum = 0.0;
            a.busy_ticks = 0;
            let up = n.instances_up;
            // Lost instances (instance-down) do not count against the cap, so they get replaced.
            let planned = up + a.pending.len() as u32;
            if avg > a.target && a.pending.is_empty() && up > 0 {
                let want = libm::ceil(f64::from(up) * avg / a.target) as u32;
                let add = want.saturating_sub(up).min(a.max.saturating_sub(planned));
                if add > 0 {
                    for _ in 0..add {
                        a.pending.push(now + warmup);
                    }
                    a.last_action_ms = now;
                    self.events.push(event(
                        now,
                        &n.id,
                        "autoscale.launch",
                        &[("count", f64::from(add)), ("busy", avg)],
                    ));
                }
            } else if avg < a.target * 0.5
                && a.pending.is_empty()
                && up > a.min
                && up > 1
                && now - a.last_action_ms >= cooldown
            {
                n.instances_up -= 1;
                n.instances_total -= 1;
                a.last_action_ms = now;
                let left = f64::from(n.instances_up);
                self.events.push(event(
                    now,
                    &n.id,
                    "autoscale.scale-in",
                    &[("instances", left)],
                ));
            }
        }
        if any {
            self.peak_instances = self.peak_instances.max(running as f64);
        }
    }
}
