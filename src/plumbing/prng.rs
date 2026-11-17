// [LAYER: PLUMBING]
//! Deterministic Pseudo-Random Number Generator and Statistical Samplers.
//!
//! Provides bit-exact reproducible randomness across platforms using SplitMix64.
//! Includes samplers for uniform distributions, Zipfian skew, Pareto distributions,
//! exponential arrival intervals, and Fisher-Yates shuffling.

/// Deterministic 64-bit Pseudo-Random Number Generator based on SplitMix64.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeterministicPrng {
    state: u64,
}

impl DeterministicPrng {
    /// Initialize the generator with a deterministic 64-bit seed.
    pub fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    /// Advance the state and return the next pseudorandom `u64`.
    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E3779B97F4A7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D049BB133111EB);
        z ^ (z >> 31)
    }

    /// Return the next pseudorandom `u32`.
    pub fn next_u32(&mut self) -> u32 {
        (self.next_u64() >> 32) as u32
    }

    /// Return a pseudorandom `f64` in the half-open interval `[0.0, 1.0)`.
    pub fn next_f64(&mut self) -> f64 {
        let v = self.next_u64() >> 11;
        (v as f64) * (1.0 / ((1u64 << 53) as f64))
    }

    /// Generate an integer in `[min, max]`. If `min >= max`, returns `min`.
    pub fn gen_range_u64(&mut self, min: u64, max: u64) -> u64 {
        if min >= max {
            return min;
        }
        let span = max - min;
        if span == u64::MAX {
            return self.next_u64();
        }
        min + (self.next_u64() % (span + 1))
    }

    /// Generate a `usize` in `[min, max]`. If `min >= max`, returns `min`.
    pub fn gen_range_usize(&mut self, min: usize, max: usize) -> usize {
        if min >= max {
            return min;
        }
        let span = (max - min) as u64;
        if span == u64::MAX {
            return self.next_u64() as usize;
        }
        min + (self.next_u64() % (span + 1)) as usize
    }

    /// Generate a boolean with probability `p` of being `true`.
    pub fn gen_bool(&mut self, p: f64) -> bool {
        if p <= 0.0 {
            false
        } else if p >= 1.0 {
            true
        } else {
            self.next_f64() < p
        }
    }

    /// Sample an index in `[0, n - 1]` according to a Zipfian distribution with skew parameter `s`.
    /// When `s <= 0.0`, falls back to uniform distribution.
    /// Uses rejection/inversion method precalculated over `n` items.
    pub fn gen_zipf(&mut self, n: usize, s: f64) -> usize {
        if n <= 1 {
            return 0;
        }
        if s <= 0.05 {
            return self.gen_range_usize(0, n - 1);
        }

        // Precompute approximate harmonic normalization for discrete sampling
        // For performance in simulations, compute CDF up to n (n typically 10-1000)
        let mut sum = 0.0;
        let p = self.next_f64();

        // Generalized harmonic sum H_{n,s}
        let mut h_n = 0.0;
        for i in 1..=n {
            h_n += 1.0 / (i as f64).powf(s);
        }

        let target = p * h_n;
        for i in 1..=n {
            sum += 1.0 / (i as f64).powf(s);
            if sum >= target {
                return i - 1;
            }
        }
        n - 1
    }

    /// Sample an exponential inter-arrival interval with rate parameter `lambda`.
    pub fn gen_exponential(&mut self, lambda: f64) -> f64 {
        if lambda <= 0.0 {
            return 0.0;
        }
        let u = self.next_f64().max(1e-12);
        -u.ln() / lambda
    }

    /// Sample a Pareto distributed value with scale `x_m` and shape `alpha`.
    pub fn gen_pareto(&mut self, x_m: f64, alpha: f64) -> f64 {
        if alpha <= 0.0 || x_m <= 0.0 {
            return x_m;
        }
        let u = self.next_f64().max(1e-12);
        x_m / u.powf(1.0 / alpha)
    }

    /// Shuffle a mutable slice in-place using the Fisher-Yates algorithm.
    pub fn shuffle<T>(&mut self, slice: &mut [T]) {
        let len = slice.len();
        if len <= 1 {
            return;
        }
        for i in (1..len).rev() {
            let j = self.gen_range_usize(0, i);
            slice.swap(i, j);
        }
    }

    /// Pick a random element from a slice.
    pub fn choose<'a, T>(&mut self, slice: &'a [T]) -> Option<&'a T> {
        if slice.is_empty() {
            None
        } else {
            let idx = self.gen_range_usize(0, slice.len() - 1);
            Some(&slice[idx])
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_deterministic_reproducibility() {
        let mut rng1 = DeterministicPrng::new(1337);
        let mut rng2 = DeterministicPrng::new(1337);

        for _ in 0..1000 {
            assert_eq!(rng1.next_u64(), rng2.next_u64());
            assert_eq!(rng1.next_f64(), rng2.next_f64());
        }
    }

    #[test]
    fn test_zipf_distribution_skew() {
        let mut rng = DeterministicPrng::new(42);
        let n = 10;
        let s = 1.2;
        let mut counts = vec![0usize; n];

        for _ in 0..10_000 {
            let idx = rng.gen_zipf(n, s);
            assert!(idx < n);
            counts[idx] += 1;
        }

        // Rank 0 should have substantially more hits than rank 9 in Zipfian distribution
        assert!(counts[0] > counts[1]);
        assert!(counts[1] > counts[5]);
        assert!(
            counts[0] > counts[9] * 5,
            "Rank 0 must dominate Rank 9 under Zipf skew"
        );
    }

    #[test]
    fn test_shuffle_and_ranges() {
        let mut rng = DeterministicPrng::new(999);
        let mut items = vec![1, 2, 3, 4, 5, 6, 7, 8, 9, 10];
        let original = items.clone();
        rng.shuffle(&mut items);
        assert_ne!(items, original);
        items.sort();
        assert_eq!(items, original);

        for _ in 0..100 {
            let v = rng.gen_range_u64(10, 20);
            assert!((10..=20).contains(&v));
        }

        // Full integer ranges must not overflow on `max - min + 1`
        let mut r1 = DeterministicPrng::new(77);
        let mut r2 = DeterministicPrng::new(77);
        assert_eq!(r1.gen_range_u64(0, u64::MAX), r2.gen_range_u64(0, u64::MAX));
        assert_eq!(
            r1.gen_range_usize(0, usize::MAX),
            r2.gen_range_usize(0, usize::MAX)
        );
        assert_eq!(rng.gen_range_u64(42, 42), 42);
        assert_eq!(rng.gen_range_usize(7, 3), 7);
    }
}
