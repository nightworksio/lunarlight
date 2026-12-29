//! A host of an application's own, over plain values of a runtime that Fetch
//! shaped: what `.docs/moth/own-host.md` shows, which the runner of the shared
//! vectors asks every case of the hosts' suite.

use std::future::poll_fn;
use std::net::IpAddr;

use http::Request;
use lunarlight_clock::Timer;
use lunarlight_moth::handover::{Received, Sent, Target, TrustedHeaders};
use lunarlight_moth::{App, BodySource, Connection, Pieces, Runs, Taken, Unread, Unserved};
use lunarlight_port::{Raced, first};

/// A request, read out of the runtime.
pub(crate) struct Asked {
    pub(crate) method: String,
    pub(crate) url: String,
    pub(crate) headers: Vec<(String, String)>,
    /// The address that connected, where the runtime says one.
    pub(crate) address: Option<IpAddr>,
    /// The body, asked for a piece at a time.
    pub(crate) body: Box<dyn BodySource>,
}

/// The answer's way to the client.
pub(crate) trait Client {
    /// Writes `piece`, done once the client took it; false where it went.
    fn write(&mut self, piece: Vec<u8>) -> impl Future<Output = bool>;
}

/// The application, started: once, before the first request.
pub(crate) async fn started<C, E>(built: Result<App<C>, E>) -> Result<App<C>, Unserved>
where
    C: Send + Sync + 'static,
{
    let app = built.map_err(|_| Unserved::Unbuilt)?;
    // What this host does beside answering. A scheduled job needs `jobs()`,
    // and a trigger that fires it.
    let runs = Runs::nothing().afterwards().streams();
    app.start(runs).await.map_err(|_| Unserved::Unstarted)
}

/// What `app` answers: the head, with the whole body or the pieces of one.
pub(crate) async fn answer<C, T>(app: &App<C>, asked: Asked, timer: T) -> (Sent, Option<Pieces>)
where
    C: Send + Sync + 'static,
    T: Timer + Send + 'static,
{
    let mut received = Received::of(asked.method, Target::Url(asked.url));
    for (name, value) in asked.headers {
        received = received.text(name, &value);
    }
    if let Some(address) = asked.address {
        received = received.client_at(address);
    }
    // No header is believed. Name one only where the runtime writes it over
    // whatever the client sent.
    let Ok(head) = received.head(&TrustedHeaders::none()) else {
        return (Sent::from(Unserved::Unread), None);
    };
    let method = head.method.clone();
    let mut response = if app.reads_pieces(&head) {
        let request = Request::from_parts(head, asked.body);
        app.answer_pieces(request, timer, None).await
    } else {
        let late = timer.sleep(app.most_read().within());
        let body = match first(read(asked.body, app.taken(&head.headers)), late).await {
            Raced::One(body) => body,
            Raced::Other(()) => Err(Unread::Late),
        };
        match body {
            Ok(body) => app.answer(Request::from_parts(head, body)).await,
            Err(unread) => {
                app.answer_unread(Request::from_parts(head, ()), unread)
                    .await
            }
        }
    };
    let pieces = match Connection::taken(&mut response) {
        Some(Connection::Body(pieces)) => Some(pieces),
        // An `App<C>` answers with no socket and no stream of events.
        _ => None,
    };
    (Sent::answering(&method, response).fetchable(), pieces)
}

/// The body, read no further than the application reads one.
async fn read(mut body: Box<dyn BodySource>, mut taken: Taken) -> Result<Vec<u8>, Unread> {
    while taken.wanted().is_some() {
        match poll_fn(|context| body.poll_piece(context)).await {
            Some(piece) => taken.took(&piece?),
            None => break,
        }
    }
    Ok(taken.into_body())
}

/// Writes `pieces` to the client, and answers whether it was sent them all.
/// Where it was not, break the connection off: an answer that is closed is
/// taken for a whole one.
pub(crate) async fn written<T>(pieces: Pieces, timer: T, client: &mut impl Client) -> bool
where
    T: Timer + Send + 'static,
{
    let mut writing = pieces.writing(timer);
    while let Some(piece) = writing.piece().await {
        let Ok(piece) = piece else { return false };
        let late = poll_fn(|context| writing.poll_late(context));
        if !matches!(first(client.write(piece), late).await, Raced::One(true)) {
            return false;
        }
    }
    true
}
