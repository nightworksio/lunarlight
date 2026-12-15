use lunarlight_testkit::FakeRandom;

use super::*;

#[test]
fn every_draw_is_the_port_s_bytes_in_their_order() {
    let source = FakeRandom::of((1..=20).collect::<Vec<u8>>());
    let mut drawn = Drawn(&source);
    assert_eq!(drawn.try_next_u32(), Ok(u32::from_le_bytes([1, 2, 3, 4])));
    assert_eq!(
        drawn.try_next_u64(),
        Ok(u64::from_le_bytes([5, 6, 7, 8, 9, 10, 11, 12]))
    );
    let mut bytes = [0; 8];
    assert_eq!(drawn.try_fill_bytes(&mut bytes), Ok(()));
    assert_eq!(bytes, [13, 14, 15, 16, 17, 18, 19, 20]);
}

#[test]
fn a_source_with_nothing_left_is_an_error_and_never_a_number() {
    let source = FakeRandom::of([1, 2, 3]);
    let mut drawn = Drawn(&source);
    assert!(drawn.try_next_u32().is_err());
    assert!(drawn.try_next_u64().is_err());
    assert!(drawn.try_fill_bytes(&mut [0; 4]).is_err());
    assert_eq!(drawn.try_fill_bytes(&mut [0; 3]), Ok(()));
}

#[test]
fn a_recorded_draw_is_the_port_s_and_its_first_error_is_kept() {
    let source = FakeRandom::of((1..=14).collect::<Vec<u8>>());
    let mut recorded = Recorded::new(&source);
    assert_eq!(
        recorded.try_next_u32(),
        Ok(u32::from_le_bytes([1, 2, 3, 4]))
    );
    assert_eq!(
        recorded.try_next_u64(),
        Ok(u64::from_le_bytes([5, 6, 7, 8, 9, 10, 11, 12]))
    );
    let mut bytes = [0; 2];
    assert_eq!(recorded.try_fill_bytes(&mut bytes), Ok(()));
    assert_eq!(bytes, [13, 14]);
    let first = recorded.try_next_u64().unwrap_err();
    assert!(first.to_string().contains("0 bytes left, and 8"), "{first}");
    assert!(recorded.try_next_u32().is_err());
    assert!(recorded.try_fill_bytes(&mut [0; 1]).is_err());
    assert_eq!(recorded.failed(), Some(first));
}

#[test]
fn a_recorded_draw_that_never_failed_keeps_no_error() {
    let source = FakeRandom::of([1, 2, 3, 4]);
    let mut recorded = Recorded::new(&source);
    assert!(recorded.try_next_u32().is_ok());
    assert_eq!(recorded.failed(), None);
    // Each way of drawing keeps its own error, the first of them.
    for draw in [0, 1, 2] {
        let mut recorded = Recorded::new(&source);
        let failed = match draw {
            0 => recorded.try_next_u32().map(drop),
            1 => recorded.try_next_u64().map(drop),
            _ => recorded.try_fill_bytes(&mut [0; 1]),
        };
        assert_eq!(recorded.failed(), failed.err());
    }
}
