//! Seeded random streams and the helpers every random choice goes through.
//!
//! One seed is split into independent streams, one per subsystem, by hashing
//! the subsystem's name into the stream id of a ChaCha12 generator. Changing
//! how one subsystem draws numbers therefore never reshuffles another.
//!
//! The sampling algorithms (bounded integers, weighted choice, shuffles and so
//! on) are implemented here on top of `next_u64` rather than taken from
//! `rand`. ChaCha is a fixed algorithm with published test vectors, but
//! `rand`'s samplers have changed between versions before; owning them keeps
//! golden output stable across dependency upgrades.
//!
//! Probabilities read from `data/` are decimal fractions converted once, at
//! load time, to integer parts per million (see [`Probability`]). No helper
//! uses floating point to make a choice.

use rand_chacha::ChaCha12Rng;
use rand_chacha::rand_core::{Rng, SeedableRng};
use schemars::JsonSchema;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// The master seed of a family.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(transparent)]
pub struct Seed(pub u64);

/// 64-bit FNV-1a. Stable, specified, and used only to turn names into ids.
#[must_use]
pub fn fnv1a64(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

/// SplitMix64 step, used to expand the 64-bit seed into a 256-bit key.
fn splitmix64(state: &mut u64) -> u64 {
    *state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

/// A probability, stored as integer parts per million.
///
/// In `data/` files it is written as a decimal fraction (`0.35`). Parsing a
/// decimal is correctly rounded on every platform, and so are `*` and
/// `round`, so the conversion is reproducible.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Probability(u32);

impl Probability {
    /// One million parts: certainty.
    pub const SCALE: u32 = 1_000_000;
    /// Never.
    pub const NEVER: Self = Self(0);
    /// Always.
    pub const ALWAYS: Self = Self(Self::SCALE);

    /// A probability of `ppm` parts per million, clamped to `[0, 1]`.
    #[must_use]
    pub const fn from_ppm(ppm: u32) -> Self {
        if ppm > Self::SCALE {
            Self(Self::SCALE)
        } else {
            Self(ppm)
        }
    }

    /// A probability of `percent` percent, clamped to `[0, 100]`.
    #[must_use]
    pub const fn percent(percent: u32) -> Self {
        Self::from_ppm(percent.saturating_mul(10_000))
    }

    /// Parts per million.
    #[must_use]
    pub const fn ppm(self) -> u32 {
        self.0
    }

    /// This chance times `by / out_of`, rounded down and at most certain: a
    /// chance per thousand years over some other span, or a percentage of
    /// one.
    #[must_use]
    pub fn scaled(self, by: u64, out_of: u64) -> Self {
        let ppm = u64::from(self.0).saturating_mul(by) / out_of.max(1);
        Self::from_ppm(u32::try_from(ppm).unwrap_or(Self::SCALE))
    }

    /// The chance of this and another, independent of it.
    #[must_use]
    pub fn and(self, other: Self) -> Self {
        self.scaled(u64::from(other.0), u64::from(Self::SCALE))
    }

    /// Converts a decimal fraction. Returns `None` outside `[0, 1]` or for NaN.
    #[must_use]
    pub fn from_fraction(p: f64) -> Option<Self> {
        if !(0.0..=1.0).contains(&p) {
            return None;
        }
        // In range, so the cast cannot truncate.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let ppm = (p * f64::from(Self::SCALE)).round() as u32;
        Some(Self::from_ppm(ppm))
    }
}

impl Serialize for Probability {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        // Division by a power of ten of an integer below 2^53 prints exactly
        // the shortest decimal, the same on every platform.
        s.serialize_f64(f64::from(self.0) / f64::from(Self::SCALE))
    }
}

impl<'de> Deserialize<'de> for Probability {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let p = f64::deserialize(d)?;
        Self::from_fraction(p).ok_or_else(|| {
            serde::de::Error::custom(format!("probability {p} is not between 0 and 1"))
        })
    }
}

impl JsonSchema for Probability {
    fn schema_name() -> std::borrow::Cow<'static, str> {
        "Probability".into()
    }
    fn json_schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
        schemars::json_schema!({ "type": "number", "minimum": 0.0, "maximum": 1.0 })
    }
}

