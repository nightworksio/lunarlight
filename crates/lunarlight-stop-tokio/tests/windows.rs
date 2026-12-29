//! Each of Windows' ways to stop a process is listened for.

#![cfg(windows)]

#[cfg(test)]
mod windows {
    use std::pin::pin;
    use std::time::Duration;

    use lunarlight_stop_tokio::signalled;
    use tokio::time::timeout;

    #[tokio::test]
    async fn every_way_to_stop_is_listened_for_and_none_has_come() {
        let mut stop = pin!(signalled().unwrap());
        let early = timeout(Duration::from_millis(20), stop.as_mut()).await;
        assert!(early.is_err(), "nobody told it to stop yet");
    }
}
