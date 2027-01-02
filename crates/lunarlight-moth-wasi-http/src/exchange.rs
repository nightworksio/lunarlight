//! A request of `wasi:http`'s incoming handler answered by an application,
//! and the answer sent: what every host of components does alike, whatever
//! else its platform gives. This file compiles only for a component.

use std::task::{Context, Poll};

use lunarlight_clock::SystemClock;
use lunarlight_log::{Level, Line};
use lunarlight_moth::handover::{HostBody, Received, Sent, Target, TrustedHeaders};
use lunarlight_moth::{
    App, BodySource, Limits, Pieces, PolledTimer, Stalled, Taken, Unread, Unserved, Wake, run,
};
use wasip2::exports::http::incoming_handler::{IncomingRequest, ResponseOutparam};
use wasip2::http::types::{Fields, IncomingBody, OutgoingBody, OutgoingResponse};
use wasip2::io::poll::Pollable;
use wasip2::io::streams::{InputStream, OutputStream, StreamError};

use crate::notes::{self, unfinished, worked};
use crate::reading::{MOST_PART, any, asked, went};
use crate::until::Until;

/// What is sent for a request, and the application that answered it, if
/// one did: its work after the answer is done once that is sent, and the
/// body it still writes piece by piece is written then.
///
/// [`answer`] makes one of an application, and [`Exchange::unserved`] one
/// where there is none; [`Exchange::send`] ends it.
#[must_use = "nothing is sent until it is"]
pub struct Exchange<C: Send + Sync + 'static> {
    sent: Sent,
    answering: Option<(App<C>, Option<Pieces>)>,
    /// The job the answer wakes, which nothing took yet.
    wake: Option<Wake>,
}

impl<C: Send + Sync + 'static> Exchange<C> {
    /// The answer of a host that has no application to answer, as
    /// `unserved` says: its status alone.
    pub fn unserved(unserved: Unserved) -> Self {
        Self {
            sent: Sent::from(unserved),
            answering: None,
            wake: None,
        }
    }

    /// Hands the application and the job its answer wakes to `with`, where it
    /// wakes one: for a host whose platform runs a job later, which keeps it
    /// before the answer is sent. One that no host takes is not run, and
    /// [`send`](Self::send) has the application say so.
    pub fn woken(&mut self, with: impl FnOnce(&App<C>, &Wake)) {
        if let Some((app, _)) = &self.answering
            && let Some(wake) = self.wake.take()
        {
            with(app, &wake);
        }
    }

    /// Hands the answer to the host through `out`, writes the body it still
    /// writes piece by piece, finishes it, and then does the work the
    /// application does once it has answered, all that is held of it: the
    /// instance ends when the handler returns, so nothing is kept for the
    /// next. What broke off, and the work that was cut, are lines of the
    /// standard error.
    pub fn send(mut self, out: ResponseOutparam) {
        self.woken(App::unwoken);
        let Some((app, pieces)) = self.answering else {
            let until = Until::after(Limits::new().most_written().within());
            send(out, &self.sent, None, &until).ok();
            return;
        };
        let until = Until::after(app.most_written().within());
        if let Err(Cut(Some(why))) = send(out, &self.sent, pieces, &until) {
            let line = format!("the answer broke off: {why}");
            let line = app.host_line(Level::Error, &line);
            notes::write(std::io::stderr(), &[line]);
        }
        if let Some(line) = worked(&app) {
            notes::write(std::io::stderr(), &[line]);
        }
        notes::write(std::io::stderr(), &unfinished(&app));
    }
}

