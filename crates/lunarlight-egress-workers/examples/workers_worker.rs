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

    use js_sys::{Error, Function, Object, Promise, Reflect};
    use lunarlight_egress::{Egress, HostedError, NoResolver, Outward, Policy};
    use lunarlight_egress_workers::{Workers, client};
    use lunarlight_port::Boxed;
    use lunarlight_port::poll_once;
    use lunarlight_socket::{
        Dial, Dialer as _, Handshake, Received, Stream as _, WebSocket as _, WebSockets as _,
    };
    use lunarlight_testkit::conformance::{
        Acts, Failure, Said, SocketPeer, StreamPeer, stream_conformance, websocket_conformance,
    };
    use lunarlight_testkit::hosted::{self, Timers};
    use send_wrapper::SendWrapper;
    use wasm_bindgen::prelude::*;
    use wasm_bindgen_futures::JsFuture;

    /// The host every case is served on: a name, which the platform looks
    /// up as it looks every name up, and which leads to this machine.
    const HOST: &str = "localhost";

    /// The one case of the WebSocket suite a Worker cannot keep: the
    /// platform answers a ping itself and shows neither it nor the pong.
    const UNSEEN: &str = "a ping is heard and answered";

    /// Why TLS does not begin where bytes came that were not read.
    const AHEAD: &str = "more was received than was read before TLS began";

    /// The script of a server that hears nothing until the stream ends.
    const ENDS: &str = r#"{"kind":"stream","tls":false,"script":[["ends"]]}"#;

    /// The WebSocket the harness's `fetch` throws for, quoting its URL.
    const QUOTED: &str = "wss://localhost/quoted?token=s%33cret";

    /// How long a case waits, once its server sent its last bytes and is
    /// done, for them to reach the Worker: a second, ten times the pause
    /// a server takes, so that a busy machine still has them there.
    const ARRIVED: i32 = 1_000;

    #[wasm_bindgen]
    extern "C" {
        #[wasm_bindgen(js_name = fetch)]
        fn ask(url: &str, with: &JsValue) -> Promise;

        type Answer;

        #[wasm_bindgen(method)]
        fn text(this: &Answer) -> Promise;

        #[wasm_bindgen(js_name = setTimeout)]
        fn later(then: &Function, milliseconds: i32);
    }

    /// Waits `milliseconds`.
    async fn sleep(milliseconds: i32) {
        let waited = Promise::new(&mut |done, _| later(&done, milliseconds));
        let _ = JsFuture::from(waited).await;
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

    /// What a Worker's client refuses to be made for, and what it refuses to
    /// connect to, a line for each that is not as it should be.
    async fn refusals(connect: &Function, port: u16, failures: &mut Vec<String>) {
        if client(Policy::STANDARD, connect.clone()).err() != Some(HostedError::Names) {
            failures.push("a policy that checks names was taken".to_owned());
        }
        let Ok(unchecked) = client(
            Policy::STANDARD.outward(Outward::NamesUnchecked),
            connect.clone(),
        ) else {
            failures.push("a policy that leaves names unchecked was refused".to_owned());
            return;
        };
        let Ok(inward) = Dial::plain("127.0.0.1", port) else {
            return;
        };
        if unchecked.dial(inward).await.is_ok() {
            failures.push("an internal address was connected to".to_owned());
        }
        let Ok(internal) = client(
            Policy::STANDARD.outward(Outward::InternalAllowed),
            connect.clone(),
        ) else {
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

    /// What a dial says where the platform throws as it is asked to
    /// connect: the platform's own words, or the adapter's where it has
    /// none. A line for each that is not as it should be.
    async fn thrown(port: u16, failures: &mut Vec<String>) {
        let unsaid = "it may not be connected to";
        for (thrown, expected) in [
            (
                Error::new("the platform's words").into(),
                "the platform's words",
            ),
            (Error::new("").into(), unsaid),
            (JsValue::UNDEFINED, unsaid),
        ] {
            let throws = Closure::<dyn Fn() -> Result<JsValue, JsValue>>::new(move || {
                Err::<JsValue, JsValue>(JsValue::clone(&thrown))
            });
            let connect = throws.as_ref().unchecked_ref::<Function>().clone();
            let policy = Policy::STANDARD.outward(Outward::InternalAllowed);
            let (Ok(workers), Ok(dial)) = (client(policy, connect), Dial::plain(HOST, port)) else {
                failures.push("no client is made of a `connect` that throws".to_owned());
                continue;
            };
            match workers.dial(dial).await {
                Err(error) if error.reason() == expected => {}
                Err(error) => failures.push(format!(
                    "a `connect` that threw {expected:?} said {:?}",
                    error.reason()
                )),
                Ok(_) => failures.push("a `connect` that throws connected".to_owned()),
            }
        }
    }

    /// What a WebSocket says where the platform's words quote the URL it
    /// was asked for, as the harness's `fetch` of [`QUOTED`] does: the
    /// words, without the URL, which may hold a secret. A line where it
    /// says anything else.
    async fn quoted(workers: &Egress<Workers, NoResolver>, failures: &mut Vec<String>) {
        match workers.open(Handshake::new(QUOTED.to_owned())).await {
            Err(error) if error.reason() == "no way to the URL" => {}
            Err(error) => failures.push(format!(
                "a WebSocket whose URL the platform quoted said {:?}",
                error.reason()
            )),
            Ok(_) => failures.push("a WebSocket opened where the platform threw".to_owned()),
        }
    }

    /// What a Worker's stream and socket say where the suites ask nothing:
    /// a stream read after it closed, a stream whose other side closed
    /// while a read given up on waited, as TLS is asked for, and a
    /// WebSocket whose server never answers its handshake. A line for each
    /// that is not as it should be.
    async fn worded(peer: &Peer, failures: &mut Vec<String>) {
        let (dial, served) = StreamPeer::serve(peer, vec![Said::Pauses], false);
        match peer.workers.dial(dial).await {
            Ok(mut stream) => {
                stream.close().await;
                let mut buffer = [0; 8];
                match stream.read(&mut buffer).await {
                    Err(error) if error.reason() == "it is closed" => {}
                    read => failures.push(format!("a closed stream read {read:?}")),
                }
            }
            Err(error) => failures.push(format!("a stream was not dialled: {error}")),
        }
        drop(served.await);

        let (dial, served) = StreamPeer::serve(peer, vec![Said::Pauses, Said::Closes], false);
        match peer.workers.dial(dial).await {
            Ok(mut stream) => {
                let mut buffer = [0; 8];
                let early = poll_once(stream.read(&mut buffer));
                drop(served.await);
                sleep(100).await;
                match (early.is_pending(), stream.start_tls().await) {
                    (false, _) => {
                        failures.push("a read answered before the stream closed".to_owned())
                    }
                    (true, Err(error)) if error.reason() == "it was closed before TLS began" => {}
                    (true, began) => failures.push(format!(
                        "TLS was asked for over a stream closed while a read waited: {began:?}"
                    )),
                }
                stream.close().await;
            }
            Err(error) => failures.push(format!("a stream was not dialled: {error}")),
        }

        let (server, served) = peer.next(stream_script(&[Said::Closes], false));
        if let Some(server) = server {
            let url = format!("wss://{HOST}:{}/", server.port);
            match peer.workers.open(Handshake::new(url.clone())).await {
                Ok(_) => failures.push("a WebSocket opened with no handshake answered".to_owned()),
                Err(error) if error.reason().is_empty() || error.reason().contains(&url) => {
                    failures.push(format!(
                        "a WebSocket that broke off said {:?}",
                        error.reason()
                    ));
                }
                Err(_) => {}
            }
        }
        drop(served.await);
    }

    /// What a stream reads where the socket hands out a chunk of nothing
    /// before each chunk of bytes, as `chunky`'s does: a stream of the
    /// Streams standard may, and `connect` is the caller's to hand over.
    /// The bytes that came are read, and not an end. A line where they are
    /// not.
    async fn nothing_first(peer: &Peer, chunky: Function, failures: &mut Vec<String>) {
        let policy = Policy::STANDARD.outward(Outward::InternalAllowed);
        let workers = match client(policy, chunky) {
            Ok(workers) => workers,
            Err(unkept) => return failures.push(unkept.to_string()),
        };
        let (dial, served) = StreamPeer::serve(peer, vec![Said::Sends(b"hi".to_vec())], false);
        match workers.dial(dial).await {
            Ok(mut stream) => {
                let mut buffer = [0; 8];
                match stream.read(&mut buffer).await {
                    Ok(2) if buffer.starts_with(b"hi") => {}
                    read => failures.push(format!("a chunk of nothing first read {read:?}")),
                }
                stream.close().await;
            }
            Err(error) => failures.push(format!("a stream was not dialled: {error}")),
        }
        drop(served.await);
    }

    /// What a stream does where the suites ask nothing of it: a dial that
    /// leaves no timer behind, a chunk read in parts, bytes that came
    /// while a read waited held as TLS is asked for, a chunk of nothing
    /// that is not, and a stream dropped open that is closed. A line for
    /// each that is not as it should be.
    async fn streamed(
        peer: &Peer,
        chunky: Function,
        timers: &Function,
        failures: &mut Vec<String>,
    ) {
        let count = || timers.call0(&JsValue::UNDEFINED).ok()?.as_string();
        let before = Timers::counted(count);
        let (dial, served) = StreamPeer::serve(peer, vec![Said::Pauses], false);
        match peer.workers.dial(dial).await {
            Ok(mut stream) => stream.close().await,
            Err(error) => failures.push(format!("a stream was not dialled: {error}")),
        }
        drop(served.await);
        failures.extend(Timers::left("a dial", before, Timers::counted(count)));

        let script = vec![Said::Sends(b"hello".to_vec()), Said::Pauses, Said::Closes];
        let (dial, served) = StreamPeer::serve(peer, script, false);
        match peer.workers.dial(dial).await {
            Ok(mut stream) => {
                let mut part = [0; 2];
                let mut rest = [0; 8];
                let first = stream.read(&mut part).await;
                let second = stream.read(&mut rest).await;
                match (first, second) {
                    (Ok(2), Ok(3)) if part == *b"he" && rest.starts_with(b"llo") => {}
                    read => failures.push(format!("a chunk read in parts read {read:?}")),
                }
                stream.close().await;
            }
            Err(error) => failures.push(format!("a stream was not dialled: {error}")),
        }
        drop(served.await);

        let script = vec![Said::Pauses, Said::Sends(b"x".to_vec())];
        let (dial, served) = StreamPeer::serve(peer, script, false);
        match peer.workers.dial(dial).await {
            Ok(mut stream) => {
                let mut buffer = [0; 8];
                let early = poll_once(stream.read(&mut buffer));
                drop(served.await);
                sleep(ARRIVED).await;
                match (early.is_pending(), stream.start_tls().await) {
                    (true, Err(error)) if error.reason() == AHEAD => {}
                    (pending, began) => failures.push(format!(
                        "TLS was asked for over bytes a waiting read brought, the read waiting {pending}: {began:?}"
                    )),
                }
                stream.close().await;
            }
            Err(error) => failures.push(format!("a stream was not dialled: {error}")),
        }

        let policy = Policy::STANDARD.outward(Outward::InternalAllowed);
        match client(policy, chunky) {
            Ok(workers) => {
                // The chunk of nothing comes first, and is all the waiting
                // read brings, so TLS is not refused for bytes held: it is
                // begun over the socket `chunky` wraps, and as the server
                // speaks no TLS, it never begins, and the connection's time
                // runs out.
                let script = vec![Said::Pauses, Said::Sends(b"x".to_vec())];
                let (dial, served) = StreamPeer::serve(peer, script, false);
                match workers.dial(dial).await {
                    Ok(mut stream) => {
                        let mut buffer = [0; 8];
                        let early = poll_once(stream.read(&mut buffer));
                        drop(served.await);
                        sleep(ARRIVED).await;
                        match (early.is_pending(), stream.start_tls().await) {
                            (true, Err(error)) if error.reason() == "TLS did not begin in time" => {}
                            (pending, began) => failures.push(format!(
                                "TLS was asked for over a chunk of nothing a waiting read brought, the read waiting {pending}: {began:?}"
                            )),
                        }
                        stream.close().await;
                    }
                    Err(error) => failures.push(format!("a stream was not dialled: {error}")),
                }
            }
            Err(unkept) => failures.push(unkept.to_string()),
        }

        let (server, served) = peer.next(ENDS.to_owned());
        if let Some(server) = server {
            match peer.workers.dial(server.plain.clone()).await {
                Ok(stream) => drop(stream),
                Err(error) => failures.push(format!("a stream was not dialled: {error}")),
            }
        }
        if let Err(failed) = served.await {
            failures.push(format!("a stream dropped open was not closed: {failed}"));
        }
    }

    /// What a WebSocket does where the suites ask nothing of it: one that
    /// offers a sub-protocol says so, one closed sends nothing more, and
    /// one dropped open goes away. A line for each that is not as it
    /// should be.
    async fn socketed(peer: &Peer, failures: &mut Vec<String>) {
        let protocol = "sec-websocket-protocol".to_owned();
        let script = [
            Acts::Checks(protocol, "chat".to_owned()),
            Acts::Hears(Received::Closed(Some(1000))),
        ];
        let (server, served) = peer.next(socket_script(&script));
        if let Some(server) = server {
            let url = format!("wss://{HOST}:{}/", server.port);
            match peer
                .workers
                .open(Handshake::new(url).protocol("chat"))
                .await
            {
                Ok(mut socket) => {
                    socket.close(1000).await;
                    match socket.ping().await {
                        Err(error) if error.reason() == "it is closed" => {}
                        pinged => failures.push(format!("a closed WebSocket pinged {pinged:?}")),
                    }
                }
                Err(error) => failures.push(format!("a sub-protocol was not offered: {error}")),
            }
        }
        if let Err(failed) = served.await {
            failures.push(format!("a WebSocket that offered a sub-protocol: {failed}"));
        }

        let script = [Acts::Hears(Received::Closed(Some(1001)))];
        let (server, served) = peer.next(socket_script(&script));
        if let Some(server) = server {
            let url = format!("wss://{HOST}:{}/", server.port);
            match peer.workers.open(Handshake::new(url)).await {
                Ok(socket) => drop(socket),
                Err(error) => failures.push(format!("a WebSocket was not opened: {error}")),
            }
        }
        if let Err(failed) = served.await {
            failures.push(format!(
                "a WebSocket dropped open did not go away: {failed}"
            ));
        }

        // The connections show how long one may take to open, and the
        // client around them shows its policy, as it shows any.
        let shown = format!("{:?}", peer.workers);
        let policy = Policy::STANDARD.outward(Outward::InternalAllowed);
        let expected = format!(
            "Egress {{ client: Workers {{ connect: Timeout(10s), .. }}, resolver: NoResolver, policy: {policy:?} }}"
        );
        if shown != expected {
            failures.push(format!("a Worker's connections are shown as {shown}"));
        }
    }

    /// Runs the suites against the servers at `ports`, told their scripts
    /// at `control`, with `connect`, and with `chunky`, a `connect` whose
    /// sockets hand out a chunk of nothing before each chunk, and answers
    /// what failed. `timers` counts the timers the Worker set that wait.
    #[wasm_bindgen]
    pub async fn conformance(
        control: String,
        ports: String,
        connect: Function,
        chunky: Function,
        timers: Function,
    ) -> String {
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
        let workers = match client(
            Policy::STANDARD.outward(Outward::InternalAllowed),
            connect.clone(),
        ) {
            Ok(workers) => workers,
            Err(unkept) => return unkept.to_string(),
        };
        let mut failures = Vec::new();
        refusals(&connect, spare.port(), &mut failures).await;
        thrown(spare.port(), &mut failures).await;
        quoted(&workers, &mut failures).await;
        let peer = Peer {
            workers,
            control,
            servers,
            spare,
            next: AtomicUsize::new(0),
        };
        if let Err(failed) = stream_conformance().run(&peer).await {
            failures.push(failed.to_string());
        }
        if let Err(failed) = websocket_conformance().run(&peer).await
            && !failed.cases().eq([UNSEEN])
        {
            failures.push(failed.to_string());
        }
        worded(&peer, &mut failures).await;
        nothing_first(&peer, chunky.clone(), &mut failures).await;
        streamed(&peer, chunky, &timers, &mut failures).await;
        socketed(&peer, &mut failures).await;
        hosted::said(failures.into_iter().map(Err::<(), String>))
    }
}
