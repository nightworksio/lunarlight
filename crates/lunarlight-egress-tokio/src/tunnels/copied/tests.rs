use std::task::Context;

use tokio::io::{BufStream, DuplexStream, duplex};

use super::*;

const QUIET: Duration = Duration::from_mins(1);

#[tokio::test]
async fn what_was_read_ahead_goes_first_and_every_byte_is_counted() {
    let (mut client, near_client) = duplex(64);
    // It takes the bytes in pieces.
    let (mut host, near_host) = duplex(4);
    let moved = Moved::default();
    let ahead = Zeroizing::new(b"ahead".to_vec());
    let play = async {
        client.write_all(b" and on").await.unwrap();
        client.shutdown().await.unwrap();
        let mut asked = Vec::new();
        host.read_to_end(&mut asked).await.unwrap();
        assert_eq!(asked, b"ahead and on");
        host.write_all(b"yes").await.unwrap();
        host.shutdown().await.unwrap();
    };
    let copying = copied(near_client, ahead, near_host, &moved, QUIET);
    let (stopped, ()) = tokio::join!(copying, play);
    assert_eq!(stopped, Stopped::Ended);
    assert_eq!((moved.sent(), moved.received()), (12, 3));
}

/// A stream that takes nothing, and does not say why.
struct Full;

impl AsyncWrite for Full {
    fn poll_write(self: Pin<&mut Self>, _: &mut Context<'_>, _: &[u8]) -> Poll<io::Result<usize>> {
        Poll::Ready(Ok(0))
    }

