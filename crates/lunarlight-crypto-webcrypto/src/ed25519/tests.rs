use super::*;

#[test]
fn a_scalar_below_the_order_is_reduced_and_the_order_and_above_are_not() {
    let mut below = ORDER;
    below[0] = 0xec;
    let mut top = [0xff; 32];
    top[31] = 0x0f;
    for scalar in [[0; 32], below, top] {
        assert!(reduced(&scalar), "{scalar:02x?}");
    }
    let mut above = ORDER;
    above[0] = 0xee;
    let mut high = [0; 32];
    high[31] = 0x11;
    for scalar in [ORDER, above, high, [0xff; 32]] {
        assert!(!reduced(&scalar), "{scalar:02x?}");
    }
}

#[test]
fn a_scalar_of_another_length_is_not_one() {
    assert!(!reduced(&[0; 31]));
    assert!(!reduced(&[0; 33]));
    assert!(!reduced(&[]));
}
