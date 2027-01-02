//! What a panic says, written where a native process's lines go. A process
//! has one hook for its panics, which each server that starts sets, so the
//! test has a process of its own: no other server starts beside it.

#[cfg(test)]
mod panics {
    use lunarlight_log::Line;
    use lunarlight_moth::App;
    use lunarlight_moth_tokio::Server;
    use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
    use tokio::net::{TcpListener, TcpStream};
    use tokio::sync::{mpsc, oneshot};

    // Two requests on one connection: one whose handler panics, and one
    // after it.
    #[tokio::test]
    async fn a_handler_that_panics_is_answered_and_its_connection_goes_on() {
        async fn panicking() -> &'static str {
            tokio::task::yield_now().await;
            panic!("no row for password=hunter2")
        }
        let app = App::new(())
            .get("/panicking", panicking)
            .unwrap()
            .get("/hello", || async { "hello" })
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
            let asked = concat!(
                "GET /panicking HTTP/1.1\r\nhost: localhost\r\n\r\n",
                "GET /hello HTTP/1.1\r\nhost: localhost\r\nconnection: close\r\n\r\n"
            );
            client.write_all(asked.as_bytes()).await.unwrap();
            let mut answered = String::new();
            client.read_to_string(&mut answered).await.unwrap();
            stop.send(()).unwrap();
            answered
        };
        let (ended, answered) = tokio::join!(serving, asking);
        ended.unwrap();
        assert!(answered.starts_with("HTTP/1.1 500 "), "{answered}");
        assert!(answered.contains(r#""kind":"panicked""#), "{answered}");
        assert!(answered.contains("HTTP/1.1 200 OK"), "{answered}");
        assert!(answered.ends_with("hello"), "{answered}");
        let mut lines = Vec::new();
        while let Ok(line) = said.try_recv() {
            lines.push(line);
        }
        let panicked: Vec<&String> = lines
            .iter()
            .filter(|line| line.starts_with("error a panic at "))
            .collect();
        assert_eq!(panicked.len(), 1, "{lines:?}");
        for text in lines.iter().chain([&answered]) {
            assert!(!text.contains("hunter2"), "{text}");
        }
    }
}
