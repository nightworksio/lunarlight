//! Connections a native process holds open past their answers, served for
//! real on a listener of this machine: a stream of server-sent events and
//! a WebSocket, each guarded as any request, each let go of as the process
//! stops.

#[cfg(test)]
mod held {
    use std::future::Future;
    use std::net::SocketAddr;
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    use lunarlight_http::{HostName, Listening};
    use lunarlight_moth::{App, EventStream, Held, Publisher, Upgrade};
    use lunarlight_moth_tokio::{Backend, Config, Host, HostError};
    use lunarlight_secret::SecretText;
    use lunarlight_socket::frame::{Arrived, Frames, Opcode, frame};
    use lunarlight_socket::{Received, WebSocket as _};
    use lunarlight_sse::Frame;
    use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
    use tokio::net::TcpListener;
    use tokio::net::TcpStream;
    use tokio::sync::oneshot;
    use tokio::time::timeout;

    /// The longest a test waits for an answer before it fails, rather than
    /// waiting for ever on a server that never answers.
    const PATIENCE: Duration = Duration::from_secs(10);

    /// The publishers of the streams the application answered with.
    type Kept = Arc<Mutex<Vec<Publisher>>>;

    /// An application listening as `notes.example`, whose `/events`
    /// streams what is published to the publishers it keeps in `kept`, and
    /// whose `/socket` echoes each text it is sent.
    fn application(kept: &Kept) -> App<(), Held> {
        let kept = Arc::clone(kept);
        let listening = Listening::here(80).named(HostName::new("notes.example").unwrap());
        App::new(())
            .listening(listening)
            .events("/events", move |stream: EventStream| {
                let (publisher, events) = stream.channel(4);
                kept.lock().unwrap().push(publisher);
                async move { events.heartbeat(Duration::from_secs(1)) }
            })
            .unwrap()
            .socket("/socket", |upgrade: Upgrade| async move {
                upgrade.on(|mut socket| async move {
                    while let Ok(Received::Text(text)) = socket.receive().await {
                        if socket.send(SecretText::plain(text)).await.is_err() {
                            return;
                        }
                    }
                })
            })
            .unwrap()
    }

    /// Serves `app` while `client` asks it, on a listener of this machine,
    /// and stops it once the client says so through the sender it is
    /// handed, or lets it go: what the client answered, and what serving
    /// came to.
    async fn served<F, Fut, T>(app: App<(), Held>, client: F) -> (T, Result<(), HostError>)
    where
        F: FnOnce(SocketAddr, oneshot::Sender<()>) -> Fut,
        Fut: Future<Output = T>,
    {
        let mut config = Config::new(Backend::Memory);
        config.grace = Duration::from_secs(5);
        let host = Host::open(config).await.unwrap().notes(|_| {});
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let (stop, stopped) = oneshot::channel::<()>();
        let serving = host.serve_on(app, listener, async {
            stopped.await.ok();
        });
        let asking = async {
            let (told, told_to) = oneshot::channel();
            let stopping = async {
                told_to.await.ok();
                stop.send(()).ok();
            };
            let (answered, ()) = tokio::join!(timeout(PATIENCE, client(address, told)), stopping);
            answered.unwrap()
        };
        let (served, answered) = tokio::join!(serving, asking);
        (answered, served)
    }

    /// A connection to `address` on which `head` was sent.
    async fn sent(address: SocketAddr, head: &str) -> TcpStream {
        let mut stream = TcpStream::connect(address).await.unwrap();
        stream.write_all(head.as_bytes()).await.unwrap();
        stream
    }

    /// What `stream` sent until `ends` ends it, or the stream closed.
    async fn read_until(stream: &mut TcpStream, ends: &str) -> String {
        let mut read = Vec::new();
        let mut buffer = [0; 1024];
        while !String::from_utf8_lossy(&read).contains(ends) {
            let count = stream.read(&mut buffer).await.unwrap();
            if count == 0 {
                break;
            }
            read.extend_from_slice(buffer.get(..count).unwrap());
        }
        String::from_utf8_lossy(&read).into_owned()
    }

    /// A WebSocket's handshake for `/socket`, with `more` headers.
    fn handshake(more: &str) -> String {
        format!(
            "GET /socket HTTP/1.1\r\nHost: notes.example\r\nUpgrade: websocket\r\n\
             Connection: Upgrade\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\n\
             Sec-WebSocket-Version: 13\r\n{more}\r\n"
        )
    }

    /// The client's side of a socket the server upgraded `stream` to.
    struct Client {
        stream: TcpStream,
        frames: Frames,
    }

    impl Client {
        async fn send(&mut self, opcode: Opcode, payload: &[u8]) {
            let framed = frame(opcode, payload, [3, 1, 4, 1]).unwrap();
            self.stream.write_all(&framed).await.unwrap();
        }

        async fn next(&mut self) -> Option<Arrived> {
            loop {
                if let Some(arrived) = self.frames.arrived() {
                    return Some(arrived.unwrap());
                }
                let read = self.stream.read(self.frames.space()).await.unwrap();
                if read == 0 {
                    return None;
                }
                self.frames.filled(read);
            }
        }
    }

