//! Two servers of one process, whose panics pass through the rules of both. The
//! hook is the process's, so the test has a process of its own.

#[cfg(test)]
mod beside {
    use lunarlight_log::Line;
    use lunarlight_moth::App;
    use lunarlight_moth_tokio::Server;
    use lunarlight_redact::Redactor;
    use lunarlight_secret::Secret;
    use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
    use tokio::net::{TcpListener, TcpStream};
    use tokio::sync::{mpsc, oneshot};

    const ALPHA: &str = "alpha horse battery staple";
    const BETA: &str = "beta zebra lantern orchard";

    /// An application that knows `secret`, whose `/panicking` says it and whose
    /// `/calm` panics with no secret.
    fn knowing(secret: &'static str) -> App<()> {
        let known = vec![Secret::new(secret.to_owned())];
        let redactor = Redactor::builder().known(known).build().unwrap();
        App::new(())
            .redactor(redactor)
            .get("/panicking", move || async move {
                assert!(secret.is_empty(), "it held {secret}");
            })
            .unwrap()
            .get("/calm", move || async move {
                assert!(secret.is_empty(), "nothing was found");
            })
            .unwrap()
    }

    /// The status `path` is answered with by the server on `address`.
    async fn asked(address: std::net::SocketAddr, path: &str) -> String {
        let mut client = TcpStream::connect(address).await.unwrap();
        let request =
            format!("GET {path} HTTP/1.1\r\nhost: localhost\r\nconnection: close\r\n\r\n");
        client.write_all(request.as_bytes()).await.unwrap();
        let mut answered = String::new();
        client.read_to_string(&mut answered).await.unwrap();
        answered.lines().next().unwrap_or_default().to_owned()
    }

    #[tokio::test]
    async fn two_servers_each_withhold_their_own_secret_in_both_logs() {
        let mut servers = Vec::new();
        for secret in [ALPHA, BETA] {
            let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
            let address = listener.local_addr().unwrap();
            let (sender, said) = mpsc::unbounded_channel();
            let server = Server::new().notes(move |line: &Line| {
                sender.send(line.to_string()).ok();
            });
            let (stop, stopped) = oneshot::channel::<()>();
            let serving = tokio::spawn(server.serve_on(knowing(secret), listener, async move {
                stopped.await.ok();
            }));
            // It is answered once it started, so its rules are known by then.
            assert!(asked(address, "/nowhere").await.contains(" 404 "));
            servers.push((address, said, stop, serving));
        }
        // One that fails to start takes nothing away.
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let failing = App::new(()).starting("a step", async {
            Err::<(), _>(std::io::Error::other("it is broken"))
        });
        let failed = Server::new().serve_on(failing, listener, std::future::pending());
        assert_eq!(failed.await.unwrap_err().kind(), "start");
        let addresses: Vec<_> = servers.iter().map(|(address, ..)| *address).collect();
        for path in ["/panicking", "/calm"] {
            for address in &addresses {
                assert!(asked(*address, path).await.contains(" 500 "));
            }
        }
        for (_, mut said, stop, serving) in servers {
            stop.send(()).unwrap();
            serving.await.unwrap().unwrap();
            let mut lines = Vec::new();
            while let Ok(line) = said.try_recv() {
                lines.push(line);
            }
            let panicked = lines
                .iter()
                .filter(|line| line.starts_with("error a panic at "));
            assert_eq!(panicked.count(), 4, "{lines:?}");
            let plain = lines
                .iter()
                .filter(|line| line.contains("nothing was found"));
            assert_eq!(plain.count(), 2, "{lines:?}");
            for line in &lines {
                for part in ALPHA.split(' ').chain(BETA.split(' ')) {
                    assert!(!line.contains(part), "{line}");
                }
            }
        }
    }
}
