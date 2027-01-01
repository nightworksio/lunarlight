//! The connections a native process accepts, the work it does beside
//! them, and its stop: no connection accepted after it, and the work under
//! way given its grace.

use std::future::Future;
use std::net::SocketAddr;
use std::pin::pin;
use std::sync::Arc;
use std::time::Duration;

use lunarlight_moth::{App, Hold, Level, Then};
use lunarlight_places::given_up;
use lunarlight_port::{Raced, first};
use lunarlight_stop_tokio::signalled;
use tokio::net::TcpListener;
use tokio::sync::watch;
use tokio::task::JoinSet;
use tokio::time::Instant;

use crate::connection::Serving;
use crate::connections::Terms;
#[cfg(feature = "tls")]
use crate::doors::Through;
use crate::doors::{Door, Doors, Listener};
use crate::error::HostError;
use crate::notes::{Notes, Seldom};
use crate::places::Places;
use crate::task::{isolated, stopped};
#[cfg(feature = "tls")]
use crate::tls::renewing;
use crate::wakes::Wakes;

/// How often a process asks its application for the work it does once it
/// has answered: what is due by then, such as a batch of spans whose oldest
/// has waited its most, waits no longer than this past it.
const AFTERWARDS: Duration = Duration::from_secs(1);

/// How many times an application's work once it has answered may be under way
/// at once: a round that waits, as for a mail server that does not answer,
/// holds the next one up no longer than this many.
const ROUNDS: usize = 8;

/// How long the work an application does once it has answered is given as
/// the process stops, beside what is left of its grace, after the work under
/// way is done or cut: what is held is sent then, however the grace was
/// spent.
const LAST: Duration = Duration::from_secs(5);

/// How many connections to the applications a process serves beside its own are
/// served at a time: places of their own, few as only probes and operators
/// ask them, which no client of the process's application can take.
const ASIDE: u32 = 16;

/// The work a host runs beside its connections, and how it is told to
/// stop.
pub struct Background {
    /// The scheduled jobs and the poll of the queues.
    pub tasks: JoinSet<()>,
    /// What tells them to stop.
    pub stopping: watch::Sender<bool>,
    /// Where the jobs the application's answers wake are left, which its
    /// tasks run: [`Wakes::none`] where it has no job.
    pub wakes: Wakes,
}

/// A listener on `listen`, and what is done once a signal tells the process
/// to stop.
///
/// The signals are listened for before the address is, so a process that is
/// listening is one a signal stops rather than ends.
///
/// # Errors
///
/// [`HostError::Signal`] where the signals cannot be listened for, and
/// [`HostError::Bind`] where the address cannot be.
pub async fn bound(
    listen: SocketAddr,
) -> Result<(TcpListener, impl Future<Output = ()> + Send), HostError> {
    let signalled = signalled().map_err(HostError::Signal)?;
    let listener = TcpListener::bind(listen).await.map_err(HostError::Bind)?;
    Ok((listener, signalled))
}

/// Serves `app` behind `doors`, as `serve` says, once `notes` was told
/// where each listens.
pub async fn listening<C: Send + Sync + 'static, K: Hold>(
    app: Arc<App<C, K>>,
    doors: Vec<Door<TcpListener>>,
    stop: impl Future<Output = ()>,
    background: Background,
    terms: Terms,
    notes: &Notes,
) {
    for said in doors.iter().filter_map(Door::said) {
        notes.write(Level::Info, &said);
    }
    // On the heap, as a caller awaits this within a future of its own.
    Box::pin(serve(app, doors, stop, background, terms, notes)).await;
}