    /// The socket the server upgraded a connection to `address` to, once
    /// it answered the handshake with `101` and the key's accept.
    async fn upgraded(address: SocketAddr) -> Client {
        let mut stream = sent(address, &handshake("")).await;
        // The head is read byte by byte, so nothing of the socket's first
        // frame is taken with it.
        let mut head = Vec::new();
        while !head.ends_with(b"\r\n\r\n") {
            head.push(stream.read_u8().await.unwrap());
        }
        let head = String::from_utf8(head).unwrap().to_ascii_lowercase();
        assert!(head.starts_with("http/1.1 101"), "{head}");
        assert!(head.contains("sec-websocket-accept: s3pplmbitxaq9kygzzhzrbk+xoo="));
        Client {
            stream,
            frames: Frames::new(1 << 20),
        }
    }

    #[tokio::test]
    async fn a_stream_of_events_is_written_as_they_are_published_with_a_heartbeat() {
        let kept = Kept::default();
        let publishing = Arc::clone(&kept);
        let (read, served) = served(application(&kept), |address, done| async move {
            let mut stream = sent(
                address,
                "GET /events HTTP/1.1\r\nHost: notes.example\r\nLast-Event-ID: 4\r\n\r\n",
            )
            .await;
            let head = read_until(&mut stream, "\r\n\r\n").await;
            let publisher = publishing.lock().unwrap().pop().unwrap();
            publisher
                .send(&Frame::message("one").id("5").unwrap())
                .await
                .unwrap();
            let one = read_until(&mut stream, "data: one\n\n").await;
            let quiet = read_until(&mut stream, ":\n\n").await;
            drop(publisher);
            let rest = read_until(&mut stream, "0\r\n\r\n").await;
            done.send(()).ok();
            (head, one, quiet, rest)
        })
        .await;
        served.unwrap();
        let (head, one, quiet, rest) = read;
        let head = head.to_ascii_lowercase();
        assert!(head.starts_with("http/1.1 200"), "{head}");
        assert!(head.contains("content-type: text/event-stream"), "{head}");
        assert!(head.contains("cache-control: no-store"), "{head}");
        assert!(head.contains("transfer-encoding: chunked"), "{head}");
        assert!(one.contains("id: 5\ndata: one\n\n"), "{one}");
        assert!(quiet.contains(":\n\n"), "{quiet}");
        assert!(
            rest.ends_with("0\r\n\r\n"),
            "the stream ends once its publisher goes: {rest}"
        );
    }

    #[tokio::test]
    async fn a_stream_ends_as_the_process_stops() {
        let kept = Kept::default();
        let (rest, served) = served(application(&kept), |address, done| async move {
            let mut stream = sent(
                address,
                "GET /events HTTP/1.1\r\nHost: notes.example\r\n\r\n",
            )
            .await;
            read_until(&mut stream, "\r\n\r\n").await;
            // The process is told to stop while the stream is open.
            done.send(()).ok();
            read_until(&mut stream, "0\r\n\r\n").await
        })
        .await;
        served.unwrap();
        assert!(rest.ends_with("0\r\n\r\n"), "{rest}");
        assert!(kept.lock().unwrap()[0].is_gone());
    }

    #[tokio::test]
    async fn a_websocket_is_upgraded_to_and_echoes_what_it_is_sent() {
        let kept = Kept::default();
        let (echoed, served) = served(application(&kept), |address, done| async move {
            let mut client = upgraded(address).await;
            client.send(Opcode::Text, b"hello").await;
            let echoed = client.next().await;
            client.send(Opcode::Close, &1000_u16.to_be_bytes()).await;
            let closed = client.next().await;
            let ended = client.next().await;
            done.send(()).ok();
            (echoed, closed, ended)
        })
        .await;
        served.unwrap();
        assert_eq!(
            echoed,
            (
                Some(Arrived::Text("hello".to_owned())),
                Some(Arrived::Close(Some(1000))),
                None
            )
        );
    }

    #[tokio::test]
    async fn a_websocket_opened_from_a_page_of_another_site_is_refused_before_its_handler() {
        let kept = Kept::default();
        let (answer, served) = served(application(&kept), |address, done| async move {
            let mut stream = sent(address, &handshake("Origin: https://evil.example\r\n")).await;
            let answer = read_until(&mut stream, "\r\n\r\n").await;
            done.send(()).ok();
            answer
        })
        .await;
        served.unwrap();
        assert!(answer.starts_with("HTTP/1.1 403"), "{answer}");
        assert!(!answer.to_ascii_lowercase().contains("sec-websocket-accept"));
    }

    #[tokio::test]
    async fn a_websocket_is_closed_with_1001_as_the_process_stops() {
        let kept = Kept::default();
        let (closed, served) = served(application(&kept), |address, done| async move {
            let mut client = upgraded(address).await;
            client.send(Opcode::Text, b"one").await;
            let echoed = client.next().await;
            done.send(()).ok();
            let closed = client.next().await;
            client.send(Opcode::Close, &1001_u16.to_be_bytes()).await;
            (echoed, closed, client.next().await)
        })
        .await;
        served.unwrap();
        assert_eq!(
            closed,
            (
                Some(Arrived::Text("one".to_owned())),
                Some(Arrived::Close(Some(1001))),
                None
            )
        );
    }
}
