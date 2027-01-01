//! A native process that opens nothing, served for real on a listener of
//! this machine.

#[cfg(test)]
mod server {
    use std::io;
    use std::time::Duration;

    use lunarlight_log::Line;
    use lunarlight_moth::{App, Limits, StreamBounds, conformance};
    use lunarlight_moth_tokio::{Beside, Server, ToTls};
    use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
    use tokio::net::{TcpListener, TcpStream};
    use tokio::sync::{mpsc, oneshot};

    #[tokio::test]
    async fn an_application_is_served_with_no_database() {
        // A job of its own is one this server fires, so it starts all the same.
        let yearly = lunarlight_testkit::schedule::utc("0 0 1 1 *").unwrap();
        let (logging, mut logged) = mpsc::unbounded_channel();
        let app = App::new(())
            .log(move |line: &Line| {
                logging.send(line.time().is_some()).ok();
            })
            .get("/hello", || async { "hello" })
            .unwrap()
            .schedule("report", yearly, |_, _| async { Ok::<(), io::Error>(()) })
            .unwrap();
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let (sender, mut said) = mpsc::unbounded_channel();
        let server = Server::new().notes(move |line: &Line| {
            sender.send(line.to_string()).ok();
        });
        let (stop, stopped) = oneshot::channel::<()>();
        let serving = server.serve_on(app, listener, async {
            stopped.await.ok();
        });
        let asking = async {
            let mut client = TcpStream::connect(address).await.unwrap();
            client
                .write_all(
                    b"GET /hello HTTP/1.1\r\nHost: notes.example\r\nConnection: close\r\n\r\n",
                )
                .await
                .unwrap();
            let mut answered = String::new();
            client.read_to_string(&mut answered).await.unwrap();
            stop.send(()).ok();
            answered
        };
        let (ended, answered) = tokio::join!(serving, asking);
        ended.unwrap();
        assert!(answered.starts_with("HTTP/1.1 200 OK\r\n"), "{answered}");
        assert!(answered.ends_with("\r\n\r\nhello"), "{answered}");
        // This machine's random bytes name the request, not a count.
        let id = answered
            .lines()
            .find_map(|line| line.strip_prefix("x-request-id: "))
            .unwrap();
        assert_eq!(id.len(), 32, "{id}");
        // This machine's clock times what the application logs.
        assert_eq!(logged.recv().await, Some(true));
        assert_eq!(
            said.recv().await.unwrap(),
            format!("info listening on {address}")
        );
        assert_eq!(said.recv().await.unwrap(), "info stopped");
    }

    /// What `address` answers a request for `target`, whole.
    async fn asked(address: std::net::SocketAddr, target: &str) -> String {
        let mut client = TcpStream::connect(address).await.unwrap();
        let request =
            format!("GET {target} HTTP/1.1\r\nHost: notes.example\r\nConnection: close\r\n\r\n");
        client.write_all(request.as_bytes()).await.unwrap();
        let mut answered = String::new();
        client.read_to_string(&mut answered).await.unwrap();
        answered
    }

