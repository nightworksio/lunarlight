use super::*;

#[test]
fn a_read_takes_what_it_names_big_endian() {
    let mut reader = Reader::new(&[1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11]);
    assert_eq!(reader.byte(), Some(1));
    assert_eq!(reader.u16(), Some(0x0203));
    assert_eq!(reader.u32(), Some(0x0405_0607));
    assert_eq!(reader.array::<2>(), Some([8, 9]));
    assert_eq!(reader.left(), &[10, 11]);
    assert_eq!(reader.take(2), Some(&[10, 11][..]));
    assert_eq!(reader.end(), Some(()));
}

#[test]
fn a_reader_refuses_to_read_past_the_end() {
    let mut reader = Reader::new(&[1]);
    assert_eq!(reader.u16(), None);
    let mut reader = Reader::new(&[1, 2, 3]);
    assert_eq!(reader.u32(), None);
    assert_eq!(reader.u16(), Some(0x0102));
    assert_eq!(reader.end(), None);
    assert_eq!(reader.take(2), None);
    assert_eq!(reader.left(), &[3]);
    let mut reader = Reader::new(&[]);
    assert_eq!(reader.byte(), None);
    assert_eq!(reader.end(), Some(()));
}

#[test]
fn a_sized_buffer_is_its_length_and_that_many() {
    let mut reader = Reader::new(&[0, 2, 1, 2, 3]);
    assert_eq!(reader.sized(), Some(&[1, 2][..]));
    assert_eq!(reader.left(), &[3]);
    let mut reader = Reader::new(&[0, 3, 1, 2]);
    assert_eq!(reader.sized(), None);
    let mut reader = Reader::new(&[0, 0]);
    assert_eq!(reader.sized(), Some(&[][..]));
    assert_eq!(reader.end(), Some(()));
}
