//! `cdn`: a public entry that answers static requests from edge copies and passes everything
//! else (and static misses) to its origin children (plan 1b R9).
//!
//! Hit model: an object stays at the edge for `ttlS` after a miss fetched it (a TTL cache).
//! With object `i` requested at rate `λi`, a request finds it cached with probability
//! `λi T / (1 + λi T)`. Popularity is Zipf with the calibration's key skew over
//! `staticObjects` objects; the sum runs over log-spaced rank bins so it stays cheap.

use super::{meta, num, Capacity, ComponentMeta, ComponentModel, ConfigField, Role};
use crate::calibration::Calibration;
use crate::types::{EdgeKind, Node};

const DEFAULT_TTL_S: f64 = 3_600.0;
/// Rank bins for the Zipf sum. A bin covers ranks [a, b); its weight is the integral of
/// `x^-s` over it, evaluated in closed form, so the result does not depend on the bin count
/// beyond rounding.
const BINS: u32 = 64;

pub struct Cdn;

pub fn ttl_s(node: &Node) -> f64 {
    num(node, "ttlS", DEFAULT_TTL_S)
}

/// Integral of x^-s from a to b (s in [0, 1)).
fn zipf_mass(a: f64, b: f64, s: f64) -> f64 {
    let e = 1.0 - s;
    (libm::pow(b, e) - libm::pow(a, e)) / e
}

/// Share of static requests answered at the edge: `rate` static requests per second over
/// `objects` objects, each kept `ttl_s` seconds after a miss.
pub fn hit_ratio(rate: f64, objects: f64, ttl_s: f64, skew: f64) -> f64 {
    if !(rate > 0.0 && objects >= 1.0 && ttl_s > 0.0) {
        return 0.0;
    }
    // Ranks 1..=objects as the continuous interval [1, objects + 1).
    let lo = 1.0_f64;
    let hi = objects + 1.0;
    let total = zipf_mass(lo, hi, skew);
    let ratio = libm::pow(hi / lo, 1.0 / f64::from(BINS));
    let mut a = lo;
    let mut hit = 0.0;
    for k in 0..BINS {
        let b = if k + 1 == BINS { hi } else { a * ratio };
        let share = zipf_mass(a, b, skew) / total;
        // Per-object rate in the bin: the bin's share spread over its (continuous) width.
        let per_object = rate * share / (b - a);
        let x = per_object * ttl_s;
        hit += share * x / (1.0 + x);
        a = b;
    }
    hit.clamp(0.0, 1.0)
}

impl ComponentModel for Cdn {
    fn kind(&self) -> &'static str {
        "cdn"
    }
    fn meta(&self) -> ComponentMeta {
        meta(
            "cdn",
            "general",
            Role::Edge,
            &[EdgeKind::Http],
            true,
            vec![ConfigField::number("ttlS", DEFAULT_TTL_S, 1.0, 86_400.0)],
            &[],
        )
    }
    fn capacity_per_instance(&self, _node: &Node, cal: &Calibration) -> Capacity {
        Capacity {
            rps: cal.cdn_rps_per_node,
            service_ms: cal.cdn_service_ms,
            max_queue: 0.0,
            latency_knee: None,
        }
    }
    fn cost_per_month(&self, node: &Node, cal: &Calibration) -> f64 {
        cal.cdn_cost_per_month * f64::from(self.instances(node))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn longer_ttl_and_more_traffic_raise_the_hit_ratio() {
        let short = hit_ratio(1_000.0, 10_000.0, 10.0, 0.8);
        let long = hit_ratio(1_000.0, 10_000.0, 3_600.0, 0.8);
        let busier = hit_ratio(10_000.0, 10_000.0, 10.0, 0.8);
        assert!(short < long && long <= 1.0, "{short} {long}");
        assert!(busier > short, "{short} {busier}");
        assert!(long > 0.95, "{long}");
    }

    #[test]
    fn more_objects_lower_the_hit_ratio_and_degenerate_inputs_are_zero() {
        let few = hit_ratio(1_000.0, 1_000.0, 60.0, 0.8);
        let many = hit_ratio(1_000.0, 1_000_000.0, 60.0, 0.8);
        assert!(many < few, "{few} {many}");
        assert_eq!(hit_ratio(0.0, 1_000.0, 60.0, 0.8), 0.0);
        assert_eq!(hit_ratio(1_000.0, 0.0, 60.0, 0.8), 0.0);
    }

    #[test]
    fn one_object_requested_often_is_almost_always_a_hit() {
        let h = hit_ratio(100.0, 1.0, 60.0, 0.8);
        assert!((h - 6_000.0 / 6_001.0).abs() < 1e-9, "{h}");
    }
}
