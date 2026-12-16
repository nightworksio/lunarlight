use std::task::Waker;

use super::*;

#[test]
fn a_whole_body_is_one_frame_of_a_known_length_and_ends_after_it() {
    let mut whole = Whole::new(b"abc".to_vec());
    assert!(!whole.is_end_stream());
    assert_eq!(whole.size_hint().exact(), Some(3));
    let mut context = Context::from_waker(Waker::noop());
    let Poll::Ready(Some(Ok(frame))) = Pin::new(&mut whole).poll_frame(&mut context) else {
        panic!("no frame");
    };
    assert_eq!(frame.into_data().unwrap(), Bytes::from_static(b"abc"));
    assert!(whole.is_end_stream());
    assert_eq!(whole.size_hint().exact(), Some(0));
    assert!(matches!(
        Pin::new(&mut whole).poll_frame(&mut context),
        Poll::Ready(None)
    ));
}
