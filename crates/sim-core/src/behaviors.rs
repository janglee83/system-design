//! Behaviors (spec 6.4, plan 1b R17), attached to services through config.
//!
//! - `idGenerator`: how a service names new records. `uuid` ids are random, so about half of
//!   consecutive ids come out of order; `snowflake` ids are unique and time-ordered;
//!   `timestamp` (milliseconds) gives duplicates when writes share a millisecond;
//!   `db-sequence` asks the database for the next number and fails on stores without
//!   auto-increment (a `kv-store`).
//! - `presence`: users send a heartbeat every `heartbeatMs`; a user is shown offline once no
//!   heartbeat arrived for `offlineAfterMs`. A connection drop longer than the slack shows as
//!   a flap; a user who leaves stays shown online until the timeout runs out.
//! - `fanout`: a post is copied to each friend's inbox on write (`on-write`) or gathered from
//!   each friend on read (`on-read`); `friendsPerUser` multiplies the downstream work.

/// Id generator kinds, from the `idGenerator` choice.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IdGen {
    None,
    Uuid,
    Snowflake,
    DbSequence,
    Timestamp,
}

impl IdGen {
    pub fn parse(s: Option<&str>) -> IdGen {
        match s {
            Some("uuid") => IdGen::Uuid,
            Some("snowflake") => IdGen::Snowflake,
            Some("db-sequence") => IdGen::DbSequence,
            Some("timestamp") => IdGen::Timestamp,
            _ => IdGen::None,
        }
    }
}

/// (duplicates, out of order) among `writes` ids made in one tick of `tick_ms`.
pub fn id_effects(gen: IdGen, writes: f64, tick_ms: f64) -> (f64, f64) {
    if writes <= 0.0 {
        return (0.0, 0.0);
    }
    match gen {
        IdGen::None | IdGen::Snowflake | IdGen::DbSequence => (0.0, 0.0),
        // Two random ids are in order half the time.
        IdGen::Uuid => (0.0, writes * 0.5),
        // `writes` ids over `tick_ms` millisecond values: expected distinct values are
        // slots * (1 - (1 - 1/slots)^writes); the rest repeat one.
        IdGen::Timestamp => {
            let slots = tick_ms.max(1.0);
            let distinct = slots * (1.0 - libm::pow(1.0 - 1.0 / slots, writes));
            ((writes - distinct).max(0.0), 0.0)
        }
    }
}

/// Presence settings of one service.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Presence {
    pub heartbeat_ms: f64,
    pub offline_after_ms: f64,
}

impl Presence {
    /// Share of connection drops of `drop_ms` that show as offline then online again: the last
    /// heartbeat came a uniform 0..H before the drop, so the user looks gone when
    /// drop + that gap exceeds the timeout.
    pub fn flap_chance(&self, drop_ms: f64) -> f64 {
        let h = self.heartbeat_ms;
        ((drop_ms + h - self.offline_after_ms) / h).clamp(0.0, 1.0)
    }

    /// Average time a departed user is still shown online.
    pub fn stale_ms(&self) -> f64 {
        (self.offline_after_ms - self.heartbeat_ms / 2.0).max(0.0)
    }
}

/// Fan-out mode, from the `fanout` choice.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fanout {
    None,
    OnWrite,
    OnRead,
}

impl Fanout {
    pub fn parse(s: Option<&str>) -> Fanout {
        match s {
            Some("on-write") => Fanout::OnWrite,
            Some("on-read") => Fanout::OnRead,
            _ => Fanout::None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uuids_are_out_of_order_and_snowflakes_are_clean() {
        assert_eq!(id_effects(IdGen::Uuid, 100.0, 10.0), (0.0, 50.0));
        assert_eq!(id_effects(IdGen::Snowflake, 100.0, 10.0), (0.0, 0.0));
        assert_eq!(id_effects(IdGen::None, 100.0, 10.0), (0.0, 0.0));
    }

    #[test]
    fn millisecond_timestamps_collide_when_writes_share_a_millisecond() {
        let (dup_few, _) = id_effects(IdGen::Timestamp, 1.0, 10.0);
        let (dup_many, _) = id_effects(IdGen::Timestamp, 100.0, 10.0);
        assert!(dup_few.abs() < 1e-12, "{dup_few}");
        assert!(dup_many > 89.0 && dup_many < 91.0, "{dup_many}");
    }

    #[test]
    fn flaps_need_a_drop_longer_than_the_slack_and_stale_time_follows_the_timeout() {
        let p = Presence {
            heartbeat_ms: 5_000.0,
            offline_after_ms: 15_000.0,
        };
        assert_eq!(p.flap_chance(5_000.0), 0.0);
        assert_eq!(p.flap_chance(12_500.0), 0.5);
        assert_eq!(p.flap_chance(30_000.0), 1.0);
        assert_eq!(p.stale_ms(), 12_500.0);
    }

    #[test]
    fn choices_parse_with_none_as_default() {
        assert_eq!(IdGen::parse(Some("db-sequence")), IdGen::DbSequence);
        assert_eq!(IdGen::parse(None), IdGen::None);
        assert_eq!(Fanout::parse(Some("on-read")), Fanout::OnRead);
        assert_eq!(Fanout::parse(Some("x")), Fanout::None);
    }
}