    #[tokio::test]
    async fn each_listener_beside_the_first_serves_what_it_was_given() {
        let hello = || App::new(()).get("/hello", || async { "hello" }).unwrap();
        let health = App::new(()).liveness("/livez").unwrap();
        let mut listeners = Vec::new();
        let mut addresses = Vec::new();
        for _ in 0..4 {
            let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
            addresses.push(listener.local_addr().unwrap());
            listeners.push(listener);
        }
        let [first, second, redirect, probes] = <[_; 4]>::try_from(listeners).unwrap();
        let (sender, mut said) = mpsc::unbounded_channel();
        let server = Server::new()
            .notes(move |line: &Line| {
                sender.send(line.to_string()).ok();
            })
            .beside(Beside::app(second))
            .beside(Beside::redirect(
                redirect,
                ToTls::to("https://notes.example").unwrap(),
            ))
            .beside(Beside::other(probes, health));
        let (stop, stopped) = oneshot::channel::<()>();
        let serving = server.serve_on(hello(), first, async {
            stopped.await.ok();
        });
        let asking = async {
            let mut answers = Vec::new();
            for address in &addresses {
                answers.push(asked(*address, "/hello").await);
            }
            let alive = asked(addresses[3], "/livez").await;
            stop.send(()).unwrap();
            (answers, alive)
        };
        let (ran, (answers, alive)) = tokio::join!(serving, asking);
        ran.unwrap();
        for (answer, status) in answers.iter().zip(["200", "200", "308", "404"]) {
            assert!(
                answer.starts_with(&format!("HTTP/1.1 {status} ")),
                "{answer}"
            );
        }
        assert!(
            answers[2].contains("location: https://notes.example/hello\r\n"),
            "{}",
            answers[2]
        );
        assert!(alive.ends_with(r#"{"status":"pass"}"#), "{alive}");
        for (does, address) in [
            "listening on",
            "listening on",
            "redirecting to TLS on",
            "serving an application beside it on",
        ]
        .iter()
        .zip(&addresses)
        {
            let line = said.recv().await.unwrap();
            assert_eq!(line, format!("info {does} {address}"));
        }
    }

    #[tokio::test]
    async fn nothing_is_served_where_a_listener_beside_the_first_cannot_be() {
        let first = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let taken = first.local_addr().unwrap();
        let server = Server::new().beside(Beside::app(taken));
        let serving = server.serve_on(App::new(()), first, std::future::pending());
        assert_eq!(serving.await.unwrap_err().kind(), "bind");
    }

    #[tokio::test]
    async fn an_application_that_does_not_start_is_not_served() {
        let app = App::new(()).starting("cache", async {
            Err::<(), _>(io::Error::other("the cache refused"))
        });
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let serving = Server::new().serve_on(app, listener, std::future::pending());
        assert_eq!(serving.await.unwrap_err().kind(), "start");
    }

    /// What a server of `app` sends back for `asked`, until it lets the
    /// connection go.
    async fn exchanged(app: App<()>, asked: &str) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let (stop, stopped) = oneshot::channel::<()>();
        let server = Server::new().notes(|_: &Line| {});
        let serving = server.serve_on(app, listener, async {
            stopped.await.ok();
        });
        let asking = async {
            let mut client = TcpStream::connect(address).await.unwrap();
            client.write_all(asked.as_bytes()).await.unwrap();
            let mut answered = Vec::new();
            // A connection broken off may be reset, once what was sent is read.
            client.read_to_end(&mut answered).await.ok();
            stop.send(()).ok();
            String::from_utf8(answered).unwrap()
        };
        let (ended, answered) = tokio::join!(serving, asking);
        ended.unwrap();
        answered
    }

    #[tokio::test]
    async fn a_body_goes_by_in_pieces_and_an_answer_that_broke_off_has_no_end() {
        let app = || {
            let bounds = StreamBounds::new(4, Duration::from_secs(5));
            let app = App::new(()).limits(Limits::new().writing(bounds));
            conformance::streaming(app).unwrap()
        };
        let asked = |chunks: &str| {
            format!(
                "POST /copied HTTP/1.1\r\nhost: localhost\r\nconnection: close\r\n\
                 transfer-encoding: chunked\r\n\r\n{chunks}0\r\n\r\n"
            )
        };
        let whole = exchanged(app(), &asked("2\r\nab\r\n2\r\ncd\r\n")).await;
        assert!(whole.starts_with("HTTP/1.1 200 OK\r\n"), "{whole}");
        assert!(whole.ends_with("0\r\n\r\n"), "{whole}");
        let broken = exchanged(app(), &asked("3\r\nabc\r\n2\r\nde\r\n")).await;
        assert!(!broken.ends_with("0\r\n\r\n"), "{broken}");
    }
}