    fn poll_flush(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<io::Result<()>> {
        Poll::Ready(Ok(()))
    }

    fn poll_shutdown(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<io::Result<()>> {
        Poll::Ready(Ok(()))
    }
}

#[tokio::test]
async fn a_stream_that_takes_nothing_is_not_asked_for_ever() {
    let count = AtomicU64::new(0);
    let error = counted(&mut Full, b"a", &count).await.unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::WriteZero);
    assert_eq!(count.load(Ordering::Relaxed), 0);
}

/// Two connections copied to each other for as long as [`QUIET`] lets them,
/// their far ends given to `play`, how that ended, and after how long.
async fn between<F: Future<Output = ()>>(
    play: impl FnOnce(DuplexStream, DuplexStream) -> F,
) -> (Stopped, Duration) {
    within(QUIET, play).await
}

/// The same, for as long as `quiet` lets them.
async fn within<F: Future<Output = ()>>(
    quiet: Duration,
    play: impl FnOnce(DuplexStream, DuplexStream) -> F,
) -> (Stopped, Duration) {
    let began = Instant::now();
    let (client, near_client) = duplex(64);
    let (host, near_host) = duplex(64);
    let moved = Moved::default();
    let copying = async {
        let nothing = Zeroizing::default();
        let stopped = copied(near_client, nothing, near_host, &moved, quiet).await;
        (stopped, began.elapsed())
    };
    tokio::join!(copying, play(client, host)).0
}

#[tokio::test(start_paused = true)]
async fn a_side_that_ended_hears_the_other_out() {
    let (stopped, _) = between(|mut client, mut host| async move {
        client.write_all(b"asked").await.unwrap();
        client.shutdown().await.unwrap();
        let mut asked = Vec::new();
        host.read_to_end(&mut asked).await.unwrap();
        assert_eq!(asked, b"asked", "the end is handed on");
        host.write_all(b"answered").await.unwrap();
        drop(host);
        let mut answered = Vec::new();
        client.read_to_end(&mut answered).await.unwrap();
        assert_eq!(answered, b"answered");
    })
    .await;
    assert_eq!(stopped, Stopped::Ended);
}

#[tokio::test]
async fn a_side_that_is_gone_breaks_the_other_off() {
    let (stopped, _) = between(|mut client, host| async move {
        drop(host);
        client.write_all(b"asked").await.unwrap();
    })
    .await;
    assert_eq!(stopped, Stopped::Broken);
}

#[tokio::test(start_paused = true)]
async fn two_sides_are_given_up_on_a_time_after_the_last_byte_moved() {
    let most = Duration::from_secs(59);
    let (stopped, after) = between(|mut client, mut host| async move {
        sleep(most).await;
        client.write_all(b"a").await.unwrap();
        assert_eq!(host.read_u8().await.unwrap(), b'a');
        sleep(most).await;
        host.write_all(b"b").await.unwrap();
        assert_eq!(client.read_u8().await.unwrap(), b'b');
        // Neither ends, and neither says more.
        sleep(QUIET * 2).await;
    })
    .await;
    assert_eq!((stopped, after), (Stopped::Quiet, most * 2 + QUIET));
}

#[tokio::test(start_paused = true)]
async fn two_sides_may_be_quiet_for_longer_than_a_clock_counts() {
    let (stopped, after) = within(Duration::MAX, |mut client, mut host| async move {
        client.write_all(b"a").await.unwrap();
        assert_eq!(host.read_u8().await.unwrap(), b'a');
        sleep(QUIET * 2).await;
    })
    .await;
    assert_eq!((stopped, after), (Stopped::Ended, QUIET * 2));
}

#[tokio::test(start_paused = true)]
async fn a_side_that_takes_nothing_is_still_heard_and_kept_open_by_what_it_says() {
    let most = Duration::from_secs(59);
    let (stopped, after) = between(|client, mut host| async move {
        let (mut hears, mut says) = split(client);
        let much = vec![0; HELD * 2];
        let saying = tokio::time::timeout(QUIET.saturating_mul(3), says.write_all(&much));
        let hearing = async {
            for _ in 0..4 {
                sleep(most).await;
                host.write_all(b"b").await.unwrap();
                assert_eq!(hears.read_u8().await.unwrap(), b'b');
            }
        };
        let (said, ()) = tokio::join!(saying, hearing);
        assert!(said.is_err(), "it is never all taken");
        sleep(QUIET.saturating_mul(2)).await;
    })
    .await;
    let heard = most.saturating_mul(4);
    assert_eq!(
        (stopped, after),
        (Stopped::Quiet, heard.saturating_add(QUIET))
    );
}

#[tokio::test(start_paused = true)]
async fn a_host_that_is_slow_is_handed_every_byte_in_its_order() {
    let much: Vec<u8> = (0..=u8::MAX).cycle().take(HELD * 3 + 7).collect();
    let sent = much.clone();
    let (stopped, _) = between(|mut client, mut host| async move {
        let saying = async {
            client.write_all(&sent).await.unwrap();
            client.shutdown().await.unwrap();
        };
        let hearing = async {
            let (mut heard, mut some) = (Vec::new(), [0; 1021]);
            loop {
                sleep(Duration::from_millis(1)).await;
                match host.read(&mut some).await.unwrap() {
                    0 => break heard,
                    read => heard.extend_from_slice(&some[..read]),
                }
            }
        };
        let ((), heard) = tokio::join!(saying, hearing);
        assert!(heard == much, "{} of {} bytes", heard.len(), much.len());
        host.shutdown().await.unwrap();
    })
    .await;
    assert_eq!(stopped, Stopped::Ended);
}

#[tokio::test(start_paused = true)]
async fn a_side_that_holds_what_it_is_given_is_told_to_send_it() {
    let (mut client, near_client) = duplex(64);
    let (mut host, near_host) = duplex(64);
    let moved = Moved::default();
    // As TLS may, it sends a write once it is flushed, or has much of them.
    let holding = BufStream::new(near_host);
    let copying = copied(near_client, Zeroizing::default(), holding, &moved, QUIET);
    let play = async move {
        // Neither ends: the one waits for the other's answer.
        client.write_all(b"asked").await.unwrap();
        let mut asked = [0; 5];
        let heard = tokio::time::timeout(QUIET / 2, host.read_exact(&mut asked)).await;
        assert!(matches!(heard, Ok(Ok(_))), "{heard:?}");
        assert_eq!(&asked, b"asked");
    };
    let (stopped, ()) = tokio::join!(copying, play);
    assert_eq!(stopped, Stopped::Ended);
}

#[tokio::test(start_paused = true)]
async fn a_side_that_takes_nothing_is_no_byte_moved() {
    let (stopped, after) = between(|mut client, host| async move {
        // More than every buffer on the way holds.
        let much = vec![0; HELD * 2];
        let written = tokio::time::timeout(QUIET * 3, client.write_all(&much)).await;
        assert!(!matches!(written, Ok(Ok(()))), "it is never all taken");
        drop(host);
    })
    .await;
    assert_eq!((stopped, after), (Stopped::Quiet, QUIET));
}