/// What `app`, which started, answers `request`, whose client is named in
/// a header of `trusted` where its host writes one, and none otherwise; or
/// what the host answers in its place where it cannot hand it over, `400`,
/// or where the answer waited for what nothing in the component wakes,
/// `500`. A line of `notes` says why.
///
/// A request with no `Host` gains one of its authority. A body its handler
/// takes piece by piece is read as the handler asks. Any other is read no
/// further than one byte past the application's limit, and not at all where
/// its `Content-Length` announces more, so that the application refuses it
/// `413`; one that broke off or came too late is the application's to
/// refuse.
pub fn answer<C: Send + Sync + 'static>(
    app: App<C>,
    request: &IncomingRequest,
    trusted: &TrustedHeaders,
    notes: &mut Vec<Line>,
) -> Exchange<C> {
    let parts = match received(request).head(trusted) {
        Ok(parts) => parts,
        Err(unreceived) => {
            let line = format!("{}: {unreceived}", Unserved::Unread);
            notes.push(app.host_line(Level::Warning, &line));
            return Exchange::unserved(Unserved::Unread);
        }
    };
    let method = parts.method.clone();
    let until = Until::after(app.most_read().within());
    let body = Given { request, until };
    let answered = run(app.answer_from(parts, body, PolledTimer(SystemClock), None));
    match answered {
        Ok(handed) => {
            if let Some(unread) = handed.unread {
                let why = went(unread);
                let line = format!("{}: its body {why}", Unserved::Unread);
                notes.push(app.host_line(Level::Warning, &line));
            }
            let mut response = handed.response;
            let wake = Wake::taken(&mut response);
            let pieces = Pieces::held_by(&response);
            // A host of `wasi:http` holds a body to its length, and fails an
            // answer whose body is shorter, as that of a `HEAD` is.
            Exchange {
                sent: Sent::answering(&method, response),
                answering: Some((app, pieces)),
                wake,
            }
        }
        Err(stalled) => {
            let line = format!("the request was not answered: {stalled}");
            notes.push(app.host_line(Level::Error, &line));
            Exchange::unserved(Unserved::Waited)
        }
    }
}

/// The head of `request`, as the host hands it over.
fn received(request: &IncomingRequest) -> Received {
    use wasip2::http::types::{Method, Scheme};

    let method = match request.method() {
        Method::Get => "GET".to_owned(),
        Method::Head => "HEAD".to_owned(),
        Method::Post => "POST".to_owned(),
        Method::Put => "PUT".to_owned(),
        Method::Delete => "DELETE".to_owned(),
        Method::Connect => "CONNECT".to_owned(),
        Method::Options => "OPTIONS".to_owned(),
        Method::Trace => "TRACE".to_owned(),
        Method::Patch => "PATCH".to_owned(),
        Method::Other(other) => other,
    };
    let scheme = request.scheme().map(|scheme| match scheme {
        Scheme::Http => "http".to_owned(),
        Scheme::Https => "https".to_owned(),
        Scheme::Other(other) => other,
    });
    let target = Target::Parts {
        scheme,
        authority: request.authority(),
        path_and_query: request.path_with_query(),
    };
    let fields = request.headers().entries().into_iter();
    fields.fold(Received::of(method, target), |received, (name, value)| {
        received.field(name, value)
    })
}

/// The body of `request`, which the host is asked for as the application
/// reads it, and read no longer than `until`.
struct Given<'r> {
    request: &'r IncomingRequest,
    until: Until,
}

impl HostBody for Given<'_> {
    type Pieces = Asked;

    fn whole(self, taken: Taken) -> impl Future<Output = Result<Vec<u8>, Unread>> + Send {
        // The host's calls wait in the host, so the body is read here, and
        // what is handed back is ready when it is first polled.
        std::future::ready(read(self.request, taken, &self.until))
    }

    fn pieces(self) -> Asked {
        Asked::of(self.request, self.until)
    }
}

/// The body of `request`, read into `taken` as far as it reads one, or why
/// it was not: the host failed to hand it over, or it was not there `until`
/// then.
fn read(request: &IncomingRequest, mut taken: Taken, until: &Until) -> Result<Vec<u8>, Unread> {
    if asked(&taken).is_none() {
        return Ok(taken.into_body());
    }
    let broken = |()| Unread::Broken;
    let body = request.consume().map_err(broken)?;
    {
        let stream = body.stream().map_err(broken)?;
        let ready = stream.subscribe();
        while let Some(wanted) = asked(&taken) {
            match part(&stream, &ready, wanted, until)? {
                Some(part) => taken.took(&part),
                None => break,
            }
        }
    }
    drop(IncomingBody::finish(body));
    Ok(taken.into_body())
}

/// The next bytes of `stream`, `most` at most, once `ready` says there are
/// some, and nothing where it ended.
fn part(
    stream: &InputStream,
    ready: &Pollable,
    most: u64,
    until: &Until,
) -> Result<Option<Vec<u8>>, Unread> {
    loop {
        if !until.waited_for(ready) {
            return Err(Unread::Late);
        }
        match stream.read(most) {
            Ok(part) => {
                if let Some(part) = any(part) {
                    return Ok(Some(part));
                }
            }
            Err(StreamError::Closed) => return Ok(None),
            Err(StreamError::LastOperationFailed(_)) => return Err(Unread::Broken),
        }
    }
}