/// Serves `app`, and whatever else is behind `doors`, on each connection they
/// accept, as [`Serving::carry`] says, until `stop` is done; then accepts no
/// other, asks each connection and `background` to stop, and gives them the
/// grace of `terms` to finish before they are cut. It serves as many at a time
/// as `terms` say, whichever door they came by, and [`ASIDE`] of those to an
/// application aside, and accepts the next once one of them ends.
///
/// A connection that is asked to stop answers the requests under way and
/// no other: an idle one closes at once, one in HTTP/1.1 closes after its
/// answer, and one in HTTP/2 says so to its client and finishes its
/// streams. A stream of events ends, and a WebSocket is closed with
/// `1001`, which its work hears as it next receives.
///
/// The work `app` does once it has answered is done each second, beside
/// the connections, and once more as the process stops, for all that is
/// held: after the work under way is done or its grace is spent, for what is
/// left of the grace and [`LAST`]. The work a handler leaves is started as
/// soon as it is left, and each piece the stop leaves undone is named in
/// the process's notes and told so, within [`LAST`] again. A job an answer or a
/// job woke whose instant has not come by the stop is not run: it is kept where
/// wakes outlast the process, and named in its notes otherwise.
pub(crate) async fn serve<C, K, L>(
    app: Arc<App<C, K>>,
    doors: Vec<Door<L>>,
    stop: impl Future<Output = ()>,
    mut background: Background,
    terms: Terms,
    notes: &Notes,
) where
    C: Send + Sync + 'static,
    K: Hold,
    L: Listener,
{
    let grace = terms.grace;
    let serving = Arc::new(Serving::new(
        Arc::clone(&app),
        terms,
        background.stopping.subscribe(),
        background.wakes.clone(),
        notes.clone(),
    ));
    let mut after = JoinSet::new();
    after.spawn(afterwards(
        Arc::clone(&app),
        background.stopping.subscribe(),
        notes.clone(),
    ));
    after.spawn(leftovers(
        Arc::clone(&app),
        background.stopping.subscribe(),
        notes.clone(),
    ));
    #[cfg(feature = "tls")]
    for door in &doors {
        if let Through::Tls(secured) = &door.through {
            let told = background.stopping.subscribe();
            let renewing = renewing(secured.tls.clone(), told, notes.clone());
            background.tasks.spawn(renewing);
        }
    }
    let (own, aside) = Doors::parted(doors);
    let mut accepting = JoinSet::new();
    for (doors, most) in [(own, terms.connections.most.get()), (aside, ASIDE)] {
        accepting.spawn(accepted(Arc::clone(&serving), doors, Places::new(most)));
    }
    stop.await;
    background.stopping.send_replace(true);
    let stopping = Instant::now();
    // Each stops accepting at once, and hands over the connections it has.
    let mut connections = Vec::new();
    while let Some(accepted) = accepting.join_next().await {
        connections.extend(accepted.ok());
    }
    let tasks = &mut background.tasks;
    let drained = async {
        for connections in &mut connections {
            while connections.join_next().await.is_some() {}
        }
        while tasks.join_next().await.is_some() {}
        while after.join_next().await.is_some() {}
    };
    let raced = first(drained, tokio::time::sleep(grace)).await;
    match raced {
        Raced::One(()) => notes.write(Level::Info, "stopped"),
        Raced::Other(()) => notes.write(
            Level::Warning,
            &format!(
                "stopped after {} ms of grace, cutting connections: {}, and jobs and polls: {}",
                grace.as_millis(),
                connections.iter().map(JoinSet::len).sum::<usize>(),
                background.tasks.len()
            ),
        ),
    }
    drop(connections);
    background.tasks.abort_all();
    after.abort_all();
    // The process ends once this is done, so what is held is done now,
    // whether the work under way was done or cut.
    let left = grace
        .saturating_sub(stopping.elapsed())
        .saturating_add(LAST);
    let last = first(answered(&app, Then::Stops, notes), tokio::time::sleep(left)).await;
    if let Raced::Other(()) = last {
        notes.write(
            Level::Warning,
            &format!(
                "the work after the answers was cut after {} ms",
                left.as_millis()
            ),
        );
    }
    unfinished(&app, notes).await;
    background.wakes.lost(notes);
}

/// Names each piece of work a handler of `app` left that the stop leaves
/// undone, and tells each so, within [`LAST`]: whatever gives the work back,
/// a delivery let go of, is done before the process ends.
async fn unfinished<C: Send + Sync + 'static, K: Hold>(app: &App<C, K>, notes: &Notes) {
    let unfinished = app.undone();
    for name in unfinished.names() {
        notes.write(
            Level::Warning,
            &format!("the work `{name}` a handler left was not done"),
        );
    }
    let Some(telling) = unfinished.telling() else {
        return;
    };
    if let Raced::Other(()) = first(telling, tokio::time::sleep(LAST)).await {
        notes.write(
            Level::Warning,
            &format!(
                "telling the work handlers left that it was not done was cut after {} ms",
                LAST.as_millis()
            ),
        );
    }
}

