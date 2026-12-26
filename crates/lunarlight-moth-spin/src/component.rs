//! A Spin component's two entries, a request of Spin's HTTP trigger and a
//! tick of its cron trigger, each answered by the application. This file
//! compiles only for a component.

use std::fmt::Display;

use http::Request;
use lunarlight_clock::SystemClock;
use lunarlight_http::Boxed;
use lunarlight_moth::{App, Level, Line, Taken, Then, Unread, Unserved, note_panics};
use wasip2::exports::http::incoming_handler::{IncomingRequest, ResponseOutparam};
use wasip2::http::types::{Fields, IncomingBody, OutgoingBody, OutgoingResponse};
use wasip2::io::streams::StreamError;

use crate::config::Config;
use crate::cron::tick;
use crate::head::Head;
use crate::host::Host;
use crate::notes::{self, shipped};
use crate::reading::asked;
use crate::run::run;
use crate::sent::Sent;
use crate::start::{configured, runs};

/// The most of a body that is written to the host at once, which is what
/// it takes in one call.
const WRITTEN: usize = 4096;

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
    let (sent, after) = answered(configure, build, request, &mut notes);
    notes::write(std::io::stderr(), &notes);
    send(out, &sent);
    // The answer is sent, and the component ends once this returns, so
    // the work no request waits for is done now, all that is held of it.
    // Work that waits for what never comes is cut as it is dropped, and
    // what it was sending is counted by what sends it: a tracer counts the
    // spans of a send it cut as failed.
    if let Some(work) = after {
        run(work).ok();
    }
}

/// What the application answers `request`, and the work it does once it
/// has answered; or what the component answers in its place where it
/// cannot answer it, and no work. A request whose body broke off is the
/// application's to refuse, and a line of the component's says so.
fn answered<C, E, F, D>(
    configure: impl FnOnce() -> F,
    build: impl FnOnce(&Host) -> Result<App<C>, E>,
    request: &IncomingRequest,
    notes: &mut Vec<Line>,
) -> (Sent, Option<Boxed<'static, ()>>)
where
    C: Send + Sync + 'static,
    E: Display,
    F: Future<Output = Result<Config, D>>,
    D: Display,
{
    let (_host, app) = match started(configure, build, notes) {
        Ok(started) => started,
        Err(unserved) => return (Sent::unserved(unserved), None),
    };
    let head = head_of(request);
    let is_head = head.is_head();
    let (parts, _) = match head.request(Vec::new()) {
        Ok(asked_for) => asked_for.into_parts(),
        Err(unreceived) => {
            let line = format!("{}: {unreceived}", Unserved::Unread);
            notes.push(app.host_line(Level::Warning, &line));
            return (Sent::unserved(Unserved::Unread), None);
        }
    };
    let answer = if let Some(body) = read(request, app.taken(&parts.headers)) {
        run(app.answer(Request::from_parts(parts, body)))
    } else {
        let line = format!("{}: its body broke off", Unserved::Unread);
        notes.push(app.host_line(Level::Warning, &line));
        run(app.answer_unread(Request::from_parts(parts, ()), Unread::Broken))
    };
    match answer {
        Ok(response) => (Sent::of(response, is_head), app.afterwards(Then::Stops)),
        Err(stalled) => {
            let line = format!("the request was not answered: {stalled}");
            notes.push(app.host_line(Level::Error, &line));
            (Sent::unserved(Unserved::Waited), None)
        }
    }
}

/// The head of `request`, as Spin hands it over.
fn head_of(request: &IncomingRequest) -> Head {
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
    Head {
        method,
        scheme,
        authority: request.authority(),
        target: request.path_with_query(),
        fields: request.headers().entries(),
    }
}

/// The body of `request`, read into `taken` as far as it reads one, or
/// nothing where the host failed to hand it over.
fn read(request: &IncomingRequest, mut taken: Taken) -> Option<Vec<u8>> {
    if asked(&taken).is_none() {
        return Some(taken.into_body());
    }
    let body = request.consume().ok()?;
    {
        let stream = body.stream().ok()?;
        while let Some(wanted) = asked(&taken) {
            match stream.blocking_read(wanted) {
                Ok(part) => taken.took(&part),
                Err(StreamError::Closed) => break,
                Err(StreamError::LastOperationFailed(_)) => return None,
            }
        }
    }
    drop(IncomingBody::finish(body));
    Some(taken.into_body())
}

/// Hands `sent` to the host. A response the host refuses a field of is
/// sent without it; one it refuses altogether, or whose body it stops
/// taking, is lost, as the host has closed the exchange.
fn send(out: ResponseOutparam, sent: &Sent) {
    let fields = Fields::new();
    for (name, value) in &sent.fields {
        // The host refuses the fields it sets itself, which it sends.
        fields.append(name, value).ok();
    }
    let response = OutgoingResponse::new(fields);
    if response.set_status_code(sent.status).is_err() {
        return;
    }
    let Ok(body) = response.body() else {
        return;
    };
    ResponseOutparam::set(out, Ok(response));
    let Ok(stream) = body.write() else {
        return;
    };
    for part in sent.body.chunks(WRITTEN) {
        if stream.blocking_write_and_flush(part).is_err() {
            return;
        }
    }
    drop(stream);
    OutgoingBody::finish(body, None).ok();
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
    let said = match run(tick(&sql, &SystemClock, &app, polling)) {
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
    if let Some(work) = app.afterwards(Then::Stops) {
        run(work).ok();
    }
    said
}
