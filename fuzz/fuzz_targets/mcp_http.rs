//! `lunarlight_mcp::http` judges any request, and reads any session id,
//! event id and stream state, without stopping the process: a refusal has
//! one of the statuses the transport names, a `GET` and a `DELETE` taken
//! name a session, an id read is written back as it was, and a state read
//! is written back as a state that reads as the same stream. A post of a
//! revision with no session is answered by itself, whatever its body is,
//! with a status the transport names and one line of JSON.
//!
//! The first byte chooses the method and the gate; the first line after
//! it is read as an id, as a state and as a body, and each line after as a
//! header, its name before the first `:`.

#![no_main]

use libfuzzer_sys::fuzz_target;
use lunarlight_http::{Headers, Method};
use lunarlight_json::{Options, parse};
use lunarlight_mcp::http::{Entry, EventId, Gate, Mirrored, SessionId, Stream, begins};
use lunarlight_mcp::{Exchange, Info, Limits, Opened, Outcome, Resource, Server, Tool};

/// Answers the post of `body` whose headers say `mirrored`.
fn opened(mirrored: &Mirrored, body: &str, limits: Limits) {
    let server = Server::new(Info::new("acme", "1"), limits)
        .tool(Tool::new("t", r#"{"type":"object"}"#))
        .and_then(|server| server.resource(Resource::new("file:///a", "a")));
    let Ok(server) = server else {
        return;
    };
    let reply = match Exchange::open(&server, mirrored, body) {
        Opened::Reply { status, reply } => {
            assert!(matches!(status, 200 | 400 | 404), "{status}");
            reply
        }
        Opened::Ask(exchange) => exchange
            .answer(&server, &Outcome::Failed)
            .unwrap_or_default(),
        _ => return,
    };
    assert!(!reply.contains('\n') && parse(&reply, &Options::new()).is_ok());
}

fuzz_target!(|data: &[u8]| {
    let Some((first, rest)) = data.split_first() else {
        return;
    };
    let Ok(text) = std::str::from_utf8(rest) else {
        return;
    };
    let (one, headers) = text.split_once('\n').unwrap_or((text, ""));
    let limits = Limits::new().events(4).held(64);

    if let Ok(id) = EventId::read(one) {
        assert_eq!(id.to_string(), one);
    }
    if let Ok(id) = SessionId::read(one) {
        assert_eq!(id.expose(), one);
    }
    let _ = begins(one, limits);
    if let Ok(stream) = Stream::restore(one, limits) {
        let state = stream.expose();
        assert_eq!(Stream::restore(&state, limits).ok(), Some(stream.clone()));
        assert!(stream.kept() <= 4);
        let mut stream = stream;
        if let Ok(event) = stream.event(headers) {
            assert!(event.ends_with("\n\n"));
            assert!(stream.kept() <= 4);
        }
    }

    let method = [
        Method::Get,
        Method::Post,
        Method::Delete,
        Method::Put,
        Method::Patch,
        Method::Head,
    ][usize::from(first % 6)];
    let mut gate = Gate::new().origin("https://app.example");
    if first & 0x80 != 0 {
        gate = gate.stateless();
    }
    let pairs = headers
        .lines()
        .filter_map(|line| line.split_once(':'))
        .map(|(name, value)| (name.trim().to_owned(), value.trim().to_owned()));
    match gate.judge(method, &Headers::received(pairs)) {
        Ok(Entry::Post(_)) => assert_eq!(method, Method::Post),
        Ok(entry @ Entry::Exchange(_)) => {
            assert_eq!(method, Method::Post);
            if let Some(mirrored) = entry.exchange(one, limits) {
                opened(mirrored, one, limits);
            }
        }
        Ok(Entry::Listen { named, .. }) => {
            assert_eq!(method, Method::Get);
            assert!(named.session().is_some() && first & 0x80 == 0);
        }
        Ok(Entry::End(named)) => {
            assert_eq!(method, Method::Delete);
            assert!(named.session().is_some() && first & 0x80 == 0);
        }
        Ok(_) => {}
        Err(error) => {
            let status = error.status();
            assert!(matches!(status, Some(400 | 403 | 405 | 406)), "{status:?}");
            assert_eq!(Some(gate.refused(&error).status), status);
        }
    }
});
