//! The suites of every connection adapter, as a module for a Worker, which
//! `workerd.rs` runs inside workerd against the other end `workerd.mjs`
//! keeps on this machine.
//!
//! The other end is a server for each case, on a port of its own. A case
//! tells its server the script as it begins, over `fetch`, and is answered
//! once the server kept it or heard anything else: a fetch starts as it is
//! called, so the server has the script before the case connects.

#[cfg(all(target_family = "wasm", target_os = "unknown"))]
mod worker {
    use std::fmt::Write as _;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use js_sys::{Function, Object, Promise, Reflect};
    use lunarlight_egress::{Egress, NoResolver, Policy, Unkept};
    use lunarlight_egress_workers::{Workers, client};
    use lunarlight_secret::{Secret, SecretText};
    use lunarlight_socket::{Boxed, Dial, Dialer as _, Handshake, Received, Stream as _};
    use lunarlight_testkit::conformance::{
        Acts, Failure, Said, SocketPeer, StreamPeer, stream_conformance, websocket_conformance,
    };
    use send_wrapper::SendWrapper;
    use wasm_bindgen::prelude::*;
    use wasm_bindgen_futures::JsFuture;

    /// The host every case is served on: a name, which the platform looks
    /// up as it looks every name up, and which leads to this machine.
    const HOST: &str = "localhost";

    /// The one case of the WebSocket suite a Worker cannot keep: the
    /// platform answers a ping itself and shows neither it nor the pong.
    const UNSEEN: &str = "a ping is heard and answered";

    /// The one case of the stream suite a Worker cannot keep: the platform
    /// agrees TLS at the first read or write over it, so `start_tls` is
    /// answered before a handshake that fails has failed. What a Worker
    /// keeps of it instead, `tls_that_fails_fails_what_waits_on_it` holds.
    const LATE: &str = "tls that fails to begin secures nothing";

    #[wasm_bindgen]
    extern "C" {
        #[wasm_bindgen(js_name = fetch)]
        fn ask(url: &str, with: &JsValue) -> Promise;

        type Answer;

        #[wasm_bindgen(method)]
        fn text(this: &Answer) -> Promise;
    }

    /// A server of the other end: its port, and a dial to it of each kind.
    struct Server {
        port: u16,
        plain: Dial,
        tls: Dial,
    }

    /// The other end of every case.
    struct Peer {
        workers: Egress<Workers, NoResolver>,
        control: String,
        servers: Vec<Server>,
        spare: Dial,
        next: AtomicUsize,
    }

    impl Peer {
        /// The next server, told `script`, and what it says once it kept the
        /// script: nothing where it did, or what it heard instead.
        fn next(&self, script: String) -> (Option<&Server>, Boxed<'static, Result<(), Failure>>) {
            let at = self.next.fetch_add(1, Ordering::Relaxed);
            let Some(server) = self.servers.get(at) else {
                let none = Err(Failure::new("the other end has no server left"));
                return (None, Box::pin(std::future::ready(none)));
            };
            let url = format!("{}/{}", self.control, server.port);
            let told = told(&url, script);
            (Some(server), Box::pin(SendWrapper::new(told)))
        }
    }