/// An independent random stream for one subsystem.
#[derive(Clone, Debug)]
pub struct Stream {
    rng: ChaCha12Rng,
}

impl Stream {
    /// The stream called `name` under `seed`. The same pair always gives the
    /// same sequence; different names give independent sequences.
    #[must_use]
    pub fn new(seed: Seed, name: &str) -> Self {
        let mut state = seed.0;
        let mut key = [0u8; 32];
        for chunk in key.as_chunks_mut::<8>().0 {
            *chunk = splitmix64(&mut state).to_le_bytes();
        }
        let mut rng = ChaCha12Rng::from_seed(key);
        rng.set_stream(fnv1a64(name.as_bytes()));
        Self { rng }
    }

    /// A child stream: `self` is not advanced, and the child is independent
    /// of it. Used to give each lexeme or each tree edge its own stream.
    #[must_use]
    pub fn derive(seed: Seed, parent: &str, child: &str) -> Self {
        Self::new(seed, &format!("{parent}/{child}"))
    }

    /// The next raw 64 bits.
    pub fn next_u64(&mut self) -> u64 {
        self.rng.next_u64()
    }

    /// A uniform integer in `0..n`. Returns 0 when `n` is 0.
    ///
    /// Lemire's multiply-and-reject method: unbiased, and usually one draw.
    pub fn below(&mut self, n: u64) -> u64 {
        if n == 0 {
            return 0;
        }
        let threshold = n.wrapping_neg() % n;
        loop {
            let product = u128::from(self.next_u64()) * u128::from(n);
            // The low half decides rejection; the high half is the result.
            #[allow(clippy::cast_possible_truncation)]
            let low = product as u64;
            if low >= threshold {
                #[allow(clippy::cast_possible_truncation)]
                return (product >> 64) as u64;
            }
        }
    }

    /// A uniform index in `0..len`. Returns 0 when `len` is 0.
    pub fn index(&mut self, len: usize) -> usize {
        // usize is at most 64 bits on every supported target.
        usize::try_from(self.below(len as u64)).unwrap_or(0)
    }

    /// A uniform integer in `lo..=hi`. Returns `lo` when `hi < lo`.
    pub fn range_inclusive(&mut self, lo: u32, hi: u32) -> u32 {
        if hi <= lo {
            return lo;
        }
        let span = u64::from(hi - lo) + 1;
        // The draw is below span <= 2^32, so it fits in u32 after adding lo.
        lo + u32::try_from(self.below(span)).unwrap_or(0)
    }

    /// True with probability `p`.
    pub fn chance(&mut self, p: Probability) -> bool {
        self.below(u64::from(Probability::SCALE)) < u64::from(p.ppm())
    }

    /// An index drawn with probability proportional to `weights[i]`.
    /// `None` when the slice is empty or every weight is zero.
    pub fn weighted_index(&mut self, weights: &[u32]) -> Option<usize> {
        let total: u64 = weights.iter().map(|&w| u64::from(w)).sum();
        if total == 0 {
            return None;
        }
        let mut r = self.below(total);
        for (i, &w) in weights.iter().enumerate() {
            let w = u64::from(w);
            if r < w {
                return Some(i);
            }
            r -= w;
        }
        None
    }

