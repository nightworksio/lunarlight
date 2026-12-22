//! The numbers a seed gives: the same in every run, on every host.

/// Numbers that look random and are the same in every run and on every host,
/// for a test that tries many inputs: a failure names an input that fails
/// again. One seed is one sequence, of `SplitMix64`, which
/// [`FakeRandom::seeded`](crate::FakeRandom::seeded) draws its bytes from
/// too.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Seeded(u64);

impl Seeded {
    /// The sequence of `seed`.
    #[must_use]
    pub const fn new(seed: u64) -> Self {
        Self(seed)
    }

    /// The next number.
    pub fn number(&mut self) -> u64 {
        next(&mut self.0)
    }

    /// The next number below `bound`, or 0 when there is none. The slight
    /// lean towards the small numbers that the remainder gives does not matter
    /// to a test.
    pub fn below(&mut self, bound: usize) -> usize {
        below(&mut self.0, bound)
    }

    /// A text of up to eight of `pieces`, each drawn as often as another,
    /// for a test that tries texts made of the parts that matter to it:
    /// escapes, quotes, a character of each width. Nothing where there are
    /// no pieces.
    pub fn text(&mut self, pieces: &[&str]) -> String {
        let length = self.below(9);
        (0..length)
            .filter_map(|_| pieces.get(self.below(pieces.len())))
            .copied()
            .collect()
    }
}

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
    fn a_seeded_sequence_is_the_generator_s() {
        let mut seeded = Seeded::new(1_234_567);
        assert_eq!(seeded.number(), 6_457_827_717_110_365_317);
        assert_eq!(seeded.clone().number(), seeded.number());
        let (mut one, mut state) = (Seeded::new(7), 7);
        assert_eq!(one.below(1000), below(&mut state, 1000));
        assert_eq!(one.below(0), 0);
    }

    #[test]
    fn a_text_is_up_to_eight_of_its_pieces_in_any_order() {
        let mut seeded = Seeded::new(7);
        let texts: Vec<String> = (0..300).map(|_| seeded.text(&["a", "bc"])).collect();
        let counts: Vec<usize> = texts
            .iter()
            .map(|text| text.matches('a').count() + text.matches("bc").count())
            .collect();
        assert!(counts.iter().all(|count| *count <= 8));
        for count in 0..=8 {
            assert!(counts.contains(&count), "a text of {count} pieces is drawn");
        }
        assert!(texts.iter().any(|text| text.starts_with('a')));
        assert!(texts.iter().any(|text| text.starts_with("bc")));
        assert_eq!(Seeded::new(7).text(&[]), "");
        // The length is drawn first, and then each piece in turn.
        let mut again = Seeded::new(7);
        let length = again.below(9);
        let drawn: String = (0..length)
            .map(|_| if again.below(2) == 0 { "a" } else { "b" })
            .collect();
        assert_eq!(Seeded::new(7).text(&["a", "b"]), drawn);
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
