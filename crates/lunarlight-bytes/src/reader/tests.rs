use super::*;

#[test]
fn a_read_takes_what_it_names_big_endian() {
    let mut reader = Reader::new(&[1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11]);
    assert_eq!(reader.byte(), Ok(1));
    assert_eq!(reader.u16(), Ok(0x0203));
    assert_eq!(reader.u32(), Ok(0x0405_0607));
    assert_eq!(reader.array::<2>(), Ok([8, 9]));
    assert_eq!(reader.left(), &[10, 11]);
    assert_eq!(reader.take(2), Ok(&[10, 11][..]));
    assert_eq!(reader.end(), Ok(()));
}

#[test]
fn eight_bytes_are_a_u64_most_significant_first() {
    let mut reader = Reader::new(&[1, 2, 3, 4, 5, 6, 7, 8, 0xff]);
    assert_eq!(reader.u64(), Ok(0x0102_0304_0506_0708));
    assert_eq!(reader.u64(), Err(Error::Short));
    assert_eq!(reader.left(), &[0xff]);
    let mut reader = Reader::new(&[0xff; 8]);
    assert_eq!(reader.u64(), Ok(u64::MAX));
    assert_eq!(reader.end(), Ok(()));
}

#[test]
fn a_reader_refuses_to_read_past_the_end() {
    let mut reader = Reader::new(&[1]);
    assert_eq!(reader.u16(), Err(Error::Short));
    let mut reader = Reader::new(&[1, 2, 3]);
    assert_eq!(reader.u32(), Err(Error::Short));
    assert_eq!(reader.u16(), Ok(0x0102));
    assert_eq!(reader.end(), Err(Error::Trailing));
    assert_eq!(reader.take(2), Err(Error::Short));
    assert_eq!(reader.left(), &[3]);
    let mut reader = Reader::new(&[]);
    assert_eq!(reader.byte(), Err(Error::Short));
    assert_eq!(reader.end(), Ok(()));
}

#[test]
fn arrays_are_read_from_the_front_and_the_rest_is_left() {
    let mut reader = Reader::new(&[1, 2, 3]);
    assert_eq!(reader.array::<4>(), Err(Error::Short));
    assert_eq!(reader.array::<2>(), Ok([1, 2]));
    assert_eq!(reader.left(), &[3]);
    assert_eq!(reader.array::<1>(), Ok([3]));
    assert_eq!(reader.array::<1>(), Err(Error::Short));
    assert_eq!(reader.array::<0>(), Ok([]));
    assert_eq!(reader.left(), &[] as &[u8]);
}

#[test]
fn a_read_past_the_end_takes_nothing() {
    let mut reader = Reader::new(&[1, 2, 3]);
    assert_eq!(reader.u32(), Err(Error::Short));
    assert_eq!(reader.array::<4>(), Err(Error::Short));
    assert_eq!(reader.take(4), Err(Error::Short));
    assert_eq!(reader.left(), &[1, 2, 3]);
    assert_eq!(reader.array::<3>(), Ok([1, 2, 3]));
    assert_eq!(reader.byte(), Err(Error::Short));
    assert_eq!(reader.left(), &[] as &[u8]);
}

#[test]
fn a_field_one_byte_counts_is_its_length_and_that_many() {
    let mut reader = Reader::new(&[2, 5, 6, 3]);
    assert_eq!(reader.counted_u8(), Ok(&[5, 6][..]));
    assert_eq!(reader.left(), &[3]);
    let mut reader = Reader::new(&[0, 4]);
    assert_eq!(reader.counted_u8(), Ok(&[][..]));
    assert_eq!(reader.left(), &[4]);
    assert_eq!(Reader::new(&[]).counted_u8(), Err(Error::Short));
}

#[test]
fn a_field_two_bytes_count_is_its_length_and_that_many() {
    let mut reader = Reader::new(&[0, 2, 1, 2, 3]);
    assert_eq!(reader.counted_u16(), Ok(&[1, 2][..]));
    assert_eq!(reader.left(), &[3]);
    let mut reader = Reader::new(&[1, 0, 9]);
    assert_eq!(reader.counted_u16(), Err(Error::Short));
    let mut reader = Reader::new(&[0, 0]);
    assert_eq!(reader.counted_u16(), Ok(&[][..]));
    assert_eq!(reader.end(), Ok(()));
    assert_eq!(Reader::new(&[0]).counted_u16(), Err(Error::Short));
}

#[test]
fn a_field_cut_short_takes_not_even_its_length() {
    let mut reader = Reader::new(&[3, 1, 2]);
    assert_eq!(reader.counted_u8(), Err(Error::Short));
    assert_eq!(reader.left(), &[3, 1, 2]);
    let mut reader = Reader::new(&[0, 3, 1, 2]);
    assert_eq!(reader.counted_u16(), Err(Error::Short));
    assert_eq!(reader.left(), &[0, 3, 1, 2]);
    assert_eq!(reader.take(1), Ok(&[0][..]));
}

#[test]
fn a_reader_is_shown_by_how_much_is_left_and_none_of_it() {
    let mut reader = Reader::new(b"a secret");
    assert_eq!(format!("{reader:?}"), "Reader { left: 8 }");
    assert_eq!(reader.take(2), Ok(&b"a "[..]));
    assert_eq!(format!("{reader:?}"), "Reader { left: 6 }");
}
