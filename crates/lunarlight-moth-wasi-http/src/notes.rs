//! What a host of `wasi:http` says of itself: that the application could
//! not be built, that a request could not be answered, that the work after
//! an answer was cut. Each line passes through a redactor before it is written, as each
//! line an application logs does, since a fault's own words may quote
//! whatever it connects to: the application's, by `App::host_line`, where
//! the host holds it, and one of the rules that ship where it does not.

use std::fmt::Display;
use std::io::Write;

use lunarlight_log::{Level, Line, Log, LogForm, LogLines};
use lunarlight_moth::{App, Runs, Unserved, host_line, run};
use lunarlight_redact::Redactor;

/// The host's line of `text` at `level`, through a redactor of the rules
/// that ship: one written where the host holds no application whose
/// redactor it would pass through. The redactor is built only for such a
/// line, as building it compiles its rules.
#[must_use]
pub fn shipped(level: Level, text: &str) -> Line {
    host_line(Redactor::builder().build().ok().as_ref(), level, text)
}

/// Writes each of `lines` to `out`, the component's standard error, which
/// its host keeps in its log, in the form a host's `log` writes the
/// application's in: an object of JSON on a line of its own.
pub fn write(out: impl Write + Send, lines: &[Line]) {
    let log = LogLines::new(LogForm::Json, out);
    for line in lines {
        log.write(line);
    }
}

/// The application `built` is, started with what its host `runs`, or why
/// there is none, with what was noted of it in `notes`.
///
/// It is `Unbuilt` where it could not be built, `Unstarted` where its start
/// failed, and `Waited` where its start waited for what nothing in the
/// component wakes, as a component has no executor. Once it started, a
/// panic passes through its redactor to `panicked`, which a component hands
/// as `panicked` of this crate, unless it keeps its own hook.
///
/// # Errors
///
/// The [`Unserved`] the request is answered as, where there is no
/// application to answer it.
pub fn started<C, E>(
    built: Result<App<C>, E>,
    runs: Runs,
    notes: &mut Vec<Line>,
    panicked: impl Fn(&Line) + Send + Sync + 'static,
) -> Result<App<C>, Unserved>
where
    C: Send + Sync + 'static,
    E: Display,
{
    let app = match built {
        Ok(app) => app,
        Err(fault) => {
            let line = format!("{}: {fault}", Unserved::Unbuilt);
            notes.push(shipped(Level::Error, &line));
            return Err(Unserved::Unbuilt);
        }
    };
    match run(app.start(runs)) {
        Ok(Ok(app)) => {
            app.note_panics(panicked);
            Ok(app)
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

/// Does the work `app` does once it has answered, all that is held of it,
/// as the instance ends once its entry returns; and answers the line that
/// says it was cut: work that waits for what never comes is dropped where it
/// waits, and only what it was sending is counted by what sends it.
#[must_use]
pub fn worked<C: Send + Sync + 'static>(app: &App<C>) -> Option<Line> {
    let stalled = run(app.afterwards(lunarlight_moth::Then::Stops)?).err()?;
    let line = format!("the work after an answer was cut: {stalled}");
    Some(app.host_line(Level::Error, &line))
}

/// Names each piece of work a handler of `app` left that the instance's end
/// leaves undone, as the work after its answer was cut where it waited, and
/// tells each so, all of it done now as the instance ends once its entry
/// returns: the lines that say so, none where every piece was done.
#[must_use]
pub fn unfinished<C: Send + Sync + 'static>(app: &App<C>) -> Vec<Line> {
    let unfinished = app.undone();
    let mut lines: Vec<Line> = unfinished
        .names()
        .iter()
        .map(|name| {
            let line = format!("the work `{name}` a handler left was not done");
            app.host_line(Level::Warning, &line)
        })
        .collect();
    if let Some(Err(stalled)) = unfinished.telling().map(run) {
        let line =
            format!("telling the work handlers left that it was not done was cut: {stalled}");
        lines.push(app.host_line(Level::Error, &line));
    }
    lines
}

#[cfg(test)]
mod tests;
