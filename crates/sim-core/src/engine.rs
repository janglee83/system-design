//! Fixed-tick fluid queueing model. Read the "Model summary" in the plan before changing it.

use crate::behaviors::{id_effects, Fanout, IdGen, Presence};
use crate::calibration::*;
use crate::components::cache::{self, Layout};
use crate::components::{
    self, effective_capacity, effective_cost, ComponentModel, Role, Routing, StepCtx, CLASSES, R,
    S, W,
};
use crate::components::{api_gateway, cdn};
use crate::dynamics::autoscale::Autoscaler;
use crate::dynamics::breaker::Breaker;
use crate::dynamics::retries::RetryState;
use crate::faults::FaultQueue;
use crate::histogram::Histogram;
use crate::rng::Pcg32;
use crate::types::*;
use std::collections::{BTreeMap, BTreeSet};

pub(crate) use crate::components::NodeState as NodeRt;

fn node_state(n: &Node, model: &dyn ComponentModel, cal: &Calibration) -> NodeRt {
    let meta = model.meta();
    let instances = model.instances(n);
    NodeRt {
        id: n.id.clone(),
        kind: model.kind(),
        route_share: components::num_or_zero(n, components::ROUTE_SHARE, 0.0),
        role: meta.role,
        routing: model.routing(),
        is_entry: meta.is_entry,
        cap: effective_capacity(model, n, cal),
        cost: effective_cost(model, n, cal),
        instances_total: instances,
        instances_up: instances,
        primary_up: true,
        promote_at_ms: None,
        children: Vec::new(),
        queue: 0.0,
        inflow: [0.0; CLASSES],
        served: [0.0; CLASSES],
        rejected: 0.0,
        busy: 0.0,
        wait_ms: 0.0,
        lat_ms: 0.0,
        fail_reject: [0.0; CLASSES],
        fail_down: [0.0; CLASSES],
        ok: [0.0; CLASSES],
        okd: [0.0; CLASSES],
        path_lat: [0.0; CLASSES],
        prev_path_lat: None,
        overload_reported: false,
        base_hit: 0.0,
        sharded: false,
        lost_messages: 0.0,
        algo: match n.config.get("algorithm").and_then(ConfigValue::as_str) {
            Some("least-conn") => 1,
            Some("two-choices") => 2,
            _ => 0,
        },
        in_algo: [0.0; 3],
        slow: 0,
        slow_factor: cal.slow_instance_factor,
        slow_queue: 0.0,
        degraded: false,
        stall_until: None,
        autoscaler: (n.config.get("autoscale").and_then(ConfigValue::as_bool) == Some(true)).then(
            || {
                let min = model.instances(n);
                let max = n
                    .config
                    .get("maxReplicas")
                    .and_then(ConfigValue::as_f64)
                    .unwrap_or(10.0) as u32;
                let target = components::num(n, "targetBusy", 0.6);
                let unit = effective_cost(model, n, cal) / f64::from(min.max(1));
                Autoscaler::new(min, max, target, unit)
            },
        ),
        retry: n
            .config
            .get("retries")
            .and_then(ConfigValue::as_f64)
            .filter(|&r| r >= 1.0)
            .map(|r| {
                let exponential =
                    n.config.get("retryBackoff").and_then(ConfigValue::as_str) != Some("fixed");
                RetryState::new(r as u8, exponential)
            }),
        breaker: (n
            .config
            .get("circuitBreaker")
            .and_then(ConfigValue::as_bool)
            == Some(true))
        .then(Breaker::default),
        rate_limit_rpm: components::num_or_zero(n, "rateLimitRpm", 0.0),
        throttle: 0.0,
        id_gen: IdGen::parse(n.config.get("idGenerator").and_then(ConfigValue::as_str)),
        id_fails: false,
        presence: (n.config.get("presence").and_then(ConfigValue::as_bool) == Some(true)).then(
            || Presence {
                heartbeat_ms: components::num(n, "heartbeatMs", 5_000.0),
                offline_after_ms: components::num(n, "offlineAfterMs", 15_000.0),
            },
        ),
        fanout: Fanout::parse(n.config.get("fanout").and_then(ConfigValue::as_str)),
        setup_ms: if n.kind == "client"
            && n.config.get("keepAlive").and_then(ConfigValue::as_bool) == Some(false)
        {
            cal.conn_setup_ms
        } else {
            0.0
        },
        detect_ms: 0.0,
        undetected: Vec::new(),
        deep_healthy: true,
        deep_check: n.config.get("healthCheck").and_then(ConfigValue::as_str) == Some("deep"),
        fail_open: n.config.get("failOpen").and_then(ConfigValue::as_bool) == Some(true),
    }
}

/// Sub-points used to spread a tick's requests over their latency window in the histogram.
const SPREAD_POINTS: u32 = 4;

fn spread(hist: &mut Histogram, lo: f64, hi: f64, weight: f64) {
    if weight <= 0.0 {
        return;
    }
    let hi = hi.max(lo);
    for k in 0..SPREAD_POINTS {
        let at = lo + (hi - lo) * (f64::from(k) + 0.5) / f64::from(SPREAD_POINTS);
        hist.record(at, weight / f64::from(SPREAD_POINTS));
    }
}

/// Share of the requests booked in a tick that exceed the client timeout `t`. Their latencies
/// are taken as uniform on [lo, hi] (the path latency at the previous and the current tick), so
/// the share is (hi - T) / (hi - lo) clamped to [0, 1]. A steady latency is all or nothing.
pub(crate) fn timed_out_fraction(lo: f64, hi: f64, t: f64) -> f64 {
    if hi > lo {
        ((hi - t) / (hi - lo)).clamp(0.0, 1.0)
    } else if hi > t {
        1.0
    } else {
        0.0
    }
}

