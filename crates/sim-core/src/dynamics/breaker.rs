//! Circuit breaker (spec 6.3, plan 1b R14) on a service's or gateway's downstream calls.
//! Closed: every call goes through, and failures are counted per `cbWindowMs`. When a window's
//! failure share reaches `cbFailureRate` the breaker opens. Open: calls fail fast (rejected,
//! no downstream load, no downstream wait) for `cbOpenMs`. Half-open: `cbProbeShare` of calls
//! go through for one window; a healthy window closes it, an unhealthy one opens it again.

use crate::calibration::Calibration;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum State {
    Closed,
    Open { until_ms: f64 },
    HalfOpen,
}

#[derive(Debug, Clone)]
pub struct Breaker {
    pub state: State,
    window_start_ms: f64,
    failed: f64,
    total: f64,
}

impl Default for Breaker {
    fn default() -> Self {
        Breaker {
            state: State::Closed,
            window_start_ms: 0.0,
            failed: 0.0,
            total: 0.0,
        }
    }
}

impl Breaker {
    /// Share of calls let through in the current state.
    pub fn pass(&self, cal: &Calibration) -> f64 {
        match self.state {
            State::Closed => 1.0,
            State::Open { .. } => 0.0,
            State::HalfOpen => cal.cb_probe_share,
        }
    }

    /// Counts calls that went downstream this tick and how many of them failed.
    pub fn record(&mut self, failed: f64, total: f64) {
        self.failed += failed;
        self.total += total;
    }

    fn reset_window(&mut self, now: f64) {
        self.window_start_ms = now;
        self.failed = 0.0;
        self.total = 0.0;
    }

    /// Advances the state machine at the start of a tick; returns the event code of a change.
    pub fn update(&mut self, now: f64, cal: &Calibration) -> Option<&'static str> {
        match self.state {
            State::Open { until_ms } => {
                if now >= until_ms {
                    self.state = State::HalfOpen;
                    self.reset_window(now);
                    return Some("cb.half-open");
                }
                None
            }
            State::Closed | State::HalfOpen => {
                if now - self.window_start_ms < cal.cb_window_ms {
                    return None;
                }
                let bad = self.total > 0.0 && self.failed / self.total >= cal.cb_failure_rate;
                let was = self.state;
                self.reset_window(now);
                match (was, bad) {
                    (_, true) => {
                        self.state = State::Open {
                            until_ms: now + cal.cb_open_ms,
                        };
                        Some("cb.open")
                    }
                    (State::HalfOpen, false) => {
                        self.state = State::Closed;
                        Some("cb.closed")
                    }
                    _ => None,
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opens_on_failures_half_opens_after_the_wait_and_closes_when_healthy() {
        let cal = Calibration::default();
        let mut b = Breaker::default();
        b.record(60.0, 100.0);
        assert_eq!(b.update(500.0, &cal), None, "window not over");
        assert_eq!(b.update(1_000.0, &cal), Some("cb.open"));
        assert_eq!(b.pass(&cal), 0.0);
        assert_eq!(b.update(2_500.0, &cal), None);
        assert_eq!(b.update(3_000.0, &cal), Some("cb.half-open"));
        assert_eq!(b.pass(&cal), cal.cb_probe_share);
        b.record(1.0, 100.0);
        assert_eq!(b.update(4_000.0, &cal), Some("cb.closed"));
        assert_eq!(b.pass(&cal), 1.0);
    }

    #[test]
    fn an_unhealthy_probe_window_opens_again_and_no_traffic_never_opens() {
        let cal = Calibration::default();
        let mut b = Breaker {
            state: State::HalfOpen,
            ..Breaker::default()
        };
        b.record(9.0, 10.0);
        assert_eq!(b.update(1_000.0, &cal), Some("cb.open"));
        let mut idle = Breaker::default();
        assert_eq!(idle.update(5_000.0, &cal), None);
    }
}
