//! Versioned deterministic RNG: blake3-derived seed + SplitMix64.
//!
//! The algorithm is fixed (v1) so replay hashes stay stable across runs. Streams
//! are derived from the world seed plus a domain label and two context integers,
//! so loot rolls, crits and AI jitter never share state or consume each other's
//! sequence.

pub const RNG_ALGORITHM_VERSION: u32 = 1;

#[derive(Debug, Clone)]
pub struct DetRng {
    state: u64,
}

impl DetRng {
    pub const fn from_seed(seed: u64) -> Self {
        Self { state: seed }
    }

    /// Derive an independent stream: blake3(seed || domain || a || b).
    pub fn stream(world_seed: u64, domain: &str, a: u64, b: u64) -> Self {
        let mut h = blake3::Hasher::new();
        h.update(b"dhx-rng-v1");
        h.update(&world_seed.to_le_bytes());
        h.update(domain.as_bytes());
        h.update(&a.to_le_bytes());
        h.update(&b.to_le_bytes());
        let digest = h.finalize();
        let mut bytes = [0u8; 8];
        bytes.copy_from_slice(&digest.as_bytes()[..8]);
        Self {
            state: u64::from_le_bytes(bytes),
        }
    }

    pub fn next_u64(&mut self) -> u64 {
        // SplitMix64: fixed, well-tested, no external state.
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Uniform integer in `0..bound` (multiply-high; negligible bias, no rejection loop).
    pub fn below(&mut self, bound: u32) -> u32 {
        if bound <= 1 {
            return 0;
        }
        let r = self.next_u64() >> 32;
        ((r * u64::from(bound)) >> 32) as u32
    }

    /// Inclusive range `lo..=hi`.
    pub fn range_inclusive(&mut self, lo: u32, hi: u32) -> u32 {
        if hi <= lo {
            return lo;
        }
        lo + self.below(hi - lo + 1)
    }

    /// Probability in basis points (10000 = certain).
    pub fn chance_bp(&mut self, bp: u32) -> bool {
        if bp >= 10_000 {
            return true;
        }
        self.below(10_000) < bp
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_stream_inputs_are_deterministic() {
        let mut a = DetRng::stream(42, "loot", 7, 0);
        let mut b = DetRng::stream(42, "loot", 7, 0);
        for _ in 0..16 {
            assert_eq!(a.next_u64(), b.next_u64());
        }
    }

    #[test]
    fn different_domains_do_not_collide() {
        let mut a = DetRng::stream(42, "loot", 7, 0);
        let mut b = DetRng::stream(42, "crit", 7, 0);
        assert_ne!(a.next_u64(), b.next_u64());
    }

    #[test]
    fn below_stays_in_range() {
        let mut r = DetRng::stream(1, "test", 0, 0);
        for _ in 0..1000 {
            assert!(r.below(7) < 7);
            let v = r.range_inclusive(3, 5);
            assert!((3..=5).contains(&v));
        }
        assert!(DetRng::from_seed(0).chance_bp(10_000));
        assert!(!DetRng::from_seed(0).chance_bp(0));
    }
}