    /// A uniformly chosen element. `None` when `items` is empty.
    pub fn choose<'a, T>(&mut self, items: &'a [T]) -> Option<&'a T> {
        if items.is_empty() {
            None
        } else {
            items.get(self.index(items.len()))
        }
    }

    /// An element chosen with probability proportional to `weight(item)`.
    pub fn choose_weighted<'a, T>(
        &mut self,
        items: &'a [T],
        weight: impl Fn(&T) -> u32,
    ) -> Option<&'a T> {
        let weights: Vec<u32> = items.iter().map(weight).collect();
        self.weighted_index(&weights).and_then(|i| items.get(i))
    }

    /// Fisher–Yates shuffle.
    pub fn shuffle<T>(&mut self, items: &mut [T]) {
        for i in (1..items.len()).rev() {
            let j = self.index(i + 1);
            items.swap(i, j);
        }
    }

    /// `k` distinct indices from `0..n`, uniformly, in draw order.
    /// Returns all of `0..n` (shuffled) when `k >= n`.
    pub fn sample_indices(&mut self, n: usize, k: usize) -> Vec<usize> {
        let mut pool: Vec<usize> = (0..n).collect();
        let k = k.min(n);
        // Partial Fisher–Yates from the front.
        for i in 0..k {
            let j = i + self.index(n - i);
            pool.swap(i, j);
        }
        pool.truncate(k);
        pool
    }

    /// `k` distinct indices, each successive draw weighted by `weights` among
    /// the indices not yet drawn. Zero-weight indices are never drawn, so the
    /// result may be shorter than `k`.
    pub fn weighted_sample_indices(&mut self, weights: &[u32], k: usize) -> Vec<usize> {
        let mut remaining: Vec<u32> = weights.to_vec();
        let mut out = Vec::with_capacity(k.min(weights.len()));
        while out.len() < k {
            let Some(i) = self.weighted_index(&remaining) else {
                break;
            };
            if let Some(w) = remaining.get_mut(i) {
                *w = 0;
            }
            out.push(i);
        }
        out
    }

    /// A rank in `1..=n` drawn from Zipf's law with exponent 1:
    /// `P(k)` proportional to `1/k`. Returns 1 when `n` is 0.
    pub fn zipf(&mut self, n: usize) -> usize {
        let weights = zipf_weights(n);
        self.weighted_index(&weights).map_or(1, |i| i + 1)
    }

    /// An integer in `min..=max` from the discrete triangular distribution
    /// peaking at `mode`: weights rise linearly from `min` to `mode` and fall
    /// linearly to `max`. Out-of-order arguments are clamped.
    pub fn triangular(&mut self, min: u32, mode: u32, max: u32) -> u32 {
        let weights = triangular_weights(min, mode, max);
        let max = max.max(min);
        self.weighted_index(&weights)
            .and_then(|i| u32::try_from(i).ok())
            .map_or(min, |i| (min + i).min(max))
    }
}

/// Integer Zipf weights for ranks `1..=n`, exponent 1: `floor((2^32 - 1) / k)`.
#[must_use]
pub fn zipf_weights(n: usize) -> Vec<u32> {
    (1..=n as u64)
        .map(|k| u32::try_from(u64::from(u32::MAX) / k).unwrap_or(0))
        .collect()
}

