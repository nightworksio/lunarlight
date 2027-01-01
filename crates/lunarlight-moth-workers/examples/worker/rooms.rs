//! The rooms of the small application: the sockets and the streams a Durable
//! Object holds, each tagged with the room it is of.

use http::request::Parts;
use lunarlight_moth::{Extract, Refusal, Wiring};
use lunarlight_moth_auth::Bearer;
use lunarlight_moth_workers::{Connections, Handled, Object, Opened, Said, Socket};
use lunarlight_sse::Frame;

/// The room a request names, `/rooms/{room}/…`, whose object holds it.
pub(super) fn room_of(head: &Parts) -> Option<String> {
    let mut segments = head.uri.path().split('/').skip(1);
    match (segments.next(), segments.next()) {
        (Some("rooms"), Some(room)) => Some(room.to_owned()),
        _ => None,
    }
}

/// The rooms: a socket or a stream for each, every text a socket sends
/// handed to each socket and each stream of its room, and the room's
/// streams let go of where the text is `end`. A socket's close is told
/// to the streams of its room.
pub(super) struct Rooms;

impl Connections for Rooms {
    fn opening(&self, head: &Parts) -> Opened {
        let mut segments = head.uri.path().split('/').skip(2);
        match (segments.next(), segments.next()) {
            (Some(room), Some("socket")) => Opened::Socket {
                tags: vec![room.to_owned()],
            },
            (Some(room), Some("stream")) => Opened::Stream {
                tags: vec![room.to_owned()],
            },
            _ => Opened::Answer,
        }
    }

    /// The bearer token a private room is opened to.
    fn wiring(&self) -> Wiring {
        <Bearer as Extract<()>>::wiring()
    }

    /// The room `private` opens its socket and its stream to a bearer
    /// token alone, which the application admitted beside the request.
    fn admits(&self, head: &Parts) -> Result<(), Refusal> {
        if room_of(head).as_deref() != Some("private") {
            return Ok(());
        }
        Bearer::admitted(&head.extensions)
            .map(drop)
            .map_err(Refusal::from)
    }

    fn said<'a>(&'a self, object: &'a Object, socket: Socket, said: Said) -> Handled<'a> {
        Box::pin(async move {
            // A binary frame, or the text `shown`, is answered to its
            // socket alone with how the three show themselves.
            if matches!(said, Said::Bytes(_)) || said == Said::Text("shown".to_owned()) {
                let _sent = socket.send_text(&format!("{socket:?} {said:?} {object:?}"));
                return;
            }
            let Said::Text(text) = said else {
                return;
            };
            // The text `bytes` is answered with three bytes; `unsent`
            // with what a close with a code no endpoint sends says,
            // and its kind; `close` with a close of the object's own.
            let _sent = match text.as_str() {
                "bytes" => socket.send_bytes(&[1, 2, 3]),
                "unsent" => match socket.close(1, "") {
                    Err(unsent) => socket.send_text(&format!("{} {unsent}", unsent.kind())),
                    Ok(()) => socket.send_text("closed with 1"),
                },
                "close" => socket.close(4000, "bye"),
                _ => Ok(()),
            };
            if ["bytes", "unsent", "close"].contains(&text.as_str()) {
                return;
            }
            for room in socket.tags() {
                if text == "end" {
                    object.let_go(room);
                    continue;
                }
                for one in object.sockets(room) {
                    // A socket that is closing takes nothing, and needs
                    // nothing more.
                    let _sent = one.send_text(&text);
                }
                let event = Frame::message(&text);
                for stream in object.streams(room) {
                    // A stream that keeps as many events as it may
                    // misses this one, so that no client that reads
                    // slowly holds the room back.
                    let _published = stream.try_send(&event);
                }
            }
        })
    }

    fn closed<'a>(
        &'a self,
        object: &'a Object,
        socket: Socket,
        code: u16,
        reason: &'a str,
    ) -> Handled<'a> {
        Box::pin(async move {
            let event = Frame::message(&format!("closed {code} {reason}"));
            for room in socket.tags() {
                for stream in object.streams(room) {
                    let _published = stream.try_send(&event);
                }
            }
        })
    }
}