/// Accepts the connections of `doors`, each served by `serving` in one of
/// `places`, until the process stops: those still under way then, which are cut
/// as they are dropped.
async fn accepted<C, K, L>(
    serving: Arc<Serving<C, K>>,
    mut doors: Doors<L>,
    places: Places,
) -> JoinSet<()>
where
    C: Send + Sync + 'static,
    K: Hold,
    L: Listener,
{
    let mut stop = pin!(stopped(serving.told.clone()));
    let (notes, rest) = (&serving.notes, serving.terms.connections.rest);
    let unaccepted = Seldom::default();
    let mut connections = JoinSet::new();
    loop {
        // A place is taken before a connection is accepted, so one there is
        // no place for waits where it costs the process nothing.
        let taken = first(stop.as_mut(), places.next(notes)).await;
        let Raced::Other(Some(place)) = taken else {
            break;
        };
        let accepted = first(stop.as_mut(), doors.accept()).await;
        match accepted {
            Raced::One(()) => break,
            // One whose client holds as many as it may is closed as it is
            // dropped here, with nothing read of it.
            Raced::Other(Ok((stream, client, through))) => {
                if let Ok(seat) = serving.arrived(client, &through) {
                    let place = (place, seat);
                    let serving = Arc::clone(&serving);
                    connections.spawn(serving.carry(stream, client, through, place));
                }
            }
            Raced::Other(Err(error)) => {
                if let Some(count) = unaccepted.due() {
                    notes.write(
                        Level::Warning,
                        &format!("connections not accepted: {count}, the last by: {error}"),
                    );
                }
                if given_up(&error) {
                    continue;
                }
                let rested = first(stop.as_mut(), tokio::time::sleep(rest)).await;
                if let Raced::One(()) = rested {
                    break;
                }
            }
        }
        // The connections that closed are let go of as the process runs,
        // and not kept until it stops.
        while connections.try_join_next().is_some() {}
    }
    connections
}

/// Does the work `app` does once it has answered, as each [`AFTERWARDS`]
/// passes, until `told` says the process stops: what is due by then, as
/// the process goes on.
///
/// The work is asked for on a timer, not after each answer, so a process
/// that answers many requests at once sends what they kept together; and
/// once more as the process stops, by [`serve`], for all that is held.
///
/// A round is not waited for by the next, up to [`ROUNDS`] of them: a mail
/// server that hangs keeps neither the next mail nor a span waiting. Those
/// under way as the process stops are finished within its grace, and cut
/// with this.
async fn afterwards<C: Send + Sync + 'static, K: Hold>(
    app: Arc<App<C, K>>,
    told: watch::Receiver<bool>,
    notes: Notes,
) {
    let mut stop = pin!(stopped(told));
    let mut rounds = JoinSet::new();
    loop {
        if let Raced::One(()) = first(stop.as_mut(), tokio::time::sleep(AFTERWARDS)).await {
            break;
        }
        while rounds.try_join_next().is_some() {}
        if rounds.len() < ROUNDS {
            let (app, notes) = (Arc::clone(&app), notes.clone());
            rounds.spawn(async move { answered(&app, Then::Runs, &notes).await });
        }
    }
    while rounds.join_next().await.is_some() {}
}

/// Starts the work the handlers of `app` leave as soon as each is left,
/// rather than at the next [`AFTERWARDS`], until `told` says the process
/// stops: it is what a request was answered for, and is bounded by the
/// places of the application's `Later`, not by [`ROUNDS`]. Each start is a
/// task of its own, so a piece that panics ends that task alone, and is
/// noted. Those under way as the process stops are finished within its
/// grace, and cut with this.
async fn leftovers<C: Send + Sync + 'static, K: Hold>(
    app: Arc<App<C, K>>,
    told: watch::Receiver<bool>,
    notes: Notes,
) {
    let mut stop = pin!(stopped(told));
    let mut started = JoinSet::new();
    loop {
        if let Raced::One(()) = first(stop.as_mut(), app.left()).await {
            break;
        }
        while started.try_join_next().is_some() {}
        // What waited is taken as it is started; where another took it
        // first, nothing is started and the loop waits again.
        started.extend(app.leftover().map(|work| {
            let notes = notes.clone();
            async move {
                if isolated(work).await.is_none() {
                    notes.write(Level::Error, "the work a handler left stopped with a panic");
                }
            }
        }));
    }
    while started.join_next().await.is_some() {}
}

/// Does the work `app` does once it has answered, `then` saying whether the
/// process goes on, as a task of its own: work that panics ends itself
/// alone, and is noted, and the next is asked for all the same. The work
/// is asked for inside the task too, as what asks for it is a feature
/// crate's code.
async fn answered<C: Send + Sync + 'static, K: Hold>(
    app: &Arc<App<C, K>>,
    then: Then,
    notes: &Notes,
) {
    let app = Arc::clone(app);
    let done = isolated(async move {
        if let Some(work) = app.afterwards(then) {
            work.await;
        }
    })
    .await;
    if done.is_none() {
        notes.write(
            Level::Error,
            "the work after the answers stopped with a panic",
        );
    }
}

#[cfg(test)]
mod tests;