    /// What the server at `url` says once it kept `script`. The script is
    /// on its way as this is called.
    fn told(url: &str, script: String) -> impl Future<Output = Result<(), Failure>> + 'static {
        let with = Object::new();
        let set = Reflect::set(&with, &"method".into(), &"POST".into())
            .and_then(|_| Reflect::set(&with, &"body".into(), &script.into()));
        let asked = set.map(|_| JsFuture::from(ask(url, &with)));
        async move {
            let unasked = |_| Failure::new("the other end could not be told its script");
            let answer: Answer = asked
                .map_err(unasked)?
                .await
                .map_err(unasked)?
                .unchecked_into();
            let said = JsFuture::from(answer.text()).await.map_err(unasked)?;
            match said.as_string().unwrap_or_default().as_str() {
                "" => Ok(()),
                heard => Err(Failure::new(heard)),
            }
        }
    }

    /// `bytes` as a JSON array of numbers.
    fn numbers(bytes: &[u8]) -> String {
        let mut written = String::from("[");
        for (at, byte) in bytes.iter().enumerate() {
            let comma = if at == 0 { "" } else { "," };
            let _ = write!(written, "{comma}{byte}");
        }
        written.push(']');
        written
    }

    /// `script` as the other end reads a stream's.
    fn stream_script(script: &[Said], tls: bool) -> String {
        let steps: Vec<String> = script
            .iter()
            .map(|said| match said {
                Said::Sends(bytes) => format!("[\"sends\",{}]", numbers(bytes)),
                Said::Hears(bytes) => format!("[\"hears\",{}]", numbers(bytes)),
                Said::Tls => "[\"tls\"]".to_owned(),
                Said::Pauses => "[\"pauses\"]".to_owned(),
                Said::Closes => "[\"closes\"]".to_owned(),
            })
            .collect();
        format!(
            "{{\"kind\":\"stream\",\"tls\":{tls},\"script\":[{}]}}",
            steps.join(",")
        )
    }

    /// `received` as the other end reads a message, a ping's answer or a
    /// close.
    fn message(received: &Received) -> String {
        match received {
            Received::Text(text) => format!("\"text\",{}", numbers(text.as_bytes())),
            Received::Binary(bytes) => format!("\"binary\",{}", numbers(bytes)),
            Received::Heard => "\"heard\"".to_owned(),
            Received::Closed(Some(code)) => format!("\"closed\",{code}"),
            Received::Closed(None) => "\"closed\",null".to_owned(),
            _ => "\"unknown\"".to_owned(),
        }
    }

    /// `script` as the other end reads a WebSocket's.
    fn socket_script(script: &[Acts]) -> String {
        let steps: Vec<String> = script
            .iter()
            .map(|acts| match acts {
                Acts::Answers(status) => format!("[\"answers\",{status}]"),
                Acts::Checks(name, value) => format!(
                    "[\"checks\",{},{}]",
                    numbers(name.as_bytes()),
                    numbers(value.as_bytes())
                ),
                Acts::Sends(received) => format!("[\"sends\",{}]", message(received)),
                Acts::Pings => "[\"pings\"]".to_owned(),
                Acts::Hears(received) => format!("[\"hears\",{}]", message(received)),
                Acts::Pauses => "[\"pauses\"]".to_owned(),
                Acts::Closes(code) => format!("[\"closes\",{code}]"),
            })
            .collect();
        format!("{{\"kind\":\"socket\",\"script\":[{}]}}", steps.join(","))
    }

    impl StreamPeer for Peer {
        type Dialer = Egress<Workers, NoResolver>;

        fn dialer(&self) -> &Self::Dialer {
            &self.workers
        }

        fn serve(
            &self,
            script: Vec<Said>,
            tls: bool,
        ) -> (Dial, Boxed<'static, Result<(), Failure>>) {
            let (server, told) = self.next(stream_script(&script, tls));
            let dial = server.map_or(
                &self.spare,
                |server| if tls { &server.tls } else { &server.plain },
            );
            (dial.clone(), told)
        }
    }

    impl SocketPeer for Peer {
        type Sockets = Egress<Workers, NoResolver>;

        fn sockets(&self) -> &Self::Sockets {
            &self.workers
        }

        fn serve(&self, script: Vec<Acts>) -> (Handshake, Boxed<'static, Result<(), Failure>>) {
            let (server, told) = self.next(socket_script(&script));
            let port = server.map_or(self.spare.port(), |server| server.port);
            (Handshake::new(format!("wss://{HOST}:{port}/")), told)
        }
    }

    /// A server that answers TLS with text: whatever `start_tls` answers,
    /// a secret written after it fails, as the handshake it waits on
    /// failed, and nothing more is read. Nothing goes out but over TLS.
    async fn tls_that_fails_fails_what_waits_on_it(peer: &Peer) -> Result<(), Failure> {
        let script = vec![
            Said::Sends(b"ready\r\n".to_vec()),
            Said::Pauses,
            Said::Sends(b"this is no TLS\r\n".to_vec()),
            Said::Closes,
        ];
        let (dial, served) = StreamPeer::serve(peer, script, false);
        let mut stream = peer.workers.dial(dial).await?;
        let mut buffer = [0u8; 16];
        let mut greeted = 0;
        while greeted < b"ready\r\n".len() {
            let read = stream.read(&mut buffer).await?;
            if read == 0 {
                return Err(Failure::new("the server's greeting was cut short"));
            }
            greeted = greeted.saturating_add(read);
        }
        let _ = stream.start_tls().await;
        let secret = SecretText::secret(Secret::new("hunter2")).then("\r\n");
        if stream.write(secret).await.is_ok() {
            return Err(Failure::new(
                "a secret was written over a connection whose TLS failed",
            ));
        }
        if matches!(stream.read(&mut buffer).await, Ok(read) if read > 0) {
            return Err(Failure::new("a connection whose TLS failed read on"));
        }
        stream.close().await;
        // The server heard the client's hello where it scripted nothing:
        // what it says is no part of this case.
        drop(served);
        Ok(())
    }

    /// What a Worker's client refuses to be made for, and what it refuses to
    /// connect to, a line for each that is not as it should be.
    async fn refusals(connect: &Function, port: u16, failures: &mut Vec<String>) {
        if client(Policy::STANDARD, connect.clone()).err() != Some(Unkept::Names) {
            failures.push("a policy that checks names was taken".to_owned());
        }
        let Ok(unchecked) = client(Policy::STANDARD.names_unchecked(), connect.clone()) else {
            failures.push("a policy that leaves names unchecked was refused".to_owned());
            return;
        };
        let Ok(inward) = Dial::plain("127.0.0.1", port) else {
            return;
        };
        if unchecked.dial(inward).await.is_ok() {
            failures.push("an internal address was connected to".to_owned());
        }
        let Ok(internal) = client(Policy::STANDARD.internal_allowed(), connect.clone()) else {
            failures.push("a policy that allows internal addresses was refused".to_owned());
            return;
        };
        let Ok(mut held) = Dial::plain(HOST, port) else {
            return;
        };
        held.addresses = Some(vec![[127, 0, 0, 1].into()]);
        match internal.dial(held).await {
            Ok(_) => failures.push("a dial held to addresses was made".to_owned()),
            Err(error) if !error.to_string().contains("held to addresses") => {
                failures.push(format!("a dial held to addresses was refused as {error}"));
            }
            Err(_) => {}
        }
    }

    /// Runs the suites against the servers at `ports`, told their scripts
    /// at `control`, with `connect`, and answers what failed.
    #[wasm_bindgen]
    pub async fn conformance(control: String, ports: String, connect: Function) -> String {
        let mut servers = Vec::new();
        for port in ports.split(',').filter_map(|port| port.parse::<u16>().ok()) {
            let (Ok(plain), Ok(tls)) = (Dial::plain(HOST, port), Dial::tls(HOST, port)) else {
                return format!("no dial is made to port {port}");
            };
            servers.push(Server { port, plain, tls });
        }
        let Some(spare) = servers.last().map(|server| server.plain.clone()) else {
            return "the other end has no servers".to_owned();
        };
        let workers = match client(Policy::STANDARD.internal_allowed(), connect.clone()) {
            Ok(workers) => workers,
            Err(unkept) => return unkept.to_string(),
        };
        let mut failures = Vec::new();
        refusals(&connect, spare.port(), &mut failures).await;
        let peer = Peer {
            workers,
            control,
            servers,
            spare,
            next: AtomicUsize::new(0),
        };
        if let Err(failed) = stream_conformance().run(&peer).await
            && !failed.cases().eq([LATE])
        {
            failures.push(failed.to_string());
        }
        if let Err(failed) = tls_that_fails_fails_what_waits_on_it(&peer).await {
            failures.push(format!("{LATE}, as a Worker keeps it: {failed}"));
        }
        if let Err(failed) = websocket_conformance().run(&peer).await
            && !failed.cases().eq([UNSEEN])
        {
            failures.push(failed.to_string());
        }
        if failures.is_empty() {
            "it conforms".to_owned()
        } else {
            failures.join("\n")
        }
    }
}
