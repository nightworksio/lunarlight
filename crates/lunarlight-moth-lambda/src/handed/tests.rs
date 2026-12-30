use std::task::Waker;

use http::HeaderMap;
use lunarlight_testkit::answered;

use super::*;

#[test]
fn a_body_is_handed_over_whole_or_as_its_one_piece() {
    let taken = Taken::new(Some(8), &HeaderMap::new());
    let whole = answered(Whole(b"hi".to_vec()).whole(taken)).unwrap();
    assert_eq!(whole.unwrap(), b"hi");
    let mut pieces = Whole(b"hi".to_vec()).pieces();
    let mut context = Context::from_waker(Waker::noop());
    let Poll::Ready(Some(Ok(piece))) = pieces.poll_piece(&mut context) else {
        panic!("the body is handed over as one piece at once");
    };
    assert_eq!(piece, b"hi");
    assert!(matches!(pieces.poll_piece(&mut context), Poll::Ready(None)));
}

#[tokio::test]
async fn a_wait_lasts_as_long_as_it_was_asked_to() {
    let before = tokio::time::Instant::now();
    Waited.sleep(Duration::from_millis(5)).await;
    assert!(before.elapsed() >= Duration::from_millis(5));
}