#[derive(Default)]
struct Totals {
    total: f64,
    ok: f64,
    rejected: f64,
    timed_out: f64,
    unreachable: f64,
}

pub(crate) struct Engine<'a> {
    pub input: &'a SimInput,
    /// Resolved world parameters (defaults + input.calibration).
    pub(crate) cal: Calibration,
    pub nodes: Vec<NodeRt>,
    pub(crate) models: Vec<&'static dyn ComponentModel>,
    pub events: Vec<SimEvent>,
    /// Multiplies client traffic; faults such as traffic-surge-3x change it.
    pub rate_multiplier: f64,
    pub now_ms: f64,
    pub(crate) fault_queue: FaultQueue,
    pub(crate) fault_rng: Pcg32,
    pub(crate) trace_rng: Pcg32,
    pub(crate) traces: Vec<Trace>,
    trace_every: u32,
    order: Vec<usize>,
    clients: Vec<usize>,
    ticks: u32,
    traffic_rng: Pcg32,
    hist: Histogram,
    totals: Totals,
    timeline: Vec<f32>,
    peak_busy: f64,
    peak_db_connections: f64,
    /// Share of reads that are static (workload.params.staticShare, plan 1b R9).
    pub(crate) static_share: f64,
    cache_ops: f64,
    /// Each node's stages as routed in this tick's forward pass; the reverse pass and the
    /// trace walk reuse them so all three see the same split (review fix).
    pub(crate) tick_stages: Vec<Vec<Stage>>,
    peak_queue_depth: f64,
    pub(crate) peak_instances: f64,
    tick_no: u32,
    throttled: f64,
    /// Behaviors (R17): friends per user, id effects and inbox writes so far.
    pub(crate) friends_per_user: f64,
    dup_ids: f64,
    out_of_order_ids: f64,
    inbox_writes: f64,
    static_at_edge: f64,
    static_hits: f64,
    cache_lookups: f64,
    cache_hits: f64,
}

/// Kahn's algorithm; ties broken by index (= node id order) for determinism.
fn topo_order(nodes: &[NodeRt]) -> Vec<usize> {
    let mut indeg = vec![0usize; nodes.len()];
    for n in nodes {
        for &(c, _) in &n.children {
            indeg[c] += 1;
        }
    }
    let mut ready: BTreeSet<usize> = (0..nodes.len()).filter(|&i| indeg[i] == 0).collect();
    let mut order = Vec::with_capacity(nodes.len());
    while let Some(i) = ready.pop_first() {
        order.push(i);
        for &(c, _) in &nodes[i].children {
            indeg[c] -= 1;
            if indeg[c] == 0 {
                ready.insert(c);
            }
        }
    }
    order
}

/// The stages a service calls, in order (plan 1b R5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum StageKind {
    Cache,
    Db,
    Storage,
    Http,
    Msg,
}

/// One group of downstream targets and the share of each class that goes through it.
#[derive(Clone)]
pub(crate) struct Stage {
    pub kind: StageKind,
    /// (child, edge kind, weight); weights add up to 1.
    pub targets: Vec<(usize, EdgeKind, f64)>,
    pub frac: [f64; CLASSES],
    /// Cache stages only: share of the reads the caches answer this tick.
    pub hit: f64,
    /// Downstream work per request of each class (fan-out, R17); 1 otherwise. Only routing
    /// uses it; success and latency follow one call.
    pub amp: [f64; CLASSES],
}

/// Equal weights, computed exactly as 1a did (`1.0 / len`).
fn equal(targets: Vec<(usize, EdgeKind)>) -> Vec<(usize, EdgeKind, f64)> {
    let w = 1.0 / targets.len() as f64;
    targets.into_iter().map(|(c, k)| (c, k, w)).collect()
}

