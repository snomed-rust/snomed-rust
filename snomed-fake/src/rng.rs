//! The generator's only source of randomness (spec/15 rule 1).

use std::num::NonZeroU64;

/// The state an all-zero seed is replaced with: xorshift has a fixed point
/// at zero, so a zero state would emit zeros forever.
const ZERO_SEED_STATE: u64 = 0x9E37_79B9_7F4A_7C15;

/// The xorshift64* multiplier (Vigna, "An experimental exploration of
/// Marsaglia's xorshift generators, scrambled", 2016).
const MULTIPLIER: u128 = 0x2545_F491_4F6C_DD1D;

/// `100` as a [`NonZeroU64`], for percentage rolls.
const HUNDRED: NonZeroU64 = match NonZeroU64::new(100) {
    Some(hundred) => hundred,
    None => NonZeroU64::MAX,
};

/// A seeded xorshift64* pseudo-random number generator.
///
/// Determinism, not statistical or cryptographic quality, is what synthetic
/// release generation needs (spec/15 rule 1): the same seed yields the same
/// sequence on every platform and in every process. It MUST NOT be used for
/// anything security-sensitive.
///
/// ```
/// use std::num::NonZeroU64;
/// use snomed_fake::Rng;
///
/// let mut rng = Rng::new(42);
/// let six = NonZeroU64::new(6).unwrap();
/// let roll = rng.below(six) + 1; // a die roll, 1..=6
/// assert!((1..=6).contains(&roll));
///
/// // Same seed, same sequence — in this process and every other.
/// assert_eq!(Rng::new(42).next_u64(), Rng::new(42).next_u64());
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rng {
    state: u64,
}

impl Rng {
    /// A generator seeded with `seed`. Every seed, zero included, is valid;
    /// distinct seeds start distinct sequences, except that zero shares one
    /// with `0x9E37_79B9_7F4A_7C15`, which stands in for it.
    pub fn new(seed: u64) -> Self {
        let state = NonZeroU64::new(seed).map_or(ZERO_SEED_STATE, NonZeroU64::get);
        Rng { state }
    }

    /// The next 64 pseudo-random bits.
    pub fn next_u64(&mut self) -> u64 {
        let mut x = self.state;
        x ^= x >> 12_i32;
        x ^= x << 25_i32;
        x ^= x >> 27_i32;
        self.state = x;
        // The low 64 bits of the product: multiplication modulo 2^64,
        // computed exactly in u128 rather than with wrapping arithmetic.
        let product = u128::from(x) * MULTIPLIER;
        let [a, b, c, d, e, f, g, h, ..] = product.to_le_bytes();
        u64::from_le_bytes([a, b, c, d, e, f, g, h])
    }

    /// A value in `0..bound`. Taking the bound as [`NonZeroU64`] makes an
    /// empty range unrepresentable rather than a runtime error. The modulo
    /// bias is below `bound / 2^64`, negligible for the bounds used here.
    pub fn below(&mut self, bound: NonZeroU64) -> u64 {
        self.next_u64() % bound
    }

    /// True with probability `percent`/100; `0` is never and `100` or more is
    /// always.
    pub fn chance(&mut self, percent: u8) -> bool {
        self.below(HUNDRED) < u64::from(percent)
    }

    /// A uniformly chosen element of `items`, or `None` when it is empty.
    ///
    /// ```
    /// use snomed_fake::Rng;
    ///
    /// let mut rng = Rng::new(1);
    /// assert_eq!(rng.pick::<u8>(&[]), None);
    /// assert!(matches!(rng.pick(&["a", "b"]), Some("a" | "b")));
    /// ```
    pub fn pick<T: Copy>(&mut self, items: &[T]) -> Option<T> {
        u64::try_from(items.len())
            .ok()
            .and_then(NonZeroU64::new)
            .map(|len| self.below(len))
            .and_then(|index| usize::try_from(index).ok())
            .and_then(|index| items.get(index))
            .copied()
    }

