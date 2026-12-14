//! A Spin component's two entries, a request of Spin's HTTP trigger and a
//! tick of its cron trigger, each answered by the application. This file
//! compiles only for a component.

use std::fmt::Display;

use lunarlight_clock::SystemClock;
use lunarlight_moth::{App, Level};
use wasip2::exports::http::incoming_handler::{IncomingRequest, ResponseOutparam};
use wasip2::http::types::{Fields, IncomingBody, OutgoingBody, OutgoingResponse};
use wasip2::io::streams::StreamError;

use crate::config::Config;
use crate::cron::tick;
use crate::head::Head;
use crate::host::Host;
use crate::notes;
use crate::reading::Reading;
use crate::run::run;
use crate::sent::Sent;

/// The most of a body that is written to the host at once, which is what
/// it takes in one call.
const WRITTEN: usize = 4096;

/// The application `build` makes over its host, started, or what was
/// noted where it could not be.
fn started<C, E>(
    configure: fn(Config) -> Config,
    build: impl FnOnce(&Host) -> Result<App<C>, E>,
    notes: &mut Vec<(Level, String)>,
) -> Option<(Host, App<C>)>
where
    C: Send + Sync + 'static,
    E: Display,
{
    let host = match Host::open(configure) {
        Ok(host) => host,
        Err(fault) => {
            notes.push((Level::Error, format!("the configuration could not be read: {fault}")));
            return None;
        }
    };
    let app = match build(&host) {
        Ok(app) => host.readied(app),
        Err(fault) => {
            notes.push((Level::Error, format!("the application could not be built: {fault}")));
            return None;
        }
    };
    match run(app.start()) {
        Ok(Ok(app)) => Some((host, app)),
        Ok(Err(fault)) => {
            notes.push((Level::Error, format!("the application did not start: {fault}")));
            None
        }
        Err(stalled) => {
            notes.push((Level::Error, format!("the application did not start: {stalled}")));
            None
        }
    }
}

/// Answers `request`, which Spin's HTTP trigger hands over, with what the
/// application `build` makes answers, configured by `configure`.
///
/// A component that cannot answer, because its application could not be
/// built or started, answers `500` with no body, and writes why to its
/// log; a request that is no HTTP request is answered `400`.
pub fn serve<C, E>(
    configure: fn(Config) -> Config,
    build: impl FnOnce(&Host) -> Result<App<C>, E>,
    request: IncomingRequest,
    out: ResponseOutparam,
) where
    C: Send + Sync + 'static,
    E: Display,
{
    let mut notes = Vec::new();
    let sent = answered(configure, build, request, &mut notes);
    notes::write(&notes);
    send(out, sent);
}

/// What the application answers `request`, or the status it is answered
/// with where it cannot answer it.
fn answered<C, E>(
    configure: fn(Config) -> Config,
    build: impl FnOnce(&Host) -> Result<App<C>, E>,
    request: IncomingRequest,
    notes: &mut Vec<(Level, String)>,
) -> Sent
where
    C: Send + Sync + 'static,
    E: Display,
{
    let Some((_host, app)) = started(configure, build, notes) else {
        return Sent::status(500);
    };
    let head = head_of(&request);
    let reading = Reading::new(app.most_body(), head.announced());
    let Some(body) = read(request, reading) else {
        notes.push((Level::Warning, "the request's body could not be read".to_owned()));
        return Sent::status(400);
    };
    let is_head = head.method == "HEAD";
    let request = match head.request(body) {
        Ok(request) => request,
        Err(unreceived) => {
            notes.push((Level::Warning, format!("the request was not received: {unreceived}")));
            return Sent::status(400);
        }
    };
    match run(app.answer(request)) {
        Ok(response) => Sent::of(response, is_head),
        Err(stalled) => {
            notes.push((Level::Error, format!("the request was not answered: {stalled}")));
            Sent::status(500)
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

/// The body of `request`, read as `reading` asks, or nothing where the
/// host failed to hand it over.
fn read(request: IncomingRequest, mut reading: Reading) -> Option<Vec<u8>> {
    if reading.wanted().is_none() {
        return Some(reading.into_body());
    }
    let body = request.consume().ok()?;
    {
        let stream = body.stream().ok()?;
        while let Some(wanted) = reading.wanted() {
            match stream.blocking_read(wanted) {
                Ok(part) => reading.took(&part),
                Err(StreamError::Closed) => reading.ended(),
                Err(StreamError::LastOperationFailed(_)) => return None,
            }
        }
    }
    drop(IncomingBody::finish(body));
    Some(reading.into_body())
}

/// Hands `sent` to the host. A response the host refuses a field of is
/// sent without it; one it refuses altogether, or whose body it stops
/// taking, is lost, as the host has closed the exchange.
fn send(out: ResponseOutparam, sent: Sent) {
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
pub fn scheduled<C, E>(
    configure: fn(Config) -> Config,
    build: impl FnOnce(&Host) -> Result<App<C>, E>,
) -> Result<(), String>
where
    C: Send + Sync + 'static,
    E: Display,
{
    let mut notes = Vec::new();
    let said = ticked(configure, build, &mut notes);
    notes::write(&notes);
    said
}

/// What a tick came to, its notes kept in `notes`.
fn ticked<C, E>(
    configure: fn(Config) -> Config,
    build: impl FnOnce(&Host) -> Result<App<C>, E>,
    notes: &mut Vec<(Level, String)>,
) -> Result<(), String>
where
    C: Send + Sync + 'static,
    E: Display,
{
    let Some((host, app)) = started(configure, build, notes) else {
        return Err("the application did not start".to_owned());
    };
    let sql = host.sql();
    let polling = host.config().polling;
    let ticked = match run(tick(&sql, &SystemClock, &app, polling)) {
        Ok(ticked) => ticked,
        Err(stalled) => {
            notes.push((Level::Error, format!("the tick did not end: {stalled}")));
            return Err("the tick did not end".to_owned());
        }
    };
    notes.extend(ticked.lines().into_iter().map(|(failed, line)| {
        let level = if failed { Level::Error } else { Level::Info };
        (level, line)
    }));
    ticked.said()
}