impl<'a> Engine<'a> {
    pub fn new(input: &'a SimInput) -> Self {
        let mut sorted: Vec<&Node> = input.graph.nodes.iter().collect();
        sorted.sort_by(|a, b| a.id.cmp(&b.id));
        let index: BTreeMap<&str, usize> = sorted
            .iter()
            .enumerate()
            .map(|(i, n)| (n.id.as_str(), i))
            .collect();
        let cal = Calibration::resolve(input.calibration.as_ref());
        let models: Vec<&'static dyn ComponentModel> = sorted
            .iter()
            .map(|n| components::get(&n.kind).expect("graph was validated"))
            .collect();
        let mut nodes: Vec<NodeRt> = sorted
            .iter()
            .zip(&models)
            .map(|(n, m)| node_state(n, *m, &cal))
            .collect();
        for ((n, node), model) in nodes.iter_mut().zip(&sorted).zip(&models) {
            if let Some(layout) = model.cache_layout() {
                n.base_hit = cache::base_hit_ratio(cache::memory_gb(node), &cal);
                n.sharded = layout == Layout::Sharded;
                // A cache starts answering; a later failure shows from the next tick (R7).
                n.ok = [1.0; CLASSES];
                n.okd = [1.0; CLASSES];
            }
            if n.role == Role::Edge {
                // Static rate at the base traffic, shared by the CDN entries (R9).
                let w = &input.workload;
                let share = w.params.get("staticShare").copied().unwrap_or(0.0);
                let objects = w.params.get("staticObjects").copied().unwrap_or(10_000.0);
                let edges = sorted.iter().filter(|x| x.kind == "cdn").count().max(1) as f64;
                let rate = w.base_rps * (1.0 - w.write_ratio) * share / edges;
                n.base_hit = cdn::hit_ratio(rate, objects, cdn::ttl_s(node), cal.cache_key_skew);
            }
        }

        let mut edges: Vec<&Edge> = input.graph.edges.iter().collect();
        edges.sort_by(|a, b| (&a.from, &a.to, &a.id).cmp(&(&b.from, &b.to, &b.id)));
        for e in edges {
            let (from, to) = (index[e.from.as_str()], index[e.to.as_str()]);
            nodes[from].children.push((to, e.kind));
        }

        // A target's detection delay is the slowest of its balancers' health checks (R20).
        for (from, node) in sorted.iter().enumerate() {
            if nodes[from].role != Role::Balancer {
                continue;
            }
            let interval = components::num_or_zero(node, "healthCheckIntervalMs", 0.0);
            let threshold = components::num(node, "unhealthyThreshold", 2.0);
            let delay = interval * threshold;
            let kids: Vec<usize> = nodes[from].children.iter().map(|&(c, _)| c).collect();
            for c in kids {
                nodes[c].detect_ms = nodes[c].detect_ms.max(delay);
            }
        }
        // db-sequence ids need a database with auto-increment (postgres) behind every db edge.
        let mut events = Vec::new();
        for i in 0..nodes.len() {
            if nodes[i].id_gen == IdGen::DbSequence {
                let dbs: Vec<&str> = nodes[i]
                    .children
                    .iter()
                    .filter(|&&(_, k)| k == EdgeKind::Db)
                    .map(|&(c, _)| nodes[c].kind)
                    .collect();
                if dbs.is_empty() || dbs.iter().any(|k| *k != "postgres") {
                    nodes[i].id_fails = true;
                    events.push(SimEvent {
                        at_ms: 0,
                        node: Some(nodes[i].id.clone()),
                        code: "id.no-sequence".into(),
                        params: BTreeMap::new(),
                    });
                }
            }
        }
        let order = topo_order(&nodes);
        let clients = (0..nodes.len())
            .filter(|&i| nodes[i].role == Role::Client)
            .collect();
        let ticks = (libm::ceil(f64::from(input.duration_ms) / TICK_MS) as u32).max(1);
        let static_share = input
            .workload
            .params
            .get("staticShare")
            .copied()
            .unwrap_or(0.0);

        Engine {
            input,
            cal,
            nodes,
            models,
            events,
            rate_multiplier: 1.0,
            now_ms: 0.0,
            fault_queue: FaultQueue::new(&input.faults),
            fault_rng: Pcg32::new(input.seed ^ 0x5bd1_e995),
            trace_rng: Pcg32::new(input.seed ^ 0x9e37_79b9),
            traces: Vec::new(),
            trace_every: (ticks / TRACE_TARGET).max(1),
            order,
            clients,
            ticks,
            traffic_rng: Pcg32::new(input.seed),
            hist: Histogram::new(),
            totals: Totals::default(),
            timeline: Vec::new(),
            peak_busy: 0.0,
            peak_db_connections: 0.0,
            static_share,
            cache_ops: 0.0,
            tick_stages: Vec::new(),
            peak_queue_depth: 0.0,
            peak_instances: 0.0,
            tick_no: 0,
            throttled: 0.0,
            friends_per_user: input
                .workload
                .params
                .get("friendsPerUser")
                .copied()
                .unwrap_or(100.0),
            dup_ids: 0.0,
            out_of_order_ids: 0.0,
            inbox_writes: 0.0,
            static_at_edge: 0.0,
            static_hits: 0.0,
            cache_lookups: 0.0,
            cache_hits: 0.0,
        }
    }

    pub(crate) fn clients_slice(&self) -> &[usize] {
        &self.clients
    }

    // Workload values are checked by `validate_workload` before a run; none are substituted.
    pub fn timeout_ms(&self) -> f64 {
        self.input.workload.client_timeout_ms
    }

    fn write_ratio(&self) -> f64 {
        self.input.workload.write_ratio
    }

    fn rate_at(&self, t_ms: f64) -> f64 {
        let w = &self.input.workload;
        if w.traffic_end_ms.is_some_and(|end| t_ms >= f64::from(end)) {
            return 0.0;
        }
        let mut rate = w.base_rps;
        if let Some(s) = &w.surge {
            let start = f64::from(s.at_ms);
            if t_ms >= start && t_ms < start + f64::from(s.duration_ms) {
                rate *= s.factor;
            }
        }
        rate * self.rate_multiplier
    }

    pub fn run(&mut self) {
        for k in 0..self.ticks {
            self.now_ms = f64::from(k) * TICK_MS;
            self.tick_no = k;
            self.tick();
            if k % self.trace_every == 0 {
                self.sample_trace();
            }
            if (k + 1) % FRAME_EVERY_TICKS == 0 || k + 1 == self.ticks {
                self.record_frame();
            }
        }
    }

    fn tick(&mut self) {
        self.apply_due_faults();
        self.update_breakers();
        let lambda = self.rate_at(self.now_ms) * TICK_MS / 1000.0;
        let generated = match self.input.workload.arrivals.unwrap_or_default() {
            Arrivals::Poisson => self.traffic_rng.poisson(lambda),
            Arrivals::Uniform => {
                if lambda.is_finite() {
                    lambda.max(0.0)
                } else {
                    0.0
                }
            }
        };
        let write_ratio = self.write_ratio();

        for n in &mut self.nodes {
            n.inflow = [0.0; CLASSES];
            n.in_algo = [0.0; 3];
        }
        let share = generated / self.clients.len() as f64;
        for &c in &self.clients {
            let n = &mut self.nodes[c];
            n.inflow[W] = share * write_ratio;
            n.inflow[R] = share * (1.0 - write_ratio);
            if self.static_share > 0.0 {
                n.inflow[S] = n.inflow[R] * self.static_share;
                n.inflow[R] -= n.inflow[S];
            }
            if let Some(r) = n.retry.as_mut() {
                r.this_tick = vec![(0, n.inflow)];
                for (attempt, amount) in r.take_due(self.tick_no) {
                    r.sent += amount.iter().sum::<f64>();
                    for (slot, x) in n.inflow.iter_mut().zip(amount) {
                        *slot += x;
                    }
                    r.this_tick.push((attempt, amount));
                }
            }
        }

        self.tick_stages = (0..self.nodes.len()).map(|_| Vec::new()).collect();
        for k in 0..self.order.len() {
            let i = self.order[k];
            self.serve(i);
            self.forward(i);
        }
        self.track_peaks();
        for k in (0..self.order.len()).rev() {
            let i = self.order[k];
            self.resolve(i);
        }
        self.book_clients();
        self.autoscale();
    }