/// A request's body, which the host is asked for as its handler asks: a call
/// waits in the host until there is some of it, or its time is up.
struct Asked {
    /// Whether there is some of it, and its bytes, each let go of before what
    /// it is of; nothing where the host failed to hand it over.
    stream: Option<(Pollable, InputStream)>,
    /// What the host holds them by.
    _body: Option<IncomingBody>,
    until: Until,
}

impl Asked {
    /// The body of `request`, not read yet, and read no longer than `until`.
    fn of(request: &IncomingRequest, until: Until) -> Self {
        let body = request.consume().ok();
        let stream = body.as_ref().and_then(|body| body.stream().ok());
        Self {
            stream: stream.map(|stream| (stream.subscribe(), stream)),
            _body: body,
            until,
        }
    }
}

impl BodySource for Asked {
    fn poll_piece(&mut self, _: &mut Context<'_>) -> Poll<Option<Result<Vec<u8>, Unread>>> {
        let Some((ready, stream)) = &self.stream else {
            return Poll::Ready(Some(Err(Unread::Broken)));
        };
        Poll::Ready(part(stream, ready, MOST_PART, &self.until).transpose())
    }
}

/// Hands `sent` to the host, and then its `pieces`, where its body is one
/// written piece by piece, each as it is written. A response the host refuses
/// a field of is sent without it; one it refuses altogether, or whose body it
/// stops taking, is lost, as the host has closed the exchange; and so is one
/// whose client has not taken it `until` then, or a client that reads nothing
/// would hold the instance for as long as it likes.
///
/// A body that broke off is dropped and not finished, which the host takes for
/// a body cut short.
///
/// # Errors
///
/// [`Cut`] where the client went or was too slow, or what writes the body waits
/// for what never comes: why a body broke off by itself, the application's log
/// says.
fn send(
    out: ResponseOutparam,
    sent: &Sent,
    pieces: Option<Pieces>,
    until: &Until,
) -> Result<(), Cut> {
    let fields = Fields::new();
    for (name, value) in &sent.fields {
        // The host refuses the fields it sets itself, which it sends.
        fields.append(name, value).ok();
    }
    let response = OutgoingResponse::new(fields);
    if response.set_status_code(sent.status).is_err() {
        return Ok(());
    }
    let Ok(body) = response.body() else {
        return Ok(());
    };
    ResponseOutparam::set(out, Ok(response));
    let Ok(stream) = body.write() else {
        return Ok(());
    };
    write(&stream, sent.body.as_deref().unwrap_or_default(), until)?;
    if let Some(pieces) = pieces {
        let mut writing = pieces.writing(PolledTimer(SystemClock));
        loop {
            match run(writing.piece())? {
                Some(Ok(piece)) => write(&stream, &piece, until)?,
                Some(Err(_)) => return Ok(()),
                None => break,
            }
        }
    }
    drop(stream);
    OutgoingBody::finish(body, None).ok();
    Ok(())
}

/// Why an answer was not sent whole, where that is for a line of the log: a
/// client that went is not.
struct Cut(Option<String>);

/// The host takes no more: the client went.
impl From<StreamError> for Cut {
    fn from(_: StreamError) -> Self {
        Self(None)
    }
}

impl From<Stalled> for Cut {
    fn from(stalled: Stalled) -> Self {
        Self(Some(stalled.to_string()))
    }
}

/// Writes `bytes` to `stream` and on to the client, which takes them all
/// `until` then. Each turn waits for no longer than that, so it ends whatever
/// the host says of its room.
fn write(stream: &OutputStream, mut bytes: &[u8], until: &Until) -> Result<(), Cut> {
    let ready = stream.subscribe();
    let wait = || {
        let late = || Cut(Some("its client did not take it in time".to_owned()));
        until.waited_for(&ready).then_some(()).ok_or_else(late)
    };
    while !bytes.is_empty() {
        wait()?;
        let room = usize::try_from(stream.check_write()?).unwrap_or(usize::MAX);
        let (part, rest) = bytes.split_at(room.min(bytes.len()));
        stream.write(part)?;
        bytes = rest;
        if rest.is_empty() {
            stream.flush()?;
            // Ready again once what was written has gone.
            wait()?;
        }
    }
    Ok(())
}