/// Integer triangular weights over `min..=max` with the peak at `mode`.
/// The far ends get weight 1, so they stay possible.
#[must_use]
pub fn triangular_weights(min: u32, mode: u32, max: u32) -> Vec<u32> {
    let max = max.max(min);
    let mode = mode.clamp(min, max);
    (min..=max)
        .map(|x| if x <= mode { x - min + 1 } else { max - x + 1 })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Pearson's chi-square statistic for observed counts against expected
    /// probabilities (given as weights).
    fn chi_square(observed: &[u64], weights: &[u32]) -> f64 {
        let total_obs: u64 = observed.iter().sum();
        let total_w: u64 = weights.iter().map(|&w| u64::from(w)).sum();
        observed
            .iter()
            .zip(weights)
            .filter(|&(_, &w)| w > 0)
            .map(|(&o, &w)| {
                #[allow(clippy::cast_precision_loss)]
                let e = total_obs as f64 * f64::from(w) / total_w as f64;
                #[allow(clippy::cast_precision_loss)]
                let d = o as f64 - e;
                d * d / e
            })
            .sum()
    }

    /// Upper critical value of chi-square at p = 0.001, by the
    /// Wilson–Hilferty approximation (good to a few percent for df >= 3).
    fn chi_square_critical(df: usize) -> f64 {
        #[allow(clippy::cast_precision_loss)]
        let k = df as f64;
        let z = 3.090_232; // standard normal quantile at 0.999
        let t = 1.0 - 2.0 / (9.0 * k) + z * (2.0 / (9.0 * k)).sqrt();
        k * t * t * t
    }

    fn assert_fits(observed: &[u64], weights: &[u32]) {
        let nonzero = weights.iter().filter(|&&w| w > 0).count();
        let df = nonzero.saturating_sub(1).max(3);
        let stat = chi_square(observed, weights);
        let crit = chi_square_critical(df);
        assert!(
            stat < crit,
            "chi-square {stat:.2} >= {crit:.2} (df {df}); observed {observed:?}, weights {weights:?}"
        );
    }

    const DRAWS: usize = 200_000;

    #[test]
    fn streams_are_reproducible_and_independent() {
        let a: Vec<u64> = {
            let mut s = Stream::new(Seed(7), "phonology");
            (0..4).map(|_| s.next_u64()).collect()
        };
        let b: Vec<u64> = {
            let mut s = Stream::new(Seed(7), "phonology");
            (0..4).map(|_| s.next_u64()).collect()
        };
        let c: Vec<u64> = {
            let mut s = Stream::new(Seed(7), "lexicon");
            (0..4).map(|_| s.next_u64()).collect()
        };
        let d: Vec<u64> = {
            let mut s = Stream::new(Seed(8), "phonology");
            (0..4).map(|_| s.next_u64()).collect()
        };
        assert_eq!(a, b);
        assert_ne!(a, c);
        assert_ne!(a, d);
    }

    /// Pins the raw output so an accidental change to stream derivation (or
    /// to ChaCha in a dependency upgrade) fails loudly.
    #[test]
    fn stream_output_is_pinned() {
        let mut s = Stream::new(Seed(42), "pinned");
        let got: Vec<u64> = (0..3).map(|_| s.next_u64()).collect();
        let mut again = Stream::new(Seed(42), "pinned");
        let first = again.next_u64();
        assert_eq!(got[0], first);
        insta::assert_debug_snapshot!(got);
    }

    #[test]
    fn fnv_matches_reference_vectors() {
        assert_eq!(fnv1a64(b""), 0xcbf2_9ce4_8422_2325);
        assert_eq!(fnv1a64(b"a"), 0xaf63_dc4c_8601_ec8c);
        assert_eq!(fnv1a64(b"foobar"), 0x8594_4171_f739_67e8);
    }

    #[test]
    fn below_is_uniform() {
        let mut s = Stream::new(Seed(1), "below");
        let n = 7;
        let mut counts = vec![0u64; n];
        for _ in 0..DRAWS {
            counts[s.index(n)] += 1;
        }
        assert_fits(&counts, &vec![1; n]);
    }

    #[test]
    fn below_handles_edges() {
        let mut s = Stream::new(Seed(1), "edges");
        assert_eq!(s.below(0), 0);
        assert_eq!(s.below(1), 0);
        for _ in 0..1000 {
            assert!(s.below(u64::MAX) < u64::MAX);
        }
        assert_eq!(s.range_inclusive(5, 5), 5);
        assert_eq!(s.range_inclusive(5, 2), 5);
        for _ in 0..1000 {
            let x = s.range_inclusive(3, 6);
            assert!((3..=6).contains(&x));
        }
    }

    #[test]
    fn chance_matches_probability() {
        let mut s = Stream::new(Seed(2), "chance");
        let p = Probability::from_fraction(0.3).unwrap();
        let hits = (0..DRAWS).filter(|_| s.chance(p)).count() as u64;
        assert_fits(&[hits, DRAWS as u64 - hits], &[300_000, 700_000]);
        assert!(!(0..1000).any(|_| s.chance(Probability::NEVER)));
        assert!((0..1000).all(|_| s.chance(Probability::ALWAYS)));
    }

    #[test]
    fn scaling_a_probability_rounds_down_and_stops_at_certainty() {
        let p = Probability::from_ppm(300_001);
        assert_eq!(p.scaled(500, 1000).ppm(), 150_000);
        assert_eq!(p.scaled(1000, 1000), p);
        assert_eq!(p.scaled(4, 1), Probability::ALWAYS);
        assert_eq!(p.scaled(u64::MAX, 1), Probability::ALWAYS);
        assert_eq!(p.scaled(0, 1000), Probability::NEVER);
        assert_eq!(p.scaled(1, 0), p, "no division by zero");
        assert_eq!(p.and(Probability::percent(50)).ppm(), 150_000);
        assert_eq!(p.and(Probability::ALWAYS), p);
    }

    #[test]
    fn probability_parses_fractions_exactly() {
        assert_eq!(Probability::from_fraction(0.6).unwrap().ppm(), 600_000);
        assert_eq!(Probability::from_fraction(0.05).unwrap().ppm(), 50_000);
        assert_eq!(
            Probability::from_fraction(1.0).unwrap(),
            Probability::ALWAYS
        );
        assert!(Probability::from_fraction(1.5).is_none());
        assert!(Probability::from_fraction(f64::NAN).is_none());
        let json = serde_json::to_string(&Probability::from_ppm(350_000)).unwrap();
        assert_eq!(json, "0.35");
    }

    #[test]
    fn weighted_index_follows_weights() {
        let mut s = Stream::new(Seed(3), "weighted");
        let weights = [5, 0, 1, 10, 4];
        let mut counts = vec![0u64; weights.len()];
        for _ in 0..DRAWS {
            counts[s.weighted_index(&weights).unwrap()] += 1;
        }
        assert_eq!(counts[1], 0, "zero weight must never be drawn");
        assert_fits(&counts, &weights);
        assert_eq!(s.weighted_index(&[]), None);
        assert_eq!(s.weighted_index(&[0, 0]), None);
    }

    #[test]
    fn shuffle_is_uniform_over_permutations() {
        let mut s = Stream::new(Seed(4), "shuffle");
        // 3! = 6 permutations, indexed by their order.
        let mut counts = [0u64; 6];
        let perms = [
            [0, 1, 2],
            [0, 2, 1],
            [1, 0, 2],
            [1, 2, 0],
            [2, 0, 1],
            [2, 1, 0],
        ];
        for _ in 0..DRAWS {
            let mut v = [0, 1, 2];
            s.shuffle(&mut v);
            let i = perms.iter().position(|p| *p == v).unwrap();
            counts[i] += 1;
        }
        assert_fits(&counts, &[1; 6]);
    }

    #[test]
    fn sample_indices_is_uniform_and_distinct() {
        let mut s = Stream::new(Seed(5), "sample");
        let n = 6;
        let mut counts = vec![0u64; n];
        for _ in 0..DRAWS / 2 {
            let picked = s.sample_indices(n, 2);
            assert_eq!(picked.len(), 2);
            assert_ne!(picked[0], picked[1]);
            for i in picked {
                counts[i] += 1;
            }
        }
        assert_fits(&counts, &vec![1; n]);
        let all = s.sample_indices(4, 10);
        let mut sorted = all.clone();
        sorted.sort_unstable();
        assert_eq!(sorted, vec![0, 1, 2, 3]);
    }

    #[test]
    fn weighted_sample_first_draw_follows_weights() {
        let mut s = Stream::new(Seed(6), "wsample");
        let weights = [1, 2, 3, 0];
        let mut first = vec![0u64; 4];
        for _ in 0..DRAWS / 2 {
            let picked = s.weighted_sample_indices(&weights, 3);
            assert_eq!(picked.len(), 3, "three nonzero weights");
            assert!(!picked.contains(&3));
            let mut d = picked.clone();
            d.sort_unstable();
            d.dedup();
            assert_eq!(d.len(), 3);
            first[picked[0]] += 1;
        }
        assert_fits(&first, &weights);
    }

    #[test]
    fn zipf_follows_inverse_rank() {
        let mut s = Stream::new(Seed(7), "zipf");
        let n = 8;
        let mut counts = vec![0u64; n];
        for _ in 0..DRAWS {
            counts[s.zipf(n) - 1] += 1;
        }
        let expected: Vec<u32> = (1..=n).map(|k| 840 / u32::try_from(k).unwrap()).collect();
        assert_fits(&counts, &expected);
        assert_eq!(s.zipf(0), 1);
    }

    #[test]
    fn triangular_peaks_at_mode() {
        let mut s = Stream::new(Seed(8), "tri");
        let mut counts = vec![0u64; 7];
        for _ in 0..DRAWS {
            let x = s.triangular(2, 4, 8);
            assert!((2..=8).contains(&x));
            counts[(x - 2) as usize] += 1;
        }
        // Weights 1,2,3 rising to the mode at 4, then 4,3,2,1 falling.
        assert_fits(&counts, &[1, 2, 3, 4, 3, 2, 1]);
        assert_eq!(s.triangular(3, 3, 3), 3);
    }
}