    /// Advances every circuit breaker at the start of a tick (R14).
    fn update_breakers(&mut self) {
        let now = self.now_ms;
        for n in &mut self.nodes {
            if let Some(code) = n.breaker.as_mut().and_then(|b| b.update(now, &self.cal)) {
                self.events.push(SimEvent {
                    at_ms: now as u32,
                    node: Some(n.id.clone()),
                    code: code.into(),
                    params: BTreeMap::new(),
                });
            }
        }
    }

    /// Where node i sends traffic this tick, as stages (plan 1b R5). Clients and balancers have
    /// one stage carrying every class; terminal kinds have none.
    pub(crate) fn stages(&self, i: usize) -> Vec<Stage> {
        let n = &self.nodes[i];
        let all = [1.0; CLASSES];
        match n.routing {
            Routing::Terminal | Routing::Queue => Vec::new(),
            Routing::Edge => {
                if n.children.is_empty() {
                    return Vec::new();
                }
                // Static hits stay at the edge; everything else goes to the origin.
                let hit = if n.instances_up > 0 { n.base_hit } else { 0.0 };
                vec![Stage {
                    kind: StageKind::Http,
                    targets: equal(n.children.clone()),
                    frac: [1.0, 1.0, 1.0 - hit],
                    hit,
                    amp: [1.0; CLASSES],
                }]
            }
            Routing::Client => {
                if n.children.is_empty() {
                    return Vec::new();
                }
                vec![Stage {
                    kind: StageKind::Http,
                    targets: equal(n.children.clone()),
                    frac: all,
                    hit: 0.0,
                    amp: [1.0; CLASSES],
                }]
            }
            Routing::Split => {
                // Targets the balancer believes alive: up, or lost but not noticed yet (R20).
                let alive: Vec<(usize, EdgeKind)> = n
                    .children
                    .iter()
                    .copied()
                    .filter(|&(c, _)| {
                        let ch = &self.nodes[c];
                        ch.instances_up > 0 || !ch.undetected.is_empty()
                    })
                    .collect();
                // Deep checks drop targets whose dependencies fail; with none left, fail open
                // sends to all of them anyway and fail closed sends nowhere.
                let up = if n.deep_check {
                    let healthy: Vec<(usize, EdgeKind)> = alive
                        .iter()
                        .copied()
                        .filter(|&(c, _)| self.nodes[c].deep_healthy)
                        .collect();
                    if healthy.is_empty() && n.fail_open {
                        alive
                    } else {
                        healthy
                    }
                } else {
                    alive
                };
                if up.is_empty() {
                    return Vec::new();
                }
                let targets = if n.kind == "lb" && n.algo > 0 {
                    // Least connections follows capacity (the fluid limit of joining the
                    // shortest queue); two choices sits halfway (R12).
                    let caps: Vec<f64> = up
                        .iter()
                        .map(|&(c, _)| {
                            let ch = &self.nodes[c];
                            let slow = f64::from(ch.slow.min(ch.instances_up));
                            ch.cap.rps * (f64::from(ch.instances_up) - slow + slow / ch.slow_factor)
                        })
                        .collect();
                    let total: f64 = caps.iter().sum();
                    let eq = 1.0 / up.len() as f64;
                    up.iter()
                        .zip(&caps)
                        .map(|(&(c, k), cap)| {
                            let lc = if total > 0.0 { cap / total } else { eq };
                            let w = if n.algo == 1 { lc } else { 0.5 * (eq + lc) };
                            (c, k, w)
                        })
                        .collect()
                } else if n.kind == "api-gateway" {
                    let shares: Vec<f64> =
                        up.iter().map(|&(c, _)| self.nodes[c].route_share).collect();
                    up.iter()
                        .zip(api_gateway::route_weights(&shares))
                        .map(|(&(c, k), w)| (c, k, w))
                        .collect()
                } else {
                    equal(up)
                };
                vec![Stage {
                    kind: StageKind::Http,
                    targets,
                    frac: all,
                    hit: 0.0,
                    amp: [1.0; CLASSES],
                }]
            }
            Routing::Stages => self.service_stages(i),
        }
    }

    fn service_stages(&self, i: usize) -> Vec<Stage> {
        let n = &self.nodes[i];
        let mut groups: BTreeMap<StageKind, Vec<(usize, EdgeKind)>> = BTreeMap::new();
        for &(c, kind) in &n.children {
            let stage = match kind {
                EdgeKind::Cache => StageKind::Cache,
                EdgeKind::Db => StageKind::Db,
                EdgeKind::Msg => StageKind::Msg,
                EdgeKind::Http if self.nodes[c].role == Role::Storage => StageKind::Storage,
                EdgeKind::Http => StageKind::Http,
            };
            groups.entry(stage).or_default().push((c, kind));
        }
        let fanout = n.fanout;
        let friends = self.friends_per_user;
        let hit = groups
            .get(&StageKind::Cache)
            .map_or(0.0, |caches| self.cache_hit(caches));
        let miss = if groups.contains_key(&StageKind::Cache) {
            1.0 - hit
        } else {
            1.0
        };
        groups
            .into_iter()
            .map(|(kind, targets)| Stage {
                kind,
                frac: match kind {
                    StageKind::Cache => [1.0, 0.0, 0.0],
                    StageKind::Db => [miss, 1.0, 0.0],
                    StageKind::Storage => [0.0, 0.0, 1.0],
                    StageKind::Http => [1.0; CLASSES],
                    StageKind::Msg => [0.0, 1.0, 0.0],
                },
                hit: if kind == StageKind::Cache { hit } else { 0.0 },
                amp: match (fanout, kind) {
                    (Fanout::OnWrite, StageKind::Db | StageKind::Msg) => [1.0, friends, 1.0],
                    (Fanout::OnRead, StageKind::Db) => [friends, 1.0, 1.0],
                    _ => [1.0; CLASSES],
                },
                targets: equal(targets),
            })
            .collect()
    }

