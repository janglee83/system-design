//! Component registry. Each kind lives in its own file; adding a kind means one new file and
//! one line in REGISTRY. Components read world parameters from `Calibration`, never from
//! constants, so every number is overridable per run.

pub mod api_gateway;
pub mod cache;
pub mod cdn;
mod client;
mod kv_store;
mod lb;
mod object_storage;
pub mod postgres;
mod queue;
mod serve;
mod state;
mod third_party;
mod web_server;
mod worker;

pub use serve::serve_queue;
pub use state::{NodeState, StepCtx, CLASSES, R, S, W};

use crate::calibration::Calibration;
use crate::types::{ConfigValue, EdgeKind, FaultKind, Node};
use serde::{Deserialize, Serialize};

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Role {
    Client,
    Balancer,
    Service,
    Database,
    Cache,
    Queue,
    Edge,
    Storage,
    External,
}

/// How a kind passes work downstream (plan 1b R1, R5). Derived from the role by default.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Routing {
    /// Clients: spread over every child.
    Client,
    /// Balancers and gateways: spread over healthy children.
    Split,
    /// Services: call children stage by stage (cache, db, storage, http, msg).
    Stages,
    /// Answers by itself: databases, caches, storage, external services.
    Terminal,
    /// Accepts messages into a backlog and drains them to consumers.
    Queue,
    /// CDN: serves static hits at the edge, the rest goes to its origin children.
    Edge,
}

