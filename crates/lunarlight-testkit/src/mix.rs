//! The numbers a seed gives: the same in every run, on every host.

/// The next number of `SplitMix64`, which gives every number once before it gives
/// one again.
pub(crate) fn next(state: &mut u64) -> u64 {
    *state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
    let mixed = (*state ^ (*state >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    let mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    mixed ^ (mixed >> 31)
}

/// A number below `bound`, or 0 when there is none. The slight lean towards the
/// small numbers that the remainder gives does not matter to a test.
pub(crate) fn below(state: &mut u64, bound: usize) -> usize {
    let wide = u64::try_from(bound).unwrap_or(u64::MAX);
    if wide == 0 {
        return 0;
    }
    next(state)
        .checked_rem(wide)
        .and_then(|number| usize::try_from(number).ok())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The first numbers of the generator as its author published them.
    #[test]
    fn a_seed_gives_the_published_sequence() {
        let mut state = 1_234_567;
        assert_eq!(next(&mut state), 6_457_827_717_110_365_317);
        assert_eq!(next(&mut state), 3_203_168_211_198_807_973);
        assert_eq!(next(&mut state), 9_817_491_932_198_370_423);
    }

    #[test]
    fn a_number_below_a_bound_is_below_it() {
        let mut state = 7;
        let drawn: Vec<usize> = (0..200).map(|_| below(&mut state, 3)).collect();
        assert!(drawn.iter().all(|number| *number < 3));
        for each in 0..3 {
            assert!(drawn.contains(&each), "{each} is drawn as well");
        }
        assert_eq!(below(&mut state, 0), 0, "there is no number below 0");
        assert_eq!(below(&mut state, 1), 0);
        let mut again = 7;
        let first = next(&mut again);
        let mut state = 7;
        assert_eq!(
            below(&mut state, 1000),
            usize::try_from(first % 1000).unwrap()
        );
    }
}
