use super::*;

#[test]
fn arrays_are_read_from_the_front_and_the_rest_is_left() {
    let mut reader = Reader::new(&[1, 2, 3]);
    assert_eq!(reader.array::<4>(), None);
    assert_eq!(reader.array::<2>(), Some([1, 2]));
    assert_eq!(reader.left(), &[3]);
    assert_eq!(reader.array::<1>(), Some([3]));
    assert_eq!(reader.array::<1>(), None);
    assert_eq!(reader.left(), &[] as &[u8]);
}

#[test]
#[cfg(feature = "push")]
fn each_read_takes_its_bytes_big_endian_from_the_front() {
    let mut reader = Reader::new(&[7, 0, 0, 1, 2, 9, 8, 2, 5, 6, 3]);
    assert_eq!(reader.byte(), Some(7));
    assert_eq!(reader.u32(), Some(0x0000_0102));
    assert_eq!(reader.array::<2>(), Some([9, 8]));
    assert_eq!(reader.counted(), Some(&[5, 6][..]));
    assert_eq!(reader.left(), &[3]);
}

#[test]
#[cfg(feature = "push")]
fn a_read_past_the_end_takes_nothing() {
    let mut reader = Reader::new(&[1, 2, 3]);
    assert_eq!(reader.u32(), None);
    assert_eq!(reader.array::<4>(), None);
    assert_eq!(reader.left(), &[1, 2, 3]);
    assert_eq!(reader.array::<3>(), Some([1, 2, 3]));
    assert_eq!(reader.byte(), None);
    assert_eq!(reader.left(), &[] as &[u8]);
}

#[test]
#[cfg(feature = "push")]
fn a_counted_field_is_its_length_and_that_many() {
    let mut reader = Reader::new(&[3, 1, 2]);
    assert_eq!(reader.counted(), None);
    let mut reader = Reader::new(&[0, 4]);
    assert_eq!(reader.counted(), Some(&[][..]));
    assert_eq!(reader.left(), &[4]);
    assert_eq!(Reader::new(&[]).counted(), None);
}
