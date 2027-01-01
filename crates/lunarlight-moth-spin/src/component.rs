//! A Spin component's two entries, a request of Spin's HTTP trigger and a
//! tick of its cron trigger, each answered by the application. This file
//! compiles only for a component.

use std::fmt::Display;

use lunarlight_clock::SystemClock;
use lunarlight_log::{Level, Line};
use lunarlight_moth::{App, Unserved, run};
use lunarlight_moth_wasi_http::{
    Exchange, answer, noting_panics, panicked, shipped, started as begun, worked, write,
};
use wasip2::exports::http::incoming_handler::{IncomingRequest, ResponseOutparam};

use crate::config::Config;
use crate::cron::{keep, keep_of, names, tick};
use crate::head::trusted;
use crate::host::Host;
use crate::start::{configured, runs};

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
    noting_panics();
    let host = match configured(configure) {
        Ok(config) => Host::open(config),
        Err(fault) => {
            let line = format!("the configuration could not be read: {fault}");
            notes.push(shipped(Level::Error, &line));
            return Err(Unserved::Unbuilt);
        }
    };
    let built = build(&host).map(|app| host.readied(app));
    let app = begun(built, runs(), notes, panicked)?;
    // The job the work a handler or a job left wakes is kept for a tick, as
    // that of an answer is, before the instance ends.
    let (sql, jobs) = (host.sql(), names(&app));
    app.waking_left(move |wake| {
        let (sql, jobs) = (sql.clone(), jobs.clone());
        Box::pin(async move {
            if let Err(broke) = keep_of(&sql, &SystemClock, &jobs, &wake).await {
                let line = shipped(Level::Error, &broke.to_string());
                write(std::io::stderr(), &[line]);
            }
        })
    });
    Ok((host, app))
}

/// Answers `request`, which Spin's HTTP trigger hands over, with what the
/// application `build` makes answers, configured by `configure`, as any
/// host of `wasi:http` answers one; Spin names the client in a header of
/// its own.
///
/// A component that cannot answer is answered as `Unserved` says, and
/// writes why to its log: `503` where its application could not be built
/// or did not start, `400` where the request is no HTTP request, and
/// `500` where its start or its answer waited. Once the answer is sent,
/// the work no request waits for is done, all that is held of it.
///
/// A job the answer wakes is kept in the database before the answer is sent,
/// for a tick of the cron trigger to run.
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
    let exchange = match started(configure, build, &mut notes) {
        Ok((host, app)) => {
            let mut exchange = answer(app, request, &trusted(), &mut notes);
            exchange.woken(|app, wake| {
                let sql = host.sql();
                let line = match run(keep(&sql, &SystemClock, app, wake)) {
                    Ok(Ok(())) => return,
                    Ok(Err(broke)) => broke.to_string(),
                    Err(stalled) => format!("the wake of a job was not kept: {stalled}"),
                };
                notes.push(app.host_line(Level::Error, &line));
            });
            exchange
        }
        Err(unserved) => Exchange::unserved(unserved),
    };
    write(std::io::stderr(), &notes);
    exchange.send(out);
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
    write(std::io::stderr(), &notes);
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
