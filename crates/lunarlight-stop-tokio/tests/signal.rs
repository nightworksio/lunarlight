//! Each signal, sent to this process: a test binary of its own, as a signal
//! reaches the whole process, and one test, as it reaches every one.

#![cfg(unix)]

#[cfg(test)]
mod signal {
    use std::pin::pin;
    use std::time::Duration;

    use lunarlight_stop_tokio::signalled;
    use signal_hook::consts::{SIGINT, SIGTERM};
    use tokio::time::timeout;

    #[tokio::test]
    async fn either_signal_is_heard_though_it_came_before_it_was_waited_for() {
        for signal in [SIGTERM, SIGINT] {
            let mut stop = pin!(signalled().unwrap());
            let early = timeout(Duration::from_millis(20), stop.as_mut()).await;
            assert!(early.is_err(), "nobody told it to stop yet");
            signal_hook::low_level::raise(signal).unwrap();
            let told = timeout(Duration::from_secs(10), stop).await;
            assert!(told.is_ok(), "signal {signal} stops it");
        }
        let stop = signalled().unwrap();
        signal_hook::low_level::raise(SIGTERM).unwrap();
        let told = timeout(Duration::from_secs(10), stop).await;
        assert!(told.is_ok(), "one sent before the wait is not lost");
    }
}
