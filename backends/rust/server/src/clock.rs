// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The time and the randomness of a server's sessions: the operating system's clocks and its
//! random source, as the endpoint core asks its host for them ([`Environment`]).

use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use sce_rust_crypto::random::{RandomSource, SystemRandom};
use sce_rust_mesh::endpoint::Environment;
use sce_rust_mesh::rpc::uuid_v7;

/// The clocks and the random source of one process. A copy reads the same clocks.
#[derive(Debug, Clone, Copy)]
pub struct ServerClock {
    origin: Instant,
}

impl ServerClock {
    /// The clocks of this process, its monotonic one counted from now.
    pub fn new() -> Self {
        Self {
            origin: Instant::now(),
        }
    }

    /// The wall clock, in milliseconds since the Unix epoch.
    pub fn wall_ms(&self) -> u64 {
        millis(
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default(),
        )
    }
}

impl Default for ServerClock {
    fn default() -> Self {
        Self::new()
    }
}

/// `elapsed` in whole milliseconds, at most what 64 bits count.
fn millis(elapsed: Duration) -> u64 {
    u64::try_from(elapsed.as_millis()).unwrap_or(u64::MAX)
}

/// Bytes of the operating system's random source.
///
/// # Panics
///
/// When the source gives none. An envelope whose id is not drawn could be taken for another one's
/// repeat and dropped, so a server that can draw none must send none.
fn drawn<const N: usize>() -> [u8; N] {
    let mut bytes = [0u8; N];
    assert!(
        SystemRandom.fill(&mut bytes),
        "the operating system gave no random bytes"
    );
    bytes
}

impl Environment for ServerClock {
    fn now_ms(&mut self) -> i64 {
        i64::try_from(self.origin.elapsed().as_millis()).unwrap_or(i64::MAX)
    }

    fn now_unix_ms(&mut self) -> u64 {
        self.wall_ms()
    }

    fn envelope_id(&mut self) -> [u8; 16] {
        uuid_v7(self.wall_ms(), drawn())
    }

    fn jitter_draw(&mut self) -> i64 {
        // Sixty-three uniform bits: what a non-negative 64-bit number holds.
        i64::from_be_bytes(drawn()) & i64::MAX
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// SCE_MESH.md section 7.5: an envelope's id is a UUID of version 7 made now. Red if the clock
    /// draws an id of another version, or of another moment than the wall clock's.
    #[test]
    fn an_envelopes_id_is_a_uuid_of_version_7() {
        let mut clock = ServerClock::new();
        let before = clock.wall_ms();
        let id = clock.envelope_id();
        let mut moment = [0u8; 8];
        moment[2..].copy_from_slice(&id[..6]);
        assert!((before..=clock.wall_ms()).contains(&u64::from_be_bytes(moment)));
        assert_eq!(id[6] >> 4, 7, "the version");
    }

    /// The wall clock a pool is given is never ahead of the operating system's, not by the part of a
    /// millisecond it does not count: a delayed send is due by it (docs/adr/0107, D5), and would
    /// leave before its moment. Red if the clock counts a millisecond that has begun as one that has
    /// passed.
    #[test]
    fn the_wall_clock_is_never_ahead_of_the_systems() {
        let mut clock = ServerClock::new();
        for _ in 0..1_000 {
            let told = Duration::from_millis(clock.now_unix_ms());
            let passed = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .expect("a wall clock set");
            assert!(told <= passed, "told {told:?} when {passed:?} had passed");
        }
    }

    /// Two ids of one moment differ, a jitter is never negative, and the clocks move forward.
    #[test]
    fn what_a_server_draws_is_fresh() {
        let mut clock = ServerClock::new();
        let ids: std::collections::BTreeSet<[u8; 16]> =
            (0..64).map(|_| clock.envelope_id()).collect();
        assert_eq!(ids.len(), 64);
        assert!((0..64).all(|_| clock.jitter_draw() >= 0));
        let before = clock.now_ms();
        assert!(clock.now_ms() >= before);
        assert!(clock.now_unix_ms() > 1_700_000_000_000, "a wall clock set");
    }
}
