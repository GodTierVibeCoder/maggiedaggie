//! Deterministic randomness.
//!
//! All simulation randomness flows through [`SimRng`], a `ChaCha8Rng` seeded from the
//! [`WorldSeed`]. Never use thread-local or OS randomness inside `sim_core`.

use bevy_ecs::prelude::*;
use rand_chacha::ChaCha8Rng;
use rand_chacha::rand_core::{Rng, SeedableRng};

/// The root seed every random stream in a world is derived from.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct WorldSeed(pub u64);

/// Independent RNG streams. Using a separate stream per subsystem means adding an RNG
/// call to (say) combat never changes the generated map for a given seed.
pub mod streams {
    pub const GAMEPLAY: u64 = 1;
    pub const MAPGEN: u64 = 2;
    pub const SPAWNING: u64 = 3;
    pub const NAMES: u64 = 4;
}

/// Deterministic random number generator resource.
#[derive(Resource, Debug, Clone)]
pub struct SimRng(ChaCha8Rng);

impl SimRng {
    /// Create a stream derived from a world seed and a stream id (see [`streams`]).
    pub fn derive(seed: u64, stream: u64) -> Self {
        Self(ChaCha8Rng::seed_from_u64(splitmix64(
            seed ^ splitmix64(stream.wrapping_add(0x9E37_79B9_7F4A_7C15)),
        )))
    }

    pub fn next_u32(&mut self) -> u32 {
        self.0.next_u32()
    }

    pub fn next_u64(&mut self) -> u64 {
        self.0.next_u64()
    }

    /// Uniform integer in `0..n` without modulo bias. `n` must be > 0.
    pub fn below(&mut self, n: u32) -> u32 {
        assert!(n > 0, "SimRng::below called with n = 0");
        // Reject the low `2^32 mod n` values so the remaining range is a multiple of `n`.
        let threshold = n.wrapping_neg() % n;
        loop {
            let x = self.next_u32();
            if x >= threshold {
                return x % n;
            }
        }
    }

    /// Uniform integer in `lo..=hi`. Returns `lo` if `hi <= lo`.
    pub fn range_inclusive(&mut self, lo: i32, hi: i32) -> i32 {
        if hi <= lo {
            return lo;
        }
        let span = (hi as i64 - lo as i64 + 1) as u64;
        let offset = if span > u32::MAX as u64 {
            self.next_u64() % span
        } else {
            self.below(span as u32) as u64
        };
        (lo as i64 + offset as i64) as i32
    }

    /// Returns true with `percent`% probability (values >= 100 always succeed).
    pub fn chance(&mut self, percent: u32) -> bool {
        self.below(100) < percent
    }

    /// Pick an element with probability proportional to `weight(element)`.
    /// Returns `None` if the slice is empty or all weights are zero.
    pub fn pick_weighted<'a, T>(&mut self, items: &'a [T], weight: impl Fn(&T) -> u32) -> Option<&'a T> {
        let total: u64 = items.iter().map(|i| weight(i) as u64).sum();
        if total == 0 {
            return None;
        }
        let mut roll = if total > u32::MAX as u64 {
            self.next_u64() % total
        } else {
            self.below(total as u32) as u64
        };
        for item in items {
            let w = weight(item) as u64;
            if roll < w {
                return Some(item);
            }
            roll -= w;
        }
        None
    }
}

/// SplitMix64 finaliser; used to decorrelate derived seeds.
pub fn splitmix64(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 31)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_seed_same_sequence() {
        let mut a = SimRng::derive(42, streams::GAMEPLAY);
        let mut b = SimRng::derive(42, streams::GAMEPLAY);
        for _ in 0..100 {
            assert_eq!(a.next_u64(), b.next_u64());
        }
    }

    #[test]
    fn streams_are_independent() {
        let mut a = SimRng::derive(42, streams::GAMEPLAY);
        let mut b = SimRng::derive(42, streams::MAPGEN);
        let same = (0..32).filter(|_| a.next_u64() == b.next_u64()).count();
        assert!(same < 2);
    }

    #[test]
    fn range_is_inclusive_and_bounded() {
        let mut rng = SimRng::derive(7, streams::GAMEPLAY);
        let mut seen = [false; 6];
        for _ in 0..1000 {
            let v = rng.range_inclusive(1, 6);
            assert!((1..=6).contains(&v));
            seen[(v - 1) as usize] = true;
        }
        assert!(seen.iter().all(|s| *s));
        assert_eq!(rng.range_inclusive(5, 5), 5);
        assert_eq!(rng.range_inclusive(5, 2), 5);
    }

    #[test]
    fn weighted_pick_respects_zero_weights() {
        let mut rng = SimRng::derive(1, streams::SPAWNING);
        let items = [("never", 0u32), ("always", 3u32)];
        for _ in 0..200 {
            assert_eq!(rng.pick_weighted(&items, |i| i.1).unwrap().0, "always");
        }
        let empty: [(&str, u32); 0] = [];
        assert!(rng.pick_weighted(&empty, |i| i.1).is_none());
    }
}