    /// Share of reads the given caches answer this tick (plan 1b R7): each cache's hit ratio
    /// times its lookup success on the previous tick, so a failing cache makes lookups miss.
    fn cache_hit(&self, caches: &[(usize, EdgeKind)]) -> f64 {
        let w = 1.0 / caches.len() as f64;
        caches
            .iter()
            .map(|&(c, _)| {
                let n = &self.nodes[c];
                w * n.hit_ratio() * n.ok[R]
            })
            .sum()
    }

    fn serve(&mut self, i: usize) {
        let n = &mut self.nodes[i];
        n.served = [0.0; CLASSES];
        n.rejected = 0.0;
        n.busy = 0.0;
        n.wait_ms = 0.0;
        n.lat_ms = 0.0;
        n.fail_reject = [0.0; CLASSES];
        n.fail_down = [0.0; CLASSES];
        n.throttle = 0.0;
        if !n.undetected.is_empty() {
            let now = self.now_ms;
            let before = n.undetected.len();
            n.undetected.retain(|&t| t > now);
            if n.undetected.len() < before {
                self.events.push(SimEvent {
                    at_ms: now as u32,
                    node: Some(n.id.clone()),
                    code: "health.detected".into(),
                    params: BTreeMap::new(),
                });
            }
        }

        if n.role == Role::Client {
            n.served = n.inflow;
            return;
        }
        if n.instances_up == 0 {
            n.fail_down = [1.0; CLASSES];
            n.queue = 0.0;
            return;
        }
        // Per-client rate limit at an entry (R15): clients are uniform, so the excess share of
        // each client's rate (as this entry sees it, retries included) is turned away.
        let arriving_now: f64 = n.inflow.iter().sum();
        if n.rate_limit_rpm > 0.0 && n.is_entry && arriving_now > 0.0 {
            let clients = f64::from(self.input.workload.clients.max(1));
            let per_client = arriving_now * 1000.0 / TICK_MS / clients;
            let theta = (1.0 - n.rate_limit_rpm / 60.0 / per_client).max(0.0);
            if theta > 0.0 {
                let arriving: f64 = n.inflow.iter().sum();
                self.throttled += arriving * theta;
                for x in &mut n.inflow {
                    *x *= 1.0 - theta;
                }
                n.throttle = theta;
            }
        }
        // Requests sent to lost instances nobody noticed yet fail (R20).
        let dead_share = if n.undetected.is_empty() {
            0.0
        } else {
            let dead = n.undetected.len() as f64;
            dead / (f64::from(n.instances_up) + dead)
        };
        if dead_share > 0.0 {
            for x in &mut n.inflow {
                *x *= 1.0 - dead_share;
            }
        }
        // Presence heartbeats (R17) take capacity here but go no further.
        let heartbeats = n.presence.map_or(0.0, |p| {
            f64::from(self.input.workload.clients) * TICK_MS / p.heartbeat_ms
        });
        n.inflow[R] += heartbeats;
        let mut ctx = StepCtx {
            now_ms: self.now_ms,
            events: &mut self.events,
        };
        self.models[i].step(n, &mut ctx);
        if heartbeats > 0.0 {
            let arriving: f64 = n.inflow.iter().sum();
            let served: f64 = n.served.iter().sum();
            let hb_served = if arriving > 0.0 {
                served * heartbeats / arriving
            } else {
                0.0
            };
            n.inflow[R] -= heartbeats;
            n.served[R] = (n.served[R] - hb_served).max(0.0);
        }
        if dead_share > 0.0 {
            for f in &mut n.fail_down {
                *f = dead_share + (1.0 - dead_share) * *f;
            }
        }
        if n.id_fails {
            // No id can be issued, so every write fails here (R17).
            n.fail_reject[W] = 1.0;
        } else if n.id_gen != IdGen::None {
            let (dup, ooo) = id_effects(n.id_gen, n.served[W], TICK_MS);
            self.dup_ids += dup;
            self.out_of_order_ids += ooo;
        }
        if n.fanout == Fanout::OnWrite {
            self.inbox_writes += n.served[W] * self.friends_per_user;
        }
        if n.throttle > 0.0 {
            let theta = n.throttle;
            for f in &mut n.fail_reject {
                *f = theta + (1.0 - theta) * *f;
            }
        }
    }

    /// Queues hand their backlog to their consumers, at most each consumer's free capacity
    /// this tick, split in proportion to it (plan 1b R8). Messages travel as writes.
    fn drain_queue(&mut self, i: usize) {
        let children = self.nodes[i].children.clone();
        let free: Vec<f64> = children
            .iter()
            .map(|&(c, _)| {
                let ch = &self.nodes[c];
                let per_tick = ch.cap.rps * f64::from(ch.instances_up) * TICK_MS / 1000.0;
                // Room left after its own backlog and what other parents already sent it.
                let sent: f64 = ch.inflow.iter().sum();
                (per_tick - ch.queue - sent).max(0.0)
            })
            .collect();
        let total: f64 = free.iter().sum();
        let drain = self.nodes[i].queue.min(total);
        if drain <= 0.0 {
            return;
        }
        self.nodes[i].queue -= drain;
        self.nodes[i].served[W] = drain;
        for (&(c, _), f) in children.iter().zip(&free) {
            self.nodes[c].inflow[W] += drain * f / total;
        }
    }

