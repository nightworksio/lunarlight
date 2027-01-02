//! An application with its context's type forgotten, as a host over Fetch
//! keeps the one it serves.

use std::time::{Duration, SystemTime};

use http::request::Parts;
use lunarlight_clock::DynTimer;
use lunarlight_log::{Level, Line};
use lunarlight_moth::handover::{Handed, HostBody};
use lunarlight_moth::{
    App, BodySource, Hold, JobError, Refusal, Runs, StreamBounds, Taken, Then, Unread, Wake,
};
use lunarlight_port::Boxed;
use lunarlight_schedule::When;

/// What a host over Fetch runs of an application beside its requests: its
/// scheduled jobs, by a call of the host's, and the work it does once it has
/// answered, through the `waitUntil` it is handed. It reads a body and sends
/// an answer as the application asks for the one and writes the other.
///
/// Where the runtime `packs` what it sends by the client's `Accept-Encoding`,
/// the application packs nothing: such a runtime rewrites that header before
/// the application reads it, so what the application read is no client's
/// word. Elsewhere the application packs its own, and a runtime that would
/// pack it again is told it did.
pub fn runs(packs: bool) -> Runs {
    let runs = Runs::nothing().jobs().afterwards().streams();
    if packs { runs.packs() } else { runs }
}

/// What lets a request open a connection the host holds, once the
/// application's admissions put who sent it beside it.
pub type Admits<'a> = &'a (dyn Fn(&Parts) -> Result<(), Refusal> + Sync);

/// A request's body as the runtime holds it, its kind forgotten as the
/// application's is: the code that takes an event hands over one kind of
/// body, whatever the application, and the application says how it is read.
pub trait DynHostBody {
    /// The body read into `taken`, as far as the application reads one, or
    /// why it could not be, as [`HostBody::whole`] says.
    fn whole(self: Box<Self>, taken: Taken) -> Boxed<'static, Result<Vec<u8>, Unread>>;

    /// The body, unread, for its handler to ask for piece by piece.
    fn pieces(self: Box<Self>) -> Box<dyn BodySource>;
}

/// A body whose kind is forgotten, handed to the application as any host's.
struct Forgotten(Box<dyn DynHostBody>);

impl HostBody for Forgotten {
    type Pieces = Box<dyn BodySource>;

    fn whole(self, taken: Taken) -> impl Future<Output = Result<Vec<u8>, Unread>> + Send {
        self.0.whole(taken)
    }

    fn pieces(self) -> Box<dyn BodySource> {
        self.0.pieces()
    }
}

/// A job of the application, as a host that keeps its own timer reads it.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Job {
    /// Its name, which the host fires it by.
    pub name: String,
    /// How long there is between two of its instants, where it fires every
    /// so many minutes: what a host runs it by with `setInterval`. A job of
    /// a cron expression has none, as its instants are a zone's wall
    /// clock's, and is run at each instant [`Answering::next_due`] names;
    /// nor has a job of a moment, which is run as [`Answering::moment`]
    /// names.
    pub every: Option<Duration>,
}

/// What a host over Fetch asks of its application: a request answered, its
/// body read as the application reads it, its jobs listed, due and fired,
/// the work it does once it has answered, and a line of the host's own
/// through its redactor.
///
/// A host keeps one application for all its events, and the code that takes
/// an event is no generic of the application's context, as the runtime calls
/// it by a name of its own. A host built over this one, as a Worker's is,
/// asks this of its own application beside what it asks of its own.
pub trait Answering {
    /// The most bytes of a body it reads, where its body limit is on.
    fn most_body(&self) -> Option<usize>;

    /// What a body is held to as it is read, the time it may take among it:
    /// a client that sends its body slower is answered `408`, as on every
    /// other host, and holds no request open for as long as it likes.
    fn most_read(&self) -> StreamBounds;

    /// A line of the host's own, `text` at `level`, through the
    /// application's redactor.
    fn host_line(&self, level: Level, text: &str) -> Line;

