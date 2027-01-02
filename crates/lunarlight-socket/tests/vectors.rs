//! The shared vectors of `vectors/socket/`, run through this crate.
//!
//! # The shape of a vector
//!
//! Bytes are written as hex in lower case, and a text as itself.
//!
//! - `frames/…`: `input` is `{ "side", "hex" }`, and may have `most`. `side`
//!   says whose frames `hex` holds: `server`, a server's, which a client
//!   reads (`Frames::new`), or `client`, a client's, each masked, which a
//!   server reads (`Frames::from_client`). `most` is the most bytes of one
//!   message read, 16 MiB where it is left out. `expect` is
//!   `{ "ok": { "arrived", "fault" } }`: what arrived whole, in order, each
//!   `{ "text": <text> }`, `{ "binary": <hex> }`, `{ "ping": <hex> }`,
//!   `{ "pong": null }` or `{ "close": <code or null> }`; then the fault
//!   that ended the socket, `{ "kind", "code", "why" }`, or `null`. `kind`
//!   is `protocol`, `not_text` or `too_long`, `code` the code the socket is
//!   closed with, and `why` what is wrong with a frame that breaks the
//!   protocol, in the crate's words, `null` for the other two. Nothing is
//!   read after a close or a fault.
//! - `write/…`: `input` is `{ "opcode", "payload", "key" }`: `text`,
//!   `binary`, `close`, `ping` or `pong`, the payload, and the four bytes a
//!   client masks it with, or `null` for a server's frame. `expect` is
//!   `{ "ok": <hex> }`, the frame, or `{ "error": "control_too_long" }`
//!   where a control frame's payload is longer than 125 bytes.
//! - `close/…`: `input` is `{ "code" }`, from 0 to 65535. `expect` is
//!   `{ "ok": { "sendable", "payload" } }`: whether a close may carry it,
//!   and the payload of a close with it, which is empty where it may not.
//! - `place/…`: `input` is `{ "url" }`, a WebSocket's. `expect` is
//!   `{ "ok": { "secured", "host", "port", "authority", "target", "web" } }`,
//!   as `Handshake::place` and `Handshake::web` read it, or
//!   `{ "error": <kind> }`: `scheme`, `user`, `host`, `port` or `target`.
//! - `at-web/…`: `input` is `{ "url", "web" }`: a handshake's URL and the
//!   web URL a policy spelled anew. `expect` is `{ "ok": <url> }`, the
//!   handshake's URL `Handshake::at_web` makes, or `{ "error": <kind> }`.
//! - `dial/…`: `input` is `{ "host", "port", "tls" }`. `expect` is
//!   `{ "ok": { "host", "port", "address", "secured", "place" } }`: the
//!   host as a dial writes it, the port, the address the host is written
//!   as or `null` where it is a name, whether it opens secured, and the
//!   place an error names; or `{ "error": <kind> }`, `host` or `port`.
//!   `input` may have `writes`, the bound secrets its protocol writes once it
//!   is open, each `{ "name", "hosts", "plain" }`, and `cleartext`, whether it
//!   may write them before it is secured. `expect.ok` then has `misdirects`:
//!   `null` where each may go there, or the first that may not, `{ "kind",
//!   "secret", "host" }`.
//! - `handshake/…`: `input` is `{ "url", "url_secret", "headers",
//!   "protocols", "cleartext" }`: the URL, whether it is a secret, each
//!   header as `{ "name", "value", "secret" }`, the sub-protocols offered,
//!   and whether a secret may be sent in the clear. A header that is a
//!   secret may have `bound`, and a URL that is one `url_bound`: the hosts
//!   the secret is bound to, which may be none. `expect` is
//!   `{ "ok": { "secured", "holds_secret", "exposes_secret", "unsendable" } }`,
//!   the last why it cannot be sent, in the crate's words, or `null`.
//! - `unchosen/…`: `input` is `{ "offered", "chosen" }`, the sub-protocols
//!   a handshake offered and those a server's answer lists. `expect` is
//!   `{ "ok": <why or null> }`.
//! - `session/…`, which the crate alone answers, as its `CRATE-ONLY.md` says:
//!   `input` is `{ "role", "key", "steps" }`, and may have `most`. `role` is
//!   `client`, which draws the four bytes of `key` for each frame, or
//!   `server`, which has no `key`. Each of `steps` is one call of a `Session`,
//!   and `expect` is `{ "ok": [...] }`, what each came to in turn.
//!
//! # A session's steps
//!
//! - `receives`, bytes the connection handed over; `ends`, that it ended;
//!   `fails`, that it cannot be read, for this reason; and `silent`, that the
//!   time a side may be silent for passed.
//! - `text`, `binary`, `ping` and `close`, what its side sends, the last with a
//!   code.
//! - `writes`, that the connection takes this many bytes, or with `null`
//!   every byte there is, and is flushed; and `unwritable`, that it takes none,
//!   for this reason.
//! - `step`, what a receive does next; `settled` and `torn`, what each says.
//!
//! A step comes to `null` where it says nothing, `{ "error": <reason> }` where
//! it fails, and for `writes` `{ "written": <hex> }`, what the connection took.
//! `step` comes to `"read"`, `"write"`, `{ "text": <text> }`,
//! `{ "binary": <hex> }`, `{ "heard": null }` or `{ "closed": <code or null> }`.
//!
//! # Every split
//!
//! An implementation feeds each `frames/` case whole, a byte at a time,
//! and cut in two at each of its first 256 bytes, which holds every head
//! and every frame but the payload of a long one, and every way gives the
//! answer `expect` holds. Each `write/` frame of a text, a binary message or a ping it
//! reads back as the other side reads it, and what arrives is the payload.

