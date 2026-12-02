// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The generator every lane's host draws its choices from, and the draws of
//! the strategy `pct` (docs/SCE_SIM_HOST.md sections 1 and 4.2): bit for bit
//! what the C11 host (`backends/c/sim/src/sim.c`) computes, held to the
//! vectors of the hosts' conformance kit.

/// SplitMix64 (Steele, Lea and Flood, OOPSLA 2014), as Vigna's reference
/// `splitmix64.c` computes it: one 64-bit state, the seed, and every
/// operation on it modulo 2^64. It counts the draws it gave, which the kit's
/// vectors state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SplitMix64 {
    state: u64,
    draws: u64,
}

impl SplitMix64 {
    /// A generator whose state is `seed`.
    pub const fn new(seed: u64) -> SplitMix64 {
        SplitMix64 {
            state: seed,
            draws: 0,
        }
    }

    /// The next draw (section 1).
    pub fn draw(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        self.draws += 1;
        z ^ (z >> 31)
    }

    /// A number in `0..n`, each as likely as another (section 1.1): the draws
    /// under `2^64 mod n` are refused, so what is left holds a whole multiple
    /// of `n` values, and the number is the remainder of the first draw kept.
    /// 0 for an `n` of 0 or 1, and no draw is taken then.
    pub fn below(&mut self, n: u64) -> u64 {
        if n <= 1 {
            return 0;
        }
        let threshold = n.wrapping_neg() % n;
        loop {
            let x = self.draw();
            if x >= threshold {
                return x % n;
            }
        }
    }

    /// How many draws the generator gave.
    pub fn draws(&self) -> u64 {
        self.draws
    }
}

/// The priorities and the change points of `pct(d, k)` (section 4.2;
/// Burckhardt, Kothari, Musuvathi and Nagarakatte, ASPLOS 2010), and the
/// priorities as the run lowers them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pct {
    depth: u32,
    /// By actor: `depth` to `depth + actors - 1`, each once, until a change
    /// point lowers one below `depth`.
    priority: Vec<u64>,
    /// `k_i` for `i` from 1 to `depth - 1`, at `[i - 1]`.
    change_points: Vec<u64>,
}

impl Pct {
    /// Draw from `rng` the priorities of `actors` actors, by the Fisher-Yates
    /// shuffle (Knuth, *TAOCP* vol. 2, section 3.4.2, Algorithm P), and then
    /// the `depth - 1` change points in `1..=steps`. `None`, and nothing
    /// drawn, for no actor, a depth of 0 or no steps.
    pub fn draw(rng: &mut SplitMix64, actors: usize, depth: u32, steps: u64) -> Option<Pct> {
        if actors == 0 || depth == 0 || steps == 0 {
            return None;
        }
        let mut order: Vec<u64> = (0..actors as u64).collect();
        for i in (1..actors).rev() {
            let j = rng.below(i as u64 + 1) as usize;
            order.swap(i, j);
        }
        let priority = order.iter().map(|place| u64::from(depth) + place).collect();
        let mut change_points = Vec::new();
        for _ in 1..depth {
            change_points.push(1 + rng.below(steps));
        }
        Some(Pct {
            depth,
            priority,
            change_points,
        })
    }

    /// Each actor's priority, by actor.
    pub fn priorities(&self) -> &[u64] {
        &self.priority
    }

    /// The change points `k_1` to `k_(d-1)`, in that order.
    pub fn change_points(&self) -> &[u64] {
        &self.change_points
    }

    /// The runnable actor of the highest priority among `runnable`, which
    /// holds one at least; no two priorities tie.
    pub(crate) fn choose(&self, runnable: &[usize]) -> usize {
        let mut chosen = runnable[0];
        for &actor in &runnable[1..] {
            if self.priority[actor] > self.priority[chosen] {
                chosen = actor;
            }
        }
        chosen
    }

    /// `actor` took the step that brought the count of actor steps to
    /// `steps`: for each `i` in order with `k_i = steps`, its priority
    /// becomes `depth - i`.
    pub(crate) fn after_step(&mut self, actor: usize, steps: u64) {
        for (at, &point) in self.change_points.iter().enumerate() {
            if point == steps {
                self.priority[actor] = u64::from(self.depth) - (at as u64 + 1);
            }
        }
    }
}
