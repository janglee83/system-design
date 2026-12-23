//! Client retries (spec 6.3, plan 1b R13). A client with `retries > 0` re-sends failed and
//! timed-out attempts after a backoff (fixed, or doubling per attempt). Retries add load.
//! `requestsTotal` counts original requests only; a request is booked once, when an attempt
//! succeeds or its last attempt fails. Attempts still waiting when the run ends are booked
//! by how their last attempt failed. `retriesSent` counts the extra attempts.

use crate::components::CLASSES;
use std::collections::BTreeMap;

/// Failure buckets of an attempt: unreachable, rejected, timed out.
pub type Mix = [f64; 3];

#[derive(Debug, Clone, Default)]
pub struct RetryState {
    pub max: u8,
    pub exponential: bool,
    /// (due tick, attempt) -> (amount per class, how the previous attempt failed).
    pub schedule: BTreeMap<(u32, u8), ([f64; CLASSES], Mix)>,
    /// Attempts injected this tick: (attempt, amount per class). Attempt 0 is new traffic.
    pub this_tick: Vec<(u8, [f64; CLASSES])>,
    pub sent: f64,
}

impl RetryState {
    pub fn new(max: u8, exponential: bool) -> Self {
        RetryState {
            max,
            exponential,
            ..RetryState::default()
        }
    }

    /// Ticks to wait before attempt `attempt` (1 = first retry).
    pub fn backoff_ticks(&self, attempt: u8, base_ms: f64, tick_ms: f64) -> u32 {
        let factor = if self.exponential {
            libm::pow(2.0, f64::from(attempt.saturating_sub(1)))
        } else {
            1.0
        };
        (libm::ceil(base_ms * factor / tick_ms) as u32).max(1)
    }

    /// Takes the retries due at `tick`, summed per attempt.
    pub fn take_due(&mut self, tick: u32) -> Vec<(u8, [f64; CLASSES])> {
        let due: Vec<(u32, u8)> = self
            .schedule
            .range((tick, 0)..=(tick, u8::MAX))
            .map(|(k, _)| *k)
            .collect();
        due.into_iter()
            .filter_map(|k| self.schedule.remove(&k).map(|(amount, _)| (k.1, amount)))
            .collect()
    }

    /// Everything still scheduled when the run ends: per-bucket totals.
    pub fn leftover(&self) -> Mix {
        let mut out = [0.0; 3];
        for (amount, mix) in self.schedule.values() {
            let total: f64 = amount.iter().sum();
            let m: f64 = mix.iter().sum();
            if m > 0.0 {
                for (o, x) in out.iter_mut().zip(mix) {
                    *o += total * x / m;
                }
            } else {
                out[2] += total;
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exponential_backoff_doubles_and_fixed_does_not() {
        let e = RetryState::new(3, true);
        assert_eq!(
            (1..=3)
                .map(|a| e.backoff_ticks(a, 100.0, 10.0))
                .collect::<Vec<_>>(),
            vec![10, 20, 40]
        );
        let f = RetryState::new(3, false);
        assert_eq!(f.backoff_ticks(3, 100.0, 10.0), 10);
        assert_eq!(f.backoff_ticks(1, 0.0, 10.0), 1, "at least one tick");
    }

    #[test]
    fn due_retries_are_taken_once_and_leftovers_keep_their_failure_mix() {
        let mut r = RetryState::new(2, true);
        r.schedule
            .insert((5, 1), ([4.0, 0.0, 0.0], [1.0, 0.0, 3.0]));
        r.schedule
            .insert((7, 2), ([2.0, 0.0, 0.0], [0.0, 2.0, 0.0]));
        assert_eq!(r.take_due(5), vec![(1, [4.0, 0.0, 0.0])]);
        assert!(r.take_due(5).is_empty());
        assert_eq!(r.leftover(), [0.0, 2.0, 0.0]);
    }
}