    fn forward(&mut self, i: usize) {
        if self.nodes[i].routing == Routing::Queue {
            // Depth after this tick's arrivals, before draining, so a burst that drains in the
            // same tick still shows.
            let depth = self.nodes[i].queue;
            self.peak_queue_depth = self.peak_queue_depth.max(depth);
            if self.nodes[i].instances_up > 0 {
                self.drain_queue(i);
            }
            return;
        }
        let stages = self.stages(i);
        self.tick_stages[i] = stages.clone();
        let served = self.nodes[i].served;
        if self.nodes[i].routing == Routing::Edge {
            // With no origin the edge answers every static request itself.
            let hit = if stages.is_empty() {
                1.0
            } else {
                stages[0].hit
            };
            self.static_at_edge += served[S];
            self.static_hits += served[S] * hit;
        }
        for st in &stages {
            if st.kind == StageKind::Cache {
                self.cache_lookups += served[R];
                self.cache_hits += served[R] * st.hit;
            }
        }
        let pass = self.nodes[i]
            .breaker
            .as_ref()
            .map_or(1.0, |b| b.pass(&self.cal));
        let algo = if self.nodes[i].routing == Routing::Split {
            usize::from(self.nodes[i].algo)
        } else {
            0
        };
        for st in stages {
            for (c, _, w) in st.targets {
                let w = if pass < 1.0 { w * pass } else { w };
                let sent: f64 = (0..CLASSES)
                    .map(|k| served[k] * st.frac[k] * w * st.amp[k])
                    .sum();
                self.nodes[c].in_algo[algo] += sent;
                let inflow = &mut self.nodes[c].inflow;
                for (k, slot) in inflow.iter_mut().enumerate() {
                    *slot += served[k] * st.frac[k] * w * st.amp[k];
                }
            }
        }
    }

    fn track_peaks(&mut self) {
        for n in &self.nodes {
            if n.role == Role::Client {
                continue;
            }
            self.peak_busy = self.peak_busy.max(n.busy);
            if n.role == Role::Cache {
                self.cache_ops += n.served[R] + n.served[W] + n.served[S];
            }
            if n.role == Role::Database {
                let conns =
                    (n.served[R] + n.served[W] + n.served[S]) * n.lat_ms / TICK_MS + n.queue;
                self.peak_db_connections = self.peak_db_connections.max(conns);
            }
        }
    }

    fn resolve(&mut self, i: usize) {
        let stages = std::mem::take(&mut self.tick_stages[i]);
        let routing = self.nodes[i].routing;
        // Per class: (ok, ok-or-rejected, downstream latency).
        let mut down = [(0.0, 0.0, 0.0); CLASSES];
        if stages.is_empty() {
            let answers = !matches!(routing, Routing::Client | Routing::Split);
            if answers {
                down = [(1.0, 1.0, 0.0); CLASSES];
            }
        } else {
            for (k, d) in down.iter_mut().enumerate() {
                let (mut ok, mut okd, mut lat) = (1.0, 1.0, 0.0);
                for st in &stages {
                    let mut acc = (0.0, 0.0, 0.0);
                    for &(c, kind, w) in &st.targets {
                        let ch = &self.nodes[c];
                        acc.0 += w * ch.ok[k];
                        acc.1 += w * ch.okd[k];
                        acc.2 += w * (self.cal.edge_delay_ms(kind) + ch.path_lat[k]);
                    }
                    let f = st.frac[k];
                    // A cache miss or a failed lookup falls through to the next stage.
                    if st.kind != StageKind::Cache {
                        ok *= (1.0 - f) + f * acc.0;
                        okd *= (1.0 - f) + f * acc.1;
                    }
                    lat += f * acc.2;
                }
                *d = (ok, okd, lat);
            }
        }
        let served = self.nodes[i].served;
        if !stages.is_empty() {
            if let Some(b) = self.nodes[i].breaker.as_mut() {
                // Calls the breaker held back fail fast: rejected, no downstream wait (R14).
                let pass = b.pass(&self.cal);
                let (mut failed, mut total) = (0.0, 0.0);
                for (k, d) in down.iter_mut().enumerate() {
                    if stages.iter().any(|st| st.frac[k] > 0.0) {
                        total += served[k] * pass;
                        failed += served[k] * pass * (1.0 - d.0);
                    }
                    *d = (pass * d.0, pass * d.1 + (1.0 - pass), pass * d.2);
                }
                b.record(failed, total);
            }
        }
        if !stages.is_empty() && served.iter().any(|&x| x > 0.0) {
            // A deep health check passes while every class this node sends downstream mostly
            // succeeds there (R20).
            self.nodes[i].deep_healthy = (0..CLASSES)
                .filter(|&k| served[k] > 0.0 && stages.iter().any(|st| st.frac[k] > 0.0))
                .all(|k| down[k].0 >= 0.5);
        }
        let n = &mut self.nodes[i];
        for (k, &(cok, cokd, clat)) in down.iter().enumerate() {
            n.ok[k] = (1.0 - n.fail_down[k]) * (1.0 - n.fail_reject[k]) * cok;
            n.okd[k] = (1.0 - n.fail_down[k]) * cokd;
            n.path_lat[k] = n.lat_ms + clat;
            if n.setup_ms > 0.0 {
                n.path_lat[k] += n.setup_ms;
            }
        }
        self.tick_stages[i] = stages;
    }

