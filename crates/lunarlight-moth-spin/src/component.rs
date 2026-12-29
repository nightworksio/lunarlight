//! A Spin component's two entries, a request of Spin's HTTP trigger and a
//! tick of its cron trigger, each answered by the application. This file
//! compiles only for a component.

use std::fmt::Display;
use std::task::{Context, Poll};

use http::Request;
use lunarlight_clock::SystemClock;
use lunarlight_moth::handover::{Received, Sent, Target};
use lunarlight_moth::{
    App, BodySource, Connection, Level, Limits, Line, Pieces, PolledTimer, Stalled, Taken, Then,
    Unread, Unserved, note_panics, run,
};
use wasip2::exports::http::incoming_handler::{IncomingRequest, ResponseOutparam};
use wasip2::http::types::{Fields, IncomingBody, OutgoingBody, OutgoingResponse};
use wasip2::io::poll::Pollable;
use wasip2::io::streams::{InputStream, OutputStream, StreamError};

use crate::config::Config;
use crate::cron::tick;
use crate::head::trusted;
use crate::host::Host;
use crate::notes::{self, shipped};
use crate::reading::{PART, any, asked, went};
use crate::start::{configured, runs};
use crate::until::Until;

/// Writes `line`, which says a panic, before the instance traps with it.
fn panicked(line: &Line) {
    notes::write(std::io::stderr(), std::slice::from_ref(line));
}

/// The application `build` makes over its host, started, or why there is
/// none, with what was noted of it in `notes`.
///
/// The host holds no application until it starts, so what is noted here
/// passes through a redactor of the rules that ship.
fn started<C, E, F, D>(
    configure: impl FnOnce() -> F,
    build: impl FnOnce(&Host) -> Result<App<C>, E>,
    notes: &mut Vec<Line>,
) -> Result<(Host, App<C>), Unserved>
where
    C: Send + Sync + 'static,
    E: Display,
    F: Future<Output = Result<Config, D>>,
    D: Display,
{
    // The application's own redactor takes this over once it started.
    note_panics(panicked);
    let host = match configured(configure) {
        Ok(config) => Host::open(config),
        Err(fault) => {
            let line = format!("the configuration could not be read: {fault}");
            notes.push(shipped(Level::Error, &line));
            return Err(Unserved::Unbuilt);
        }
    };
    let app = match build(&host) {
        Ok(app) => host.readied(app),
        Err(fault) => {
            let line = format!("{}: {fault}", Unserved::Unbuilt);
            notes.push(shipped(Level::Error, &line));
            return Err(Unserved::Unbuilt);
        }
    };
    match run(app.start(runs())) {
        Ok(Ok(app)) => {
            app.note_panics(panicked);
            Ok((host, app))
        }
        Ok(Err(fault)) => {
            let line = format!("{}: {fault}", Unserved::Unstarted);
            notes.push(shipped(Level::Error, &line));
            Err(Unserved::Unstarted)
        }
        Err(stalled) => {
            let line = format!("{}: {stalled}", Unserved::Unstarted);
            notes.push(shipped(Level::Error, &line));
            Err(Unserved::Waited)
        }
    }
}

/// Answers `request`, which Spin's HTTP trigger hands over, with what the
/// application `build` makes answers, configured by `configure`.
///
/// A component that cannot answer is answered as `Unserved` says, and
/// writes why to its log: `503` where its application could not be built
/// or did not start, `400` where the request is no HTTP request, and
/// `500` where its start or its answer waited.
pub fn serve<C, E, F, D>(
    configure: impl FnOnce() -> F,
    build: impl FnOnce(&Host) -> Result<App<C>, E>,
    request: &IncomingRequest,
    out: ResponseOutparam,
) where
    C: Send + Sync + 'static,
    E: Display,
    F: Future<Output = Result<Config, D>>,
    D: Display,
{
    let mut notes = Vec::new();
    let (sent, app) = answered(configure, build, request, &mut notes);
    notes::write(std::io::stderr(), &notes);
    let Some((app, pieces)) = app else {
        let until = Until::after(Limits::new().most_written().within());
        send(out, &sent, None, &until).ok();
        return;
    };
    let until = Until::after(app.most_written().within());
    if let Err(Cut(Some(why))) = send(out, &sent, pieces, &until) {
        let line = format!("the answer broke off: {why}");
        let line = app.host_line(Level::Error, &line);
        notes::write(std::io::stderr(), &[line]);
    }
    // The answer is sent, and the component ends once this returns, so
    // the work no request waits for is done now, all that is held of it.
    if let Some(line) = worked(&app) {
        notes::write(std::io::stderr(), &[line]);
    }
}

/// An application that answered, kept so that its work after the answer is
/// done once that is sent, with the body it still writes piece by piece.
type Answering<C> = (App<C>, Option<Pieces>);

