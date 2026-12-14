use super::*;

const SECOND: Duration = Duration::from_secs(1);

#[test]
fn a_share_is_at_most_all_of_the_wait() {
    assert_eq!(Jitter::percent(0).map(Jitter::get), Some(0));
    assert_eq!(Jitter::percent(100).map(Jitter::get), Some(100));
    assert_eq!(Jitter::percent(101), None);
    assert_eq!(Jitter::TENTH.get(), 10);
}

#[test]
fn a_wait_is_moved_within_its_share_and_on_average_not_at_all() {
    let tenth = |draw| Jitter::TENTH.spread(SECOND, draw);
    assert_eq!(tenth(0), Duration::from_millis(900));
    assert_eq!(tenth(16_384), Duration::from_millis(950));
    assert_eq!(tenth(32_768), SECOND);
    assert_eq!(tenth(49_152), Duration::from_millis(1_050));
    assert_eq!(tenth(u16::MAX), Duration::from_millis(1_099));
}

#[test]
fn a_wait_is_moved_in_whole_milliseconds() {
    let odd = Duration::from_micros(2_500_700);
    assert_eq!(
        Jitter::TENTH.spread(odd, 32_768),
        Duration::from_millis(2_500)
    );
    assert_eq!(Jitter::TENTH.spread(odd, 0), Duration::from_millis(2_250));
    let none = Jitter::percent(0).unwrap();
    assert_eq!(none.spread(odd, u16::MAX), Duration::from_millis(2_500));
}

#[test]
fn all_of_a_wait_moves_it_from_nothing_to_twice_as_long() {
    let all = Jitter::percent(100).unwrap();
    assert_eq!(all.spread(SECOND, 0), Duration::ZERO);
    assert_eq!(all.spread(SECOND, 32_768), SECOND);
    assert_eq!(all.spread(SECOND, u16::MAX), Duration::from_millis(1_999));
}

#[test]
fn the_longest_wait_is_moved_without_overflowing() {
    let all = Jitter::percent(100).unwrap();
    assert_eq!(all.spread(Duration::MAX, 0), Duration::ZERO);
    let most = Duration::from_millis(u64::MAX);
    assert_eq!(all.spread(Duration::MAX, 32_768), most);
    assert_eq!(all.spread(Duration::MAX, u16::MAX), most);
    assert_eq!(
        Jitter::TENTH.spread(Duration::ZERO, u16::MAX),
        Duration::ZERO
    );
}

#[test]
fn a_wait_every_language_counts_is_moved_no_further_than_they_count() {
    let all = Jitter::percent(100).unwrap();
    let most = Duration::from_millis(MOST_INSTANT_MS);
    assert_eq!(all.spread(most, u16::MAX), most);
    assert_eq!(all.spread(most, 32_768), most);
    assert_eq!(all.spread(most, 0), Duration::ZERO);
    // A millisecond short of it, which all of it would move to nearly
    // twice as long.
    let short = Duration::from_millis(9_007_199_254_740_990);
    assert_eq!(all.spread(short, u16::MAX), most);
    assert_eq!(all.spread(short, 32_768), short);
    // A longer wait is kept as it is, and never moved longer.
    let longer = Duration::from_millis(9_007_199_254_740_993);
    let none = Jitter::percent(0).unwrap();
    assert_eq!(none.spread(longer, u16::MAX), longer);
    assert_eq!(Jitter::TENTH.spread(longer, u16::MAX), longer);
}
