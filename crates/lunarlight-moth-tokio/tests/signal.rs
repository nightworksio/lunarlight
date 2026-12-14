//! A process told to stop by a signal, in a test binary of its own: a
//! signal reaches the whole process, and no other test's process should be
//! told it.

#![cfg(unix)]

#[cfg(test)]
mod signal {
    use lunarlight_moth::{App, Line};
    use lunarlight_moth_tokio::{Backend, Config, Host};
    use tokio::net::TcpListener;
    use tokio::sync::mpsc;

    /// A process over a database in memory that listens on `listen`, and the
    /// texts of what it says of itself.
    async fn opened(listen: &str) -> (Host, mpsc::UnboundedReceiver<String>) {
        let mut config = Config::new(Backend::Memory);
        config.listen = listen.parse().unwrap();
        let (sender, said) = mpsc::unbounded_channel();
        let host = Host::open(config).await.unwrap().notes(move |line: &Line| {
            sender.send(line.text().to_owned()).ok();
        });
        (host, said)
    }

    #[tokio::test]
    async fn sigterm_stops_a_process_that_serves() {
        let (host, mut said) = opened("127.0.0.1:0").await;
        let app = App::new(()).get("/hello", || async { "hello" }).unwrap();
        let serving = host.serve(app);
        let signalling = async {
            // The signals are listened for before the address is, so once the
            // process listens a signal stops it rather than ends it.
            let listening = said.recv().await.unwrap();
            assert!(
                listening.starts_with("listening on 127.0.0.1:"),
                "{listening}"
            );
            signal_hook::low_level::raise(signal_hook::consts::SIGTERM).unwrap();
        };
        let (served, ()) = tokio::join!(serving, signalling);
        served.unwrap();
        assert_eq!(said.recv().await.unwrap(), "stopped");
    }

    #[tokio::test]
    async fn an_address_that_is_taken_is_refused() {
        let taken = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = taken.local_addr().unwrap().to_string();
        let (host, _) = opened(&address).await;
        let refused = host.serve(App::new(())).await.unwrap_err();
        assert_eq!(refused.kind(), "bind");
    }
}