/// What the application answers `request`, with the application itself,
/// whose work after an answer is done once that is sent, and the body it still
/// writes, where it writes one piece by piece; or what the component answers
/// in its place where it cannot answer it, and no application.
///
/// A body its handler takes piece by piece is read as the handler asks. A
/// request whose body, read whole, broke off or came too late is the
/// application's to refuse, and a line of the component's says so.
fn answered<C, E, F, D>(
    configure: impl FnOnce() -> F,
    build: impl FnOnce(&Host) -> Result<App<C>, E>,
    request: &IncomingRequest,
    notes: &mut Vec<Line>,
) -> (Sent, Option<Answering<C>>)
where
    C: Send + Sync + 'static,
    E: Display,
    F: Future<Output = Result<Config, D>>,
    D: Display,
{
    let (_host, app) = match started(configure, build, notes) {
        Ok(started) => started,
        Err(unserved) => return (Sent::from(unserved), None),
    };
    let parts = match received(request).head(&trusted()) {
        Ok(parts) => parts,
        Err(unreceived) => {
            let line = format!("{}: {unreceived}", Unserved::Unread);
            notes.push(app.host_line(Level::Warning, &line));
            return (Sent::from(Unserved::Unread), None);
        }
    };
    let method = parts.method.clone();
    let until = Until::after(app.most_read().within());
    let answer = if app.reads_pieces(&parts) {
        let request = Request::from_parts(parts, Asked::of(request, until));
        run(app.answer_pieces(request, PolledTimer(SystemClock), None))
    } else {
        match read(request, app.taken(&parts.headers), &until) {
            Ok(body) => run(app.answer(Request::from_parts(parts, body))),
            Err(unread) => {
                let why = went(unread);
                let line = format!("{}: its body {why}", Unserved::Unread);
                notes.push(app.host_line(Level::Warning, &line));
                run(app.answer_unread(Request::from_parts(parts, ()), unread))
            }
        }
    };
    match answer {
        Ok(mut response) => {
            let pieces = match Connection::taken(&mut response) {
                Some(Connection::Body(pieces)) => Some(pieces),
                _ => None,
            };
            // Spin fails an answer whose body is shorter than its length, as
            // that of a `HEAD` is.
            (Sent::answering(&method, response), Some((app, pieces)))
        }
        Err(stalled) => {
            let line = format!("the request was not answered: {stalled}");
            notes.push(app.host_line(Level::Error, &line));
            (Sent::from(Unserved::Waited), None)
        }
    }
}

/// The head of `request`, as Spin hands it over.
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
        Poll::Ready(part(stream, ready, PART, &self.until).transpose())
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

/// Runs a tick of Spin's cron trigger: the application `build` makes,
/// configured by `configure`, runs each of its scheduled jobs that is due
/// and polls its queues.
///
/// # Errors
///
/// What broke, by its name alone, which Spin writes to its log; the
/// faults themselves are written to the component's, through a redactor.
pub fn scheduled<C, E, F, D>(
    configure: impl FnOnce() -> F,
    build: impl FnOnce(&Host) -> Result<App<C>, E>,
) -> Result<(), String>
where
    C: Send + Sync + 'static,
    E: Display,
    F: Future<Output = Result<Config, D>>,
    D: Display,
{
    let mut notes = Vec::new();
    let said = ticked(configure, build, &mut notes);
    notes::write(std::io::stderr(), &notes);
    said
}

/// What a tick came to, its lines kept in `notes`.
fn ticked<C, E, F, D>(
    configure: impl FnOnce() -> F,
    build: impl FnOnce(&Host) -> Result<App<C>, E>,
    notes: &mut Vec<Line>,
) -> Result<(), String>
where
    C: Send + Sync + 'static,
    E: Display,
    F: Future<Output = Result<Config, D>>,
    D: Display,
{
    let Ok((host, app)) = started(configure, build, notes) else {
        return Err("the application did not start".to_owned());
    };
    let sql = host.sql();
    let polling = host.config().polling;
    let handed = host.handing(std::mem::take);
    let said = match run(tick(&sql, &SystemClock, &app, polling, &handed)) {
        Ok(ticked) => {
            notes.extend(ticked.lines().into_iter().map(|(failed, line)| {
                let level = if failed { Level::Error } else { Level::Info };
                app.host_line(level, &line)
            }));
            ticked.said()
        }
        Err(stalled) => {
            let line = format!("the tick did not end: {stalled}");
            notes.push(app.host_line(Level::Error, &line));
            Err("the tick did not end".to_owned())
        }
    };
    // The component ends once the tick returns, whether it ended or
    // stalled, so the work the jobs that ran left to do is done now, all
    // that is held of it.
    notes.extend(worked(&app));
    said
}

/// Does the work `app` does once it has answered, and answers the line that
/// says it was cut: work that waits for what never comes is dropped where it
/// waits, and only what it was sending is counted by what sends it.
fn worked<C: Send + Sync + 'static>(app: &App<C>) -> Option<Line> {
    let stalled = run(app.afterwards(Then::Stops)?).err()?;
    let line = format!("the work after an answer was cut: {stalled}");
    Some(app.host_line(Level::Error, &line))
}