    fn book_clients(&mut self) {
        let timeout = self.timeout_ms();
        for k in 0..self.clients.len() {
            let c = self.clients[k];
            if self.nodes[c].retry.is_some() {
                self.book_with_retries(c, timeout);
                continue;
            }
            let lat = self.nodes[c].path_lat;
            let prev = self.nodes[c].prev_path_lat.replace(lat).unwrap_or(lat);
            let (g, ok, okd) = {
                let n = &self.nodes[c];
                (n.inflow, n.ok, n.okd)
            };
            let generated = g[R] + g[W] + g[S];
            if generated <= 0.0 {
                continue;
            }
            let unreachable = g[R] * (1.0 - okd[R]) + g[W] * (1.0 - okd[W]) + g[S] * (1.0 - okd[S]);
            let rejected =
                g[R] * (okd[R] - ok[R]) + g[W] * (okd[W] - ok[W]) + g[S] * (okd[S] - ok[S]);
            // Computed as the remainder so the four buckets always add up to the total.
            let good = generated - unreachable - rejected;
            self.totals.total += generated;
            self.totals.unreachable += unreachable;
            self.totals.rejected += rejected;
            // One latency window when every class with traffic sees the same latency (every 1a
            // design); otherwise each class is booked over its own window (plan 1b R6).
            let classes: Vec<usize> = (0..CLASSES).filter(|&k| g[k] > 0.0).collect();
            let first = classes[0];
            if classes
                .iter()
                .all(|&k| lat[k] == lat[first] && prev[k] == prev[first])
            {
                self.book_window(prev[first], lat[first], good, timeout);
            } else {
                let mut left = good;
                for (j, &k) in classes.iter().enumerate() {
                    let part = if j + 1 == classes.len() {
                        left
                    } else {
                        g[k] * ok[k]
                    };
                    left -= part;
                    self.book_window(prev[k], lat[k], part.max(0.0), timeout);
                }
            }
        }
    }

    /// Books a client that retries (R13): each attempt group shares this tick's outcome
    /// fractions; failed attempts are rescheduled until their last attempt.
    fn book_with_retries(&mut self, c: usize, timeout: f64) {
        let lat = self.nodes[c].path_lat;
        let prev = self.nodes[c].prev_path_lat.replace(lat).unwrap_or(lat);
        let (g, ok, okd) = {
            let n = &self.nodes[c];
            (n.inflow, n.ok, n.okd)
        };
        let generated: f64 = g.iter().sum();
        if generated <= 0.0 {
            return;
        }
        let mut unreach = 0.0;
        let mut rej = 0.0;
        let (mut lat_m, mut prev_m) = (0.0, 0.0);
        for k in 0..CLASSES {
            unreach += g[k] * (1.0 - okd[k]);
            rej += g[k] * (okd[k] - ok[k]);
            lat_m += g[k] * lat[k];
            prev_m += g[k] * prev[k];
        }
        let (fu, fr) = (unreach / generated, rej / generated);
        let fg = (1.0 - fu - fr).max(0.0);
        let (lat_m, prev_m) = (lat_m / generated, prev_m / generated);
        let (lo, hi) = (prev_m.min(lat_m), prev_m.max(lat_m));
        let tf = timed_out_fraction(lo, hi, timeout);
        let base = self.cal.retry_base_ms;
        let tick = self.tick_no;
        let mut r = self.nodes[c].retry.take().expect("checked by caller");
        for (attempt, amount) in std::mem::take(&mut r.this_tick) {
            let a: f64 = amount.iter().sum();
            if a <= 0.0 {
                continue;
            }
            if attempt == 0 {
                self.totals.total += a;
            }
            let good = a * fg * (1.0 - tf);
            let mix = [a * fu, a * fr, a * fg * tf];
            let failed: f64 = mix.iter().sum();
            self.totals.ok += good;
            spread(&mut self.hist, lo, hi.min(timeout), good);
            if attempt < r.max && failed > 0.0 {
                let due = tick + r.backoff_ticks(attempt + 1, base, TICK_MS);
                let entry = r
                    .schedule
                    .entry((due, attempt + 1))
                    .or_insert(([0.0; CLASSES], [0.0; 3]));
                for k in 0..CLASSES {
                    entry.0[k] += amount[k] * failed / a;
                }
                for (m, x) in entry.1.iter_mut().zip(mix) {
                    *m += x;
                }
            } else {
                self.totals.unreachable += mix[0];
                self.totals.rejected += mix[1];
                self.totals.timed_out += mix[2];
                spread(&mut self.hist, lo.max(timeout), hi, mix[2]);
            }
        }
        self.nodes[c].retry = Some(r);
    }

    /// Books `good` answered requests whose latency moved from `prev` to `lat` this tick.
    fn book_window(&mut self, prev: f64, lat: f64, good: f64, timeout: f64) {
        let (lo, hi) = (prev.min(lat), prev.max(lat));
        let timed_out = good * timed_out_fraction(lo, hi, timeout);
        let ok = good - timed_out;
        self.totals.timed_out += timed_out;
        self.totals.ok += ok;
        // Record actual latencies: answered requests over [lo, min(hi, T)], timed-out ones
        // over [max(lo, T), hi] (they still waited that long; p95 can exceed the timeout).
        spread(&mut self.hist, lo, hi.min(timeout), ok);
        spread(&mut self.hist, lo.max(timeout), hi, timed_out);
    }

    fn record_frame(&mut self) {
        for n in &self.nodes {
            let in_flight =
                (n.served[R] + n.served[W] + n.served[S]) * n.lat_ms / TICK_MS + n.queue;
            let up = if n.instances_up > 0 { 1.0 } else { 0.0 };
            self.timeline.extend_from_slice(&[
                in_flight as f32,
                n.queue as f32,
                n.busy as f32,
                n.rejected as f32,
                up,
            ]);
        }
    }

    fn reachable(&self) -> BTreeSet<usize> {
        let mut seen: BTreeSet<usize> = self.clients.iter().copied().collect();
        let mut stack: Vec<usize> = self.clients.clone();
        while let Some(i) = stack.pop() {
            for &(c, _) in &self.nodes[i].children {
                if seen.insert(c) {
                    stack.push(c);
                }
            }
        }
        seen
    }