    /// A random version 4, variant 1 UUID as a `u128`, the shape RF2 uses
    /// for refset member ids (spec/08).
    ///
    /// ```
    /// use snomed_core::member_id::MemberId;
    /// use snomed_fake::Rng;
    ///
    /// let id = MemberId::from_u128(Rng::new(9).uuid());
    /// let text = id.to_string();
    /// assert_eq!(&text[14..15], "4"); // version 4
    /// ```
    pub fn uuid(&mut self) -> u128 {
        let high = (self.next_u64() & !0xF000) | 0x4000;
        let low = (self.next_u64() & 0x3FFF_FFFF_FFFF_FFFF) | 0x8000_0000_0000_0000;
        (u128::from(high) << 64) | u128::from(low)
    }
}

#[cfg_attr(coverage_nightly, coverage(off))]
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sequence_is_xorshift64_star() {
        // From a separate implementation of the published algorithm (Vigna,
        // shifts 12, 25, 27). spec/15 rule 1: changing it changes every release.
        let mut rng = Rng::new(1);
        for expected in [
            5_180_492_295_206_395_165_u64,
            12_380_297_144_915_551_517,
            13_389_498_078_930_870_103,
            5_599_127_315_341_312_413,
        ] {
            assert_eq!(rng.next_u64(), expected);
        }
    }

    #[test]
    fn same_seed_same_sequence_and_different_seeds_differ() {
        let mut a = Rng::new(42);
        let mut b = Rng::new(42);
        let mut c = Rng::new(43);
        let first: Vec<u64> = (0_i32..8_i32).map(|_| a.next_u64()).collect();
        let second: Vec<u64> = (0_i32..8_i32).map(|_| b.next_u64()).collect();
        let third: Vec<u64> = (0_i32..8_i32).map(|_| c.next_u64()).collect();
        assert_eq!(first, second);
        assert_ne!(first, third);
    }

    #[test]
    fn known_sequence_is_stable_across_releases() {
        // spec/15 rule 1: a changed sequence changes every generated
        // release, so it must be a deliberate, changelogged decision.
        let mut rng = Rng::new(1);
        assert_eq!(rng.next_u64(), 5_180_492_295_206_395_165);
        assert_eq!(rng.next_u64(), 12_380_297_144_915_551_517);
    }

    #[test]
    fn zero_seed_does_not_stick_at_zero() {
        let mut rng = Rng::new(0);
        assert_ne!(rng.next_u64(), 0);
        assert_eq!(Rng::new(0), Rng::new(ZERO_SEED_STATE));
    }

    #[test]
    fn below_chance_and_pick_stay_in_range() {
        let mut rng = Rng::new(7);
        let five = NonZeroU64::new(5).unwrap();
        assert!((0_i32..1_000_i32).all(|_| rng.below(five) < 5));
        assert!((0_i32..1_000_i32).all(|_| !rng.chance(0)));
        assert!((0_i32..1_000_i32).all(|_| rng.chance(100)));
        assert!((0_i32..1_000_i32).all(|_| rng.chance(255)));
        let some = (0_i32..1_000_i32).filter(|_| rng.chance(50)).count();
        assert!((300..700).contains(&some), "{some}");
        assert_eq!(rng.pick::<u8>(&[]), None);
        assert_eq!(rng.pick(&[9_i32]), Some(9_i32));
        assert!((0_i32..100_i32).all(|_| rng
            .pick(&[1_i32, 2_i32, 3_i32])
            .is_some_and(|x| (1_i32..=3_i32).contains(&x))));
    }

    #[test]
    fn uuid_has_version_4_and_variant_1() {
        let mut rng = Rng::new(3);
        for _ in 0_i32..100_i32 {
            let uuid = rng.uuid();
            assert_eq!((uuid >> 76_i32) & 0xF, 4);
            assert_eq!((uuid >> 62_i32) & 0b11, 0b10);
        }
    }
}