impl Routing {
    pub fn of(role: Role) -> Routing {
        match role {
            Role::Client => Routing::Client,
            Role::Balancer => Routing::Split,
            Role::Service => Routing::Stages,
            Role::Queue => Routing::Queue,
            Role::Edge => Routing::Edge,
            Role::Database | Role::Cache | Role::Storage | Role::External => Routing::Terminal,
        }
    }
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum FieldKind {
    Number,
    Choice,
    /// On/off; the value is a JSON boolean.
    Toggle,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConfigField {
    pub key: String,
    pub kind: FieldKind,
    pub default: ConfigValue,
    pub min: Option<f64>,
    pub max: Option<f64>,
    /// Number fields only: the value must be a whole number (counts such as vCPUs or replicas).
    pub integer: bool,
    pub options: Vec<String>,
}

impl ConfigField {
    /// A number in `min..=max`. Validation rejects anything else with `config.invalid`.
    pub fn number(key: &str, default: f64, min: f64, max: f64) -> Self {
        ConfigField {
            key: key.into(),
            kind: FieldKind::Number,
            default: ConfigValue::Num(default),
            min: Some(min),
            max: Some(max),
            integer: false,
            options: vec![],
        }
    }
    /// A whole number in `min..=max`.
    pub fn integer(key: &str, default: f64, min: f64, max: f64) -> Self {
        ConfigField {
            integer: true,
            ..Self::number(key, default, min, max)
        }
    }
    /// True when `value` satisfies this field's kind, range, integrality and options.
    pub fn accepts(&self, value: &ConfigValue) -> bool {
        match self.kind {
            FieldKind::Number => value.as_f64().is_some_and(|v| {
                v.is_finite()
                    && self.min.is_none_or(|m| v >= m)
                    && self.max.is_none_or(|m| v <= m)
                    && (!self.integer || libm::trunc(v) == v)
            }),
            FieldKind::Choice => value
                .as_str()
                .is_some_and(|v| self.options.iter().any(|o| o == v)),
            FieldKind::Toggle => value.as_bool().is_some(),
        }
    }
    /// An on/off switch.
    pub fn toggle(key: &str, default: bool) -> Self {
        ConfigField {
            key: key.into(),
            kind: FieldKind::Toggle,
            default: ConfigValue::Bool(default),
            min: None,
            max: None,
            integer: false,
            options: vec![],
        }
    }
    pub fn choice(key: &str, default: &str, options: &[&str]) -> Self {
        ConfigField {
            key: key.into(),
            kind: FieldKind::Choice,
            default: ConfigValue::Str(default.into()),
            min: None,
            max: None,
            integer: false,
            options: options.iter().map(|s| s.to_string()).collect(),
        }
    }
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ComponentMeta {
    pub kind: String,
    /// i18n key for the display name, resolved by the UI (engine never emits prose).
    pub label_key: String,
    pub category: String,
    pub role: Role,
    pub accepts: Vec<EdgeKind>,
    pub is_entry: bool,
    pub fields: Vec<ConfigField>,
    /// Fault kinds that can hit a node of this kind (sorted by enum order).
    pub faults: Vec<FaultKind>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Capacity {
    /// Requests per second one instance completes at 100% busy.
    pub rps: f64,
    /// Service time of one request on an idle instance.
    pub service_ms: f64,
    /// Requests one instance can hold waiting before it rejects new work.
    pub max_queue: f64,
    /// How latency responds to load. `None`: service time plus FIFO queue wait (the web tier,
    /// fitted to the reference runs). `Some(cap)`: service / (1 - min(utilization, cap)) plus
    /// queue wait, a knee that warns before overload (balancers and databases).
    pub latency_knee: Option<f64>,
}

pub trait ComponentModel: Sync {
    fn kind(&self) -> &'static str;
    fn meta(&self) -> ComponentMeta;
    fn instances(&self, node: &Node) -> u32 {
        node.replicas.max(1)
    }
    fn capacity_per_instance(&self, node: &Node, cal: &Calibration) -> Capacity;
    fn cost_per_month(&self, node: &Node, cal: &Calibration) -> f64;
    /// How work leaves this kind. Derived from the role unless a kind needs otherwise.
    fn routing(&self) -> Routing {
        Routing::of(self.meta().role)
    }
    /// Caches only: how the kind spreads keys over its instances (R7).
    fn cache_layout(&self) -> Option<cache::Layout> {
        None
    }
    /// One tick of serving (spec 6.2). Fills `served`, `rejected`, `busy`, `wait_ms`, `lat_ms`
    /// and the failure fractions from `inflow` and the queue. The default is the 1a queue.
    fn step(&self, st: &mut NodeState, ctx: &mut StepCtx) {
        serve_queue(st, ctx);
    }
}

/// Sorted by kind so listings are stable.
static REGISTRY: [&dyn ComponentModel; 13] = [
    &api_gateway::ApiGateway,
    &cdn::Cdn,
    &client::Client,
    &kv_store::KvStore,
    &lb::LoadBalancer,
    &cache::MEMCACHED,
    &object_storage::ObjectStorage,
    &postgres::Postgres,
    &queue::Queue,
    &cache::REDIS,
    &third_party::ThirdParty,
    &web_server::WebServer,
    &worker::Worker,
];

pub fn get(kind: &str) -> Option<&'static dyn ComponentModel> {
    REGISTRY.iter().copied().find(|c| c.kind() == kind)
}

pub fn list_components() -> Vec<ComponentMeta> {
    REGISTRY.iter().map(|c| c.meta()).collect()
}

/// Positive numeric config value, or `default` when missing, non-numeric or not positive.
pub fn num(node: &Node, key: &str, default: f64) -> f64 {
    match node.config.get(key).and_then(ConfigValue::as_f64) {
        Some(v) if v.is_finite() && v > 0.0 => v,
        _ => default,
    }
}

/// Non-negative numeric config value (0 allowed), or `default`.
pub fn num_or_zero(node: &Node, key: &str, default: f64) -> f64 {
    match node.config.get(key).and_then(ConfigValue::as_f64) {
        Some(v) if v.is_finite() && v >= 0.0 => v,
        _ => default,
    }
}

/// Config keys any node may set to override its own capacity and price.
/// Fields shared by `web-server` and `worker`: autoscaling (R16), circuit breaker (R14) and
/// behaviors (R17).
pub fn service_fields() -> Vec<ConfigField> {
    vec![
        ConfigField::toggle("autoscale", false),
        ConfigField::integer("maxReplicas", 10.0, 1.0, 1000.0),
        ConfigField::number("targetBusy", 0.6, 0.1, 0.95),
        ConfigField::toggle("circuitBreaker", false),
    ]
    .into_iter()
    .chain(behavior_fields())
    .collect()
}

/// Behavior fields shared by `web-server` and `worker` (spec 6.4, plan 1b R17).
pub fn behavior_fields() -> Vec<ConfigField> {
    vec![
        ConfigField::choice(
            "idGenerator",
            "none",
            &["none", "uuid", "snowflake", "db-sequence", "timestamp"],
        ),
        ConfigField::toggle("presence", false),
        ConfigField::number("heartbeatMs", 5_000.0, 100.0, 60_000.0),
        ConfigField::number("offlineAfterMs", 15_000.0, 100.0, 600_000.0),
        ConfigField::choice("fanout", "none", &["none", "on-write", "on-read"]),
    ]
}

/// Per-client requests per minute an entry lets through; 0 is off (R15).
pub fn rate_limit_field() -> ConfigField {
    ConfigField::number("rateLimitRpm", 0.0, 0.0, 1_000_000.0)
}

/// Config key a gateway child sets for its share of the gateway's calls (R24).
pub const ROUTE_SHARE: &str = "routeShare";

pub const NODE_OVERRIDE_KEYS: [&str; 3] = ["rpsPerInstance", "serviceMs", "costPerMonth"];

/// Capacity after per-node overrides `rpsPerInstance` (> 0) and `serviceMs` (>= 0).
/// Invalid values are rejected by validation before a run, so they are ignored here.
pub fn effective_capacity(model: &dyn ComponentModel, node: &Node, cal: &Calibration) -> Capacity {
    let mut cap = model.capacity_per_instance(node, cal);
    if let Some(v) = node
        .config
        .get("rpsPerInstance")
        .and_then(ConfigValue::as_f64)
    {
        if v.is_finite() && v > 0.0 {
            cap.rps = v;
        }
    }
    if let Some(v) = node.config.get("serviceMs").and_then(ConfigValue::as_f64) {
        if v.is_finite() && v >= 0.0 {
            cap.service_ms = v;
        }
    }
    cap
}

/// Monthly cost after the per-node override `costPerMonth` (price of ONE instance).
pub fn effective_cost(model: &dyn ComponentModel, node: &Node, cal: &Calibration) -> f64 {
    match node
        .config
        .get("costPerMonth")
        .and_then(ConfigValue::as_f64)
    {
        Some(v) if v.is_finite() && v >= 0.0 => v * f64::from(model.instances(node)),
        _ => model.cost_per_month(node, cal),
    }
}

pub(crate) fn meta(
    kind: &str,
    category: &str,
    role: Role,
    accepts: &[EdgeKind],
    is_entry: bool,
    fields: Vec<ConfigField>,
    faults: &[FaultKind],
) -> ComponentMeta {
    let mut faults = faults.to_vec();
    faults.sort();
    ComponentMeta {
        faults,
        kind: kind.into(),
        label_key: format!("component.{kind}"),
        category: category.into(),
        role,
        accepts: accepts.to_vec(),
        is_entry,
        fields,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calibration::Calibration;
    use crate::types::{ConfigValue, EdgeKind, Node};

    fn node(kind: &str, replicas: u32, config: &[(&str, f64)]) -> Node {
        Node {
            id: "n".into(),
            kind: kind.into(),
            label: String::new(),
            replicas,
            config: config
                .iter()
                .map(|(k, v)| (k.to_string(), ConfigValue::Num(*v)))
                .collect(),
        }
    }

    fn cal() -> Calibration {
        Calibration::default()
    }

    #[test]
    fn registry_lists_kinds_in_order() {
        let kinds: Vec<String> = list_components().into_iter().map(|m| m.kind).collect();
        assert_eq!(
            kinds,
            vec![
                "api-gateway",
                "cdn",
                "client",
                "kv-store",
                "lb",
                "memcached",
                "object-storage",
                "postgres",
                "queue",
                "redis",
                "third-party",
                "web-server",
                "worker"
            ]
        );
        assert!(get("nope").is_none());
    }

    #[test]
    fn web_server_cost_and_capacity_scale_with_cpu_and_memory() {
        let web = get("web-server").unwrap();
        let n = node("web-server", 3, &[("cpu", 2.0), ("memoryGb", 4.0)]);
        assert_eq!(web.instances(&n), 3);
        assert_eq!(
            web.cost_per_month(&n, &cal()),
            150.0,
            "3 x (22.5 + 27.5 for the second vCPU)"
        );
        let cap = web.capacity_per_instance(&n, &cal());
        assert_eq!(cap.rps, 18_000.0);
        assert_eq!(
            cap.max_queue, 16_312.0,
            "4 GB x 4,096 minus 72 workers (18,000 rps x 4 ms)"
        );
        assert_eq!(web.meta().accepts, vec![EdgeKind::Http]);
    }

    #[test]
    fn web_server_defaults_to_one_cpu_two_gb() {
        let web = get("web-server").unwrap();
        let n = node("web-server", 1, &[]);
        assert_eq!(web.capacity_per_instance(&n, &cal()).rps, 9_000.0);
        assert_eq!(web.cost_per_month(&n, &cal()), 22.5);
    }

    #[test]
    fn run_level_calibration_changes_capacity_and_cost() {
        let web = get("web-server").unwrap();
        let n = node("web-server", 2, &[]);
        let slow = Calibration {
            web_rps_per_vcpu: 3_000.0,
            web_cost_per_vcpu: 40.0,
            ..Calibration::default()
        };
        assert_eq!(web.capacity_per_instance(&n, &slow).rps, 3_000.0);
        assert_eq!(web.cost_per_month(&n, &slow), 80.0);
    }

    #[test]
    fn node_level_overrides_win_over_calibration() {
        let web = get("web-server").unwrap();
        let n = node(
            "web-server",
            3,
            &[
                ("rpsPerInstance", 1_234.0),
                ("serviceMs", 7.0),
                ("costPerMonth", 10.0),
            ],
        );
        let cap = effective_capacity(web, &n, &cal());
        assert_eq!((cap.rps, cap.service_ms), (1_234.0, 7.0));
        assert_eq!(
            effective_cost(web, &n, &cal()),
            30.0,
            "price of one instance x 3"
        );
        let plain = node("web-server", 3, &[]);
        assert_eq!(effective_cost(web, &plain, &cal()), 67.5);
    }

    #[test]
    fn postgres_instances_include_read_replicas() {
        let pg = get("postgres").unwrap();
        let n = node("postgres", 1, &[("readReplicas", 2.0)]);
        assert_eq!(pg.instances(&n), 3);
        assert_eq!(pg.cost_per_month(&n, &cal()), 540.0);
        assert_eq!(pg.meta().role, Role::Database);
        assert_eq!(pg.meta().accepts, vec![EdgeKind::Db]);
    }

    #[test]
    fn lb_is_an_entry_point_and_client_accepts_nothing() {
        let lb = get("lb").unwrap();
        assert!(lb.meta().is_entry);
        assert_eq!(lb.cost_per_month(&node("lb", 2, &[]), &cal()), 50.0);
        let client = get("client").unwrap();
        assert!(client.meta().accepts.is_empty());
        assert_eq!(client.meta().role, Role::Client);
        assert_eq!(client.cost_per_month(&node("client", 1, &[]), &cal()), 0.0);
    }

    #[test]
    fn toggle_fields_accept_only_booleans() {
        let f = ConfigField::toggle("autoscale", false);
        assert_eq!(f.kind, FieldKind::Toggle);
        assert!(f.accepts(&ConfigValue::Bool(true)));
        assert!(!f.accepts(&ConfigValue::Num(1.0)));
        assert!(!f.accepts(&ConfigValue::Str("true".into())));
    }

    #[test]
    fn metadata_lists_the_faults_each_kind_can_take() {
        use crate::types::FaultKind;
        let faults = |k: &str| get(k).unwrap().meta().faults;
        assert_eq!(
            faults("web-server"),
            vec![FaultKind::InstanceDown, FaultKind::InstanceSlow]
        );
        assert_eq!(faults("lb"), vec![FaultKind::LbNodeDown]);
        assert_eq!(
            faults("postgres"),
            vec![
                FaultKind::DbOverloaded,
                FaultKind::DbPrimaryDown,
                FaultKind::DbReplicaDown,
                FaultKind::DbStalled
            ]
        );
        assert!(faults("client").is_empty());
        for m in list_components() {
            assert!(m.faults.windows(2).all(|w| w[0] < w[1]), "{}", m.kind);
        }
    }

    #[test]
    fn routing_follows_the_role() {
        assert_eq!(get("lb").unwrap().routing(), Routing::Split);
        assert_eq!(get("web-server").unwrap().routing(), Routing::Stages);
        assert_eq!(get("postgres").unwrap().routing(), Routing::Terminal);
        assert_eq!(get("client").unwrap().routing(), Routing::Client);
    }

    #[test]
    fn num_falls_back_to_default_for_missing_or_non_numeric() {
        let mut n = node("web-server", 1, &[]);
        assert_eq!(num(&n, "cpu", 1.0), 1.0);
        n.config
            .insert("cpu".into(), ConfigValue::Str("two".into()));
        assert_eq!(num(&n, "cpu", 1.0), 1.0);
        n.config.insert("cpu".into(), ConfigValue::Num(-3.0));
        assert_eq!(
            num(&n, "cpu", 1.0),
            1.0,
            "non-positive values fall back too"
        );
    }
}
