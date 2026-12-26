//! A native process that opens nothing, served for real on a listener of
//! this machine.

#[cfg(test)]
mod server {
    use std::io;

    use lunarlight_moth::{App, Line};
    use lunarlight_moth_tokio::Server;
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

    #[tokio::test]
    async fn an_application_that_does_not_start_is_not_served() {
        let app = App::new(()).starting("cache", async {
            Err::<(), _>(io::Error::other("the cache refused"))
        });
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let serving = Server::new().serve_on(app, listener, std::future::pending());
        assert_eq!(serving.await.unwrap_err().kind(), "start");
    }
}
