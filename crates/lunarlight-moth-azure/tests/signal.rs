//! A handler told to stop by a signal, in a test binary of its own: a
//! signal reaches the whole process, and no other test's process should be
//! told it.

#![cfg(unix)]

#[cfg(test)]
mod signal {
    use lunarlight_log::Line;
    use lunarlight_moth::App;
    use lunarlight_moth_azure::Azure;
    use tokio::sync::mpsc;

    /// Tells this process to stop once `said` says that it listens.
    async fn terminated(said: &mut mpsc::UnboundedReceiver<String>) {
        // The signals are listened for before the address is, so once the
        // handler listens a signal stops it rather than ends it.
        loop {
            let line = said.recv().await.unwrap();
            if line.starts_with("listening on 127.0.0.1:") {
                break;
            }
        }
        signal_hook::low_level::raise(signal_hook::consts::SIGTERM).unwrap();
    }

    #[tokio::test]
    async fn sigterm_stops_a_handler_that_serves() {
        let (sender, mut said) = mpsc::unbounded_channel();
        let serving = Azure::new()
            .notes(move |line: &Line| {
                sender.send(line.text().to_owned()).ok();
            })
            .serve(App::new(()), "127.0.0.1:0".parse().unwrap());
        let (served, ()) = tokio::join!(serving, terminated(&mut said));
        served.unwrap();
        let mut rest = Vec::new();
        while let Ok(line) = said.try_recv() {
            rest.push(line);
        }
        assert!(rest.iter().any(|line| line == "stopped"), "{rest:?}");
    }
}