#[cfg(test)]
mod runner {
    use lunarlight_rand::{Random, RandomError};
    use lunarlight_secret::{Bound, Secret, SecretText};
    use lunarlight_socket::frame::{self, Arrived, FrameError, Frames, Opcode};
    use lunarlight_socket::{Dial, Handshake, Received, Session, SocketError, Step};
    use lunarlight_testkit::vectors::{Vector, hex, unhex};
    use serde::Deserialize;
    use serde_json::{Value as Json, json};

    /// The places a case of frames is cut in two at: each of its first
    /// bytes, as many as this.
    const CUT: usize = 256;

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Read {
        side: String,
        hex: String,
        most: Option<usize>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Written {
        opcode: String,
        payload: String,
        key: Option<String>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Dialed {
        host: String,
        port: u16,
        tls: bool,
        writes: Option<Vec<Bearer>>,
        #[serde(default)]
        cleartext: bool,
    }

    /// A bound secret a dial's protocol writes.
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Bearer {
        name: String,
        hosts: Vec<String>,
        plain: bool,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Header {
        name: String,
        value: String,
        secret: bool,
        bound: Option<Vec<String>>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Shaken {
        url: String,
        url_secret: bool,
        url_bound: Option<Vec<String>>,
        headers: Vec<Header>,
        protocols: Vec<String>,
        cleartext: bool,
    }

    fn bytes(hex: &str, case: &str) -> Vec<u8> {
        unhex(hex).unwrap_or_else(|| panic!("{case}: no hex"))
    }

    fn opcode(name: &str, case: &str) -> Opcode {
        match name {
            "text" => Opcode::Text,
            "binary" => Opcode::Binary,
            "close" => Opcode::Close,
            "ping" => Opcode::Ping,
            "pong" => Opcode::Pong,
            _ => panic!("{case}: no opcode {name}"),
        }
    }

    fn arrival(arrived: &Arrived) -> Json {
        match arrived {
            Arrived::Text(text) => json!({ "text": text }),
            Arrived::Binary(bytes) => json!({ "binary": hex(bytes) }),
            Arrived::Ping(bytes) => json!({ "ping": hex(bytes) }),
            Arrived::Pong => json!({ "pong": null }),
            Arrived::Close(code) => json!({ "close": code }),
            _ => panic!("an arrival no vector names"),
        }
    }

    fn fault(fault: FrameError) -> Json {
        let why = match fault {
            FrameError::Protocol { why } => Some(why.to_string()),
            _ => None,
        };
        json!({ "kind": fault.kind(), "code": fault.code(), "why": why })
    }

    /// What `chunks` read as, handed over one after another, each as far
    /// as the space the frames have for it.
    fn fed(side: &str, most: usize, chunks: &[&[u8]]) -> Json {
        let mut frames = if side == "client" {
            Frames::from_client(most)
        } else {
            Frames::new(most)
        };
        let mut arrived = Vec::new();
        for chunk in chunks {
            let mut rest = *chunk;
            while !rest.is_empty() {
                let space = frames.space();
                let count = space.len().min(rest.len());
                space[..count].copy_from_slice(&rest[..count]);
                frames.filled(count);
                rest = &rest[count..];
                while let Some(next) = frames.arrived() {
                    match next {
                        Ok(next) => arrived.push(arrival(&next)),
                        Err(refused) => {
                            return json!({ "ok": { "arrived": arrived, "fault": fault(refused) } });
                        }
                    }
                }
            }
        }
        json!({ "ok": { "arrived": arrived, "fault": null } })
    }

    /// Every split the vectors ask for gives the same answer; that answer.
    fn read(input: Json, case: &str) -> Json {
        let input: Read = serde_json::from_value(input).unwrap();
        assert!(
            input.side == "server" || input.side == "client",
            "{case}: no side {}",
            input.side
        );
        let all = bytes(&input.hex, case);
        let most = input.most.unwrap_or(Handshake::MESSAGE);
        let whole = fed(&input.side, most, &[&all]);
        let one_by_one: Vec<&[u8]> = all.chunks(1).collect();
        assert_eq!(
            fed(&input.side, most, &one_by_one),
            whole,
            "{case}: a byte at a time"
        );
        for place in 0..=all.len().min(CUT) {
            let (first, second) = all.split_at(place);
            assert_eq!(
                fed(&input.side, most, &[first, second]),
                whole,
                "{case}: cut at {place}"
            );
        }
        whole
    }

    /// The frame written, and a text, a binary message or a ping read back
    /// as the other side reads it.
    fn write(input: Json, case: &str) -> Json {
        let input: Written = serde_json::from_value(input).unwrap();
        let opcode = opcode(&input.opcode, case);
        let payload = bytes(&input.payload, case);
        let key = input.key.map(|key| {
            <[u8; 4]>::try_from(bytes(&key, case))
                .unwrap_or_else(|_| panic!("{case}: a key is four bytes"))
        });
        let written = match key {
            Some(key) => frame::frame(opcode, &payload, key),
            None => frame::unmasked(opcode, &payload),
        };
        let Some(written) = written else {
            return json!({ "error": "control_too_long" });
        };
        let expected = match opcode {
            Opcode::Text => Some(json!({ "text": String::from_utf8(payload).unwrap() })),
            Opcode::Binary => Some(json!({ "binary": hex(&payload) })),
            Opcode::Ping => Some(json!({ "ping": hex(&payload) })),
            _ => None,
        };
        if let Some(expected) = expected {
            let side = if key.is_some() { "client" } else { "server" };
            assert_eq!(
                fed(side, Handshake::MESSAGE, &[&written]),
                json!({ "ok": { "arrived": [expected], "fault": null } }),
                "{case}: read back"
            );
        }
        json!({ "ok": hex(&written) })
    }

    fn close(input: &Json) -> Json {
        let code = u16::try_from(input["code"].as_u64().unwrap()).unwrap();
        json!({ "ok": { "sendable": frame::sendable(code), "payload": hex(&frame::closing(code)) } })
    }

    fn place(input: &Json) -> Json {
        let handshake = Handshake::new(input["url"].as_str().unwrap());
        let place = match handshake.place() {
            Ok(place) => place,
            Err(refused) => return json!({ "error": refused.kind() }),
        };
        let web = handshake.web().unwrap();
        json!({ "ok": {
            "secured": place.secured(),
            "host": place.host(),
            "port": place.port(),
            "authority": place.authority(),
            "target": place.target(),
            "web": &*web.expose(),
        } })
    }

    fn at_web(input: &Json) -> Json {
        let handshake = Handshake::new(input["url"].as_str().unwrap());
        let web = SecretText::plain(input["web"].as_str().unwrap());
        match handshake.at_web(&web) {
            Ok(handshake) => json!({ "ok": &*handshake.url.expose() }),
            Err(refused) => json!({ "error": refused.kind() }),
        }
    }

    fn dial(input: Json) -> Json {
        let input: Dialed = serde_json::from_value(input).unwrap();
        let made = if input.tls {
            Dial::tls(&input.host, input.port)
        } else {
            Dial::plain(&input.host, input.port)
        };
        let mut dial = match made {
            Ok(dial) => dial,
            Err(refused) => return json!({ "error": refused.kind() }),
        };
        if input.cleartext {
            dial = dial.cleartext_allowed();
        }
        let judged = input.writes.is_some();
        for Bearer { name, hosts, plain } in input.writes.into_iter().flatten() {
            let hosts = Bound::new(hosts).unwrap();
            let bound = if plain { hosts.over_plain() } else { hosts };
            let secret: Secret<String> = Secret::named(name, "tok-4f9a");
            dial = dial.writing(&secret.bound_to(bound));
        }
        let mut answer = json!({
            "host": dial.host(),
            "port": dial.port(),
            "address": dial.address().map(|address| address.to_string()),
            "secured": dial.opens_secured(),
            "place": &*dial.place().expose(),
        });
        if judged {
            answer["misdirects"] = dial.misdirects().map_or(Json::Null, |refused| {
                json!({
                    "kind": refused.kind(),
                    "secret": refused.secret(),
                    "host": refused.host(),
                })
            });
        }
        json!({ "ok": answer })
    }

    /// `value`, a secret where `secret` says so, bound to the hosts `bound`
    /// names where it names any or none: a plain text is bound to nothing.
    fn held(value: String, secret: bool, bound: Option<Vec<String>>) -> SecretText {
        if !secret {
            assert_eq!(bound, None, "what is no secret is bound to no host");
            return SecretText::plain(value);
        }
        let value: Secret<String> = Secret::new(value);
        SecretText::secret(match bound {
            Some(hosts) => value.only_to(hosts).unwrap(),
            None => value,
        })
    }

    fn handshake(input: Json) -> Json {
        let input: Shaken = serde_json::from_value(input).unwrap();
        let url = held(input.url, input.url_secret, input.url_bound);
        let mut handshake = Handshake::new(url);
        for header in input.headers {
            let value = held(header.value, header.secret, header.bound);
            handshake = handshake.header(&header.name, value);
        }
        for protocol in input.protocols {
            handshake = handshake.protocol(protocol);
        }
        if input.cleartext {
            handshake = handshake.cleartext_allowed();
        }
        json!({ "ok": {
            "secured": handshake.secured(),
            "holds_secret": handshake.holds_secret(),
            "exposes_secret": handshake.exposes_secret(),
            "unsendable": handshake.unsendable(),
        } })
    }

    fn unchosen(input: &Json) -> Json {
        let texts =
            |key: &str| -> Vec<String> { serde_json::from_value(input[key].clone()).unwrap() };
        let mut handshake = Handshake::new("wss://example.com/");
        for offered in texts("offered") {
            handshake = handshake.protocol(offered);
        }
        let chosen = texts("chosen");
        let chosen: Vec<&str> = chosen.iter().map(String::as_str).collect();
        json!({ "ok": handshake.unchosen(&chosen) })
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Held {
        role: String,
        key: Option<String>,
        most: Option<usize>,
        steps: Vec<Call>,
    }

    /// One call of a session.
    #[derive(Deserialize)]
    #[serde(rename_all = "snake_case")]
    enum Call {
        Receives(String),
        Ends(()),
        Fails(String),
        Silent(()),
        Text(String),
        Binary(String),
        Ping(()),
        Close(u16),
        Writes(Option<usize>),
        Unwritable(String),
        Step(()),
        Settled(()),
        Torn(()),
    }

    /// A source that draws one key again and again.
    struct Same([u8; 4]);

    impl Random for Same {
        fn fill(&self, bytes: &mut [u8]) -> Result<(), RandomError> {
            bytes.copy_from_slice(&self.0);
            Ok(())
        }
    }

    fn failed(error: &SocketError) -> Json {
        json!({ "error": error.reason() })
    }

    fn done(done: Result<(), SocketError>) -> Json {
        done.map_or_else(|error| failed(&error), |()| Json::Null)
    }

    /// The connection takes `most` of what the session has to write, or all of
    /// it and is flushed.
    fn taken(session: &mut Session, most: Option<usize>) -> Json {
        if most == Some(0) {
            return done(session.written(0));
        }
        let mut left = most.unwrap_or(usize::MAX);
        let mut written = Vec::new();
        while let Some(rest) = session.unwritten()
            && left > 0
        {
            let count = rest.len().min(left);
            written.extend_from_slice(&rest[..count]);
            left -= count;
            session.written(count).unwrap();
        }
        if most.is_none() {
            session.flushed();
        }
        json!({ "written": hex(&written) })
    }

    fn stepped(step: Step) -> Json {
        match step {
            Step::Write => json!("write"),
            Step::Read => json!("read"),
            Step::Done(Ok(Received::Text(text))) => json!({ "text": text }),
            Step::Done(Ok(Received::Binary(bytes))) => json!({ "binary": hex(&bytes) }),
            Step::Done(Ok(Received::Heard)) => json!({ "heard": null }),
            Step::Done(Ok(Received::Closed(code))) => json!({ "closed": code }),
            Step::Done(Ok(other)) => panic!("{other:?} is received as no vector names"),
            Step::Done(Err(error)) => failed(&error),
        }
    }

    fn session(input: Json, case: &str) -> Json {
        let input: Held = serde_json::from_value(input).unwrap();
        let most = input.most.unwrap_or(Handshake::MESSAGE);
        let place = SecretText::plain("wss://chat.example/live");
        let mut session = match (input.role.as_str(), input.key) {
            ("client", Some(key)) => {
                let key = <[u8; 4]>::try_from(bytes(&key, case)).unwrap();
                Session::client(most, place, Same(key))
            }
            ("server", None) => Session::server(most, place),
            (role, _) => panic!("{case}: no such side as {role}"),
        };
        let answers = input.steps.into_iter().map(|call| match call {
            Call::Receives(given) => {
                let given = bytes(&given, case);
                session.space()[..given.len()].copy_from_slice(&given);
                session.filled(given.len());
                Json::Null
            }
            Call::Ends(()) => failed(&session.ended()),
            Call::Fails(why) => failed(&session.failed(why)),
            Call::Silent(()) => done(session.silent()),
            Call::Text(text) => done(session.send(&text.into())),
            Call::Binary(given) => done(session.send_binary(bytes(&given, case))),
            Call::Ping(()) => done(session.ping()),
            Call::Close(code) => {
                session.close(code);
                Json::Null
            }
            Call::Writes(most) => taken(&mut session, most),
            Call::Unwritable(why) => failed(&session.unwritable(why)),
            Call::Step(()) => stepped(session.step()),
            Call::Settled(()) => json!(session.settled()),
            Call::Torn(()) => json!(session.torn()),
        });
        json!({ "ok": answers.collect::<Vec<Json>>() })
    }

    fn answer(case: &str, input: Json) -> Json {
        match case.split('/').next() {
            Some("frames") => read(input, case),
            Some("write") => write(input, case),
            Some("close") => close(&input),
            Some("place") => place(&input),
            Some("at-web") => at_web(&input),
            Some("dial") => dial(input),
            Some("handshake") => handshake(input),
            Some("unchosen") => unchosen(&input),
            Some("session") => session(input, case),
            _ => panic!("{case}: no such kind of case"),
        }
    }

    #[test]
    fn every_vector_is_answered_as_it_expects() {
        lunarlight_testkit::vectors::answer_vectors(
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/socket"),
            "socket",
            |vector: Vector| {
                let answer = answer(&vector.case, vector.input);
                (vector.expect, answer)
            },
        )
        .unwrap();
    }
}