    pub fn finish(mut self) -> SimResult {
        // Retries still waiting when the run ends: booked by how their last attempt failed.
        let mut retries_sent = None;
        for n in &self.nodes {
            if let Some(r) = &n.retry {
                let [u, rj, to] = r.leftover();
                self.totals.unreachable += u;
                self.totals.rejected += rj;
                self.totals.timed_out += to;
                *retries_sent.get_or_insert(0.0) += r.sent;
            }
        }
        let t = &self.totals;
        let duration_s = f64::from(self.input.duration_ms.max(1)) / 1000.0;
        let spof_count = self
            .reachable()
            .into_iter()
            .filter(|&i| self.nodes[i].role != Role::Client && self.nodes[i].instances_total == 1)
            .count() as u32;
        let exposed_backends = self
            .clients
            .iter()
            .flat_map(|&c| self.nodes[c].children.iter())
            .filter(|&&(target, _)| !self.nodes[target].is_entry)
            .count() as u32;
        // Autoscaled nodes pay for the instances they ran, averaged over the run (R16).
        let run_ms = f64::from(self.ticks) * TICK_MS;
        let cost_per_month = self
            .nodes
            .iter()
            .map(|n| match &n.autoscaler {
                Some(a) => a.unit_cost * (a.instance_ms / run_ms),
                None => n.cost,
            })
            .sum();
        let has_queue = self.nodes.iter().any(|n| n.role == Role::Queue);
        let presence = self.nodes.iter().find_map(|n| n.presence);
        let param = |k: &str| self.input.workload.params.get(k).copied().unwrap_or(0.0);

        let metrics = Metrics {
            p50: self.hist.percentile(0.50),
            p95: self.hist.percentile(0.95),
            p99: self.hist.percentile(0.99),
            availability: if t.total > 0.0 { t.ok / t.total } else { 1.0 },
            throughput_rps: t.ok / duration_s,
            cost_per_month,
            spof_count,
            exposed_backends,
            peak_busy: self.peak_busy,
            peak_db_connections: self.peak_db_connections,
            cache_ops: self.cache_ops,
            cache_hit_ratio: self.nodes.iter().any(|n| n.role == Role::Cache).then(|| {
                if self.cache_lookups > 0.0 {
                    self.cache_hits / self.cache_lookups
                } else {
                    0.0
                }
            }),
            peak_queue_depth: has_queue.then_some(self.peak_queue_depth),
            retries_sent,
            duplicate_ids: self
                .nodes
                .iter()
                .any(|n| n.id_gen != IdGen::None)
                .then_some(self.dup_ids),
            out_of_order_ids: self
                .nodes
                .iter()
                .any(|n| n.id_gen != IdGen::None)
                .then_some(self.out_of_order_ids),
            status_flaps: presence.map(|p| {
                let per_min = param("dropsPerUserPerMin");
                let drops = f64::from(self.input.workload.clients) * per_min / 60.0 * duration_s;
                drops * p.flap_chance(param("dropMs"))
            }),
            stale_online: presence.map(|p| param("leavesPerSec") * p.stale_ms() / 1000.0),
            inbox_writes_per_sec: self
                .nodes
                .iter()
                .any(|n| n.fanout != Fanout::None)
                .then_some(self.inbox_writes / duration_s),
            requests_throttled: self
                .nodes
                .iter()
                .any(|n| n.rate_limit_rpm > 0.0)
                .then_some(self.throttled),
            peak_instances: self
                .nodes
                .iter()
                .any(|n| n.autoscaler.is_some())
                .then_some(self.peak_instances),
            cdn_hit_ratio: self.nodes.iter().any(|n| n.role == Role::Edge).then(|| {
                if self.static_at_edge > 0.0 {
                    self.static_hits / self.static_at_edge
                } else {
                    0.0
                }
            }),
            lost_messages: has_queue.then(|| {
                self.nodes
                    .iter()
                    .filter(|n| n.role == Role::Queue)
                    .map(|n| n.lost_messages)
                    .sum()
            }),
            requests_total: t.total,
            requests_ok: t.ok,
            requests_rejected: t.rejected,
            requests_timed_out: t.timed_out,
            requests_unreachable: t.unreachable,
            ..Metrics::default()
        };

        SimResult {
            engine_version: crate::engine_version().to_string(),
            metrics,
            timeline: Timeline {
                frame_ms: (TICK_MS as u32) * FRAME_EVERY_TICKS,
                node_ids: self.nodes.iter().map(|n| n.id.clone()).collect(),
                fields: TIMELINE_FIELDS.iter().map(|s| s.to_string()).collect(),
                data: self.timeline,
            },
            traces: self.traces,
            events: self.events,
        }
    }
}

#[cfg(test)]
mod timeout_tests {
    use super::timed_out_fraction;

    #[test]
    fn a_steady_latency_is_all_or_nothing() {
        assert_eq!(timed_out_fraction(900.0, 900.0, 1000.0), 0.0);
        assert_eq!(
            timed_out_fraction(1000.0, 1000.0, 1000.0),
            0.0,
            "exactly at the timeout is ok"
        );
        assert_eq!(timed_out_fraction(1000.5, 1000.5, 1000.0), 1.0);
    }

    #[test]
    fn a_window_below_the_timeout_is_ok() {
        assert_eq!(timed_out_fraction(300.0, 800.0, 1000.0), 0.0);
    }

    #[test]
    fn a_window_above_the_timeout_times_out() {
        assert_eq!(timed_out_fraction(1100.0, 1600.0, 1000.0), 1.0);
    }

    #[test]
    fn partial_overlap_times_out_the_share_above_the_timeout() {
        // Window [600, 1100]; 100 of its 500 ms lie above T = 1000.
        assert!((timed_out_fraction(600.0, 1100.0, 1000.0) - 0.2).abs() < 1e-12);
    }
}
