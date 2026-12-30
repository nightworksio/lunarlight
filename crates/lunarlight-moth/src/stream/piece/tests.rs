use super::*;

#[test]
fn a_piece_reads_as_the_bytes_it_holds_or_shares() {
    let shared: Arc<[u8]> = Arc::from(&b"abcdef"[..]);
    let own = Piece::from(b"cd".to_vec());
    let lasting = Piece::from(&b"cd"[..]);
    let part = Piece::shared(Arc::clone(&shared), 2..4);
    for piece in [&own, &lasting, &part] {
        assert_eq!(piece.as_ref(), b"cd");
        assert_eq!(&**piece, b"cd");
        assert_eq!(piece.len(), 2);
    }
    assert_eq!(own, part);
    assert_ne!(own, Piece::from(b"ce".to_vec()));
    assert_eq!(part.clone().into_vec(), b"cd");
    assert_eq!(lasting.into_vec(), b"cd");
    assert_eq!(own.into_vec(), b"cd");
}

#[test]
fn a_shared_piece_is_cut_to_the_bytes_there_are() {
    let shared: Arc<[u8]> = Arc::from(&b"abc"[..]);
    assert_eq!(Piece::shared(Arc::clone(&shared), 1..9).as_ref(), b"bc");
    assert_eq!(Piece::shared(Arc::clone(&shared), 0..3).as_ref(), b"abc");
    assert_eq!(Piece::shared(Arc::clone(&shared), 0..2).as_ref(), b"ab");
    assert!(Piece::shared(Arc::clone(&shared), 7..9).is_empty());
    assert!(Piece::shared(Arc::clone(&shared), 3..3).is_empty());
    assert_eq!(Piece::shared(shared, 2..3).as_ref(), b"c");
}

#[test]
fn a_piece_says_its_length_and_none_of_its_bytes() {
    let piece = Piece::from(b"secret".to_vec());
    assert_eq!(format!("{piece:?}"), "Piece { length: 6, .. }");
}
