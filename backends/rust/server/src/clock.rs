// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The time and the randomness of a server's sessions: the operating system's clocks and its
//! random source, as the endpoint core asks its host for them ([`Environment`]).

use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use sce_rust_crypto::random::{RandomSource, SystemRandom};
use sce_rust_mesh::endpoint::Environment;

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

/// The UUID of version 7 (RFC 9562 section 5.7) made at `unix_ms` of the random bytes `drawn`: the
/// moment in the first 48 bits, the version and the variant in their places, and every other bit
/// random.
fn uuid_v7(unix_ms: u64, drawn: [u8; 16]) -> [u8; 16] {
    let mut id = drawn;
    id[..6].copy_from_slice(&unix_ms.to_be_bytes()[2..]);
    id[6] = 0x70 | (id[6] & 0x0f);
    id[8] = 0x80 | (id[8] & 0x3f);
    id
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

    /// RFC 9562 section 5.7: the moment is the first 48 bits, the version nibble 7 and the variant
    /// bits `10`, whatever was drawn. Red if a drawn bit reaches the version or the variant, so that
    /// an envelope's id is no UUID of version 7.
    #[test]
    fn an_envelopes_id_is_a_uuid_of_version_7() {
        for fill in [0x00, 0xff] {
            let id = uuid_v7(0x0123_4567_89ab, [fill; 16]);
            assert_eq!(id[..6], [0x01, 0x23, 0x45, 0x67, 0x89, 0xab]);
            assert_eq!(id[6] >> 4, 7, "the version");
            assert_eq!(id[8] >> 6, 0b10, "the variant");
            assert_eq!(id[6] & 0x0f, fill & 0x0f, "the drawn bits beside it");
            assert_eq!(id[8] & 0x3f, fill & 0x3f);
            assert_eq!(id[15], fill);
        }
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