    /// The application's answer to the request of `head`, whose body the
    /// runtime holds as `body`: read whole, or asked for piece by piece
    /// within its time by `timer`, as the application reads it, and let in
    /// by `admits`, where there is one, as `App::answer_from` says.
    fn answer_from<'a>(
        &'a self,
        head: Parts,
        body: Box<dyn DynHostBody>,
        timer: Box<dyn DynTimer + Send>,
        admits: Option<Admits<'a>>,
    ) -> Boxed<'a, Handed>;

    /// Its jobs, those of a schedule in the order they were added and then
    /// those of a moment.
    fn jobs(&self) -> Vec<Job>;

    /// The names of its jobs of a moment, as `App::moments` lists them.
    fn moments(&self) -> Vec<String>;

    /// The moment its job `name` is next to run at, as `App::moment` asks
    /// the application for it.
    fn moment(&self, name: &str) -> Boxed<'static, Option<SystemTime>>;

    /// Each of its jobs of a moment whose moment has come by `now`, with that
    /// moment, as `App::moments_due` says.
    fn moments_due(&self, now: SystemTime) -> Boxed<'static, Vec<(String, SystemTime)>>;

    /// Each job due after `after` and no later than `until`, by its name,
    /// with the instant it is due at, in the order they are due.
    fn due(&self, after: SystemTime, until: SystemTime) -> Vec<(String, SystemTime)>;

    /// The job due first after `after`, and its instant.
    fn next_due(&self, after: SystemTime) -> Option<(String, SystemTime)>;

    /// The run of the job `name` for the instant `due`, and the job it wakes,
    /// where it wakes one.
    fn fire(&self, name: &str, due: SystemTime) -> Boxed<'static, Result<Option<Wake>, JobError>>;

    /// The work it does once it has answered, `then` saying whether the
    /// host goes on once it is done.
    fn afterwards(&self, then: Then) -> Option<Boxed<'static, ()>>;
}

impl<C: Send + Sync + 'static, K: Hold> Answering for App<C, K> {
    fn most_body(&self) -> Option<usize> {
        App::most_body(self)
    }

    fn most_read(&self) -> StreamBounds {
        App::most_read(self)
    }

    fn host_line(&self, level: Level, text: &str) -> Line {
        App::host_line(self, level, text)
    }

    fn answer_from<'a>(
        &'a self,
        head: Parts,
        body: Box<dyn DynHostBody>,
        timer: Box<dyn DynTimer + Send>,
        admits: Option<Admits<'a>>,
    ) -> Boxed<'a, Handed> {
        Box::pin(App::answer_from(self, head, Forgotten(body), timer, admits))
    }

    fn jobs(&self) -> Vec<Job> {
        let scheduled = App::jobs(self).map(|(name, when)| Job {
            name: name.to_owned(),
            every: period(when),
        });
        let moments = App::moments(self).map(|name| Job {
            name: name.to_owned(),
            every: None,
        });
        scheduled.chain(moments).collect()
    }

    fn moments(&self) -> Vec<String> {
        App::moments(self).map(str::to_owned).collect()
    }

    fn moment(&self, name: &str) -> Boxed<'static, Option<SystemTime>> {
        Box::pin(App::moment(self, name))
    }

    fn moments_due(&self, now: SystemTime) -> Boxed<'static, Vec<(String, SystemTime)>> {
        Box::pin(App::moments_due(self, now))
    }

    fn due(&self, after: SystemTime, until: SystemTime) -> Vec<(String, SystemTime)> {
        App::due(self, after, until)
            .into_iter()
            .map(|(name, at)| (name.to_owned(), at))
            .collect()
    }

    fn next_due(&self, after: SystemTime) -> Option<(String, SystemTime)> {
        App::next_due(self, after).map(|(name, at)| (name.to_owned(), at))
    }

    fn fire(&self, name: &str, due: SystemTime) -> Boxed<'static, Result<Option<Wake>, JobError>> {
        Box::pin(App::fire(self, name, due))
    }

    fn afterwards(&self, then: Then) -> Option<Boxed<'static, ()>> {
        App::afterwards(self, then)
    }
}

/// How long there is between two instants of `when`, where it fires every
/// so many minutes.
fn period(when: &When) -> Option<Duration> {
    match when {
        When::Every(interval) => Some(Duration::from_secs(
            u64::from(interval.in_minutes()).saturating_mul(60),
        )),
        _ => None,
    }
}

#[cfg(test)]
mod tests;
