//! The client whose request is being answered, told more as the work goes on.

use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};

use lunarlight_mcp::{List, Server, Ticket};
use tokio::sync::{Notify, mpsc};

use crate::note::{Note, Noting, hand};

/// How far a request has come, on its way to the client.
#[derive(Debug, PartialEq)]
pub(crate) struct Told {
    pub(crate) ticket: Ticket,
    pub(crate) progress: f64,
    pub(crate) total: Option<f64>,
    pub(crate) message: Option<String>,
}

/// The server as it is offered at the moment, and the lists of it that
/// changed and whose client was not told yet.
pub(crate) struct Offered {
    held: Mutex<Held>,
    /// Woken where a list changed.
    pub(crate) changed: Notify,
}

/// What is offered.
struct Held {
    server: Arc<Server>,
    lists: Vec<List>,
}

impl Offered {
    /// `server`, none of whose lists changed yet.
    pub(crate) fn new(server: Server) -> Self {
        Self {
            held: Mutex::new(Held {
                server: Arc::new(server),
                lists: Vec::new(),
            }),
            changed: Notify::new(),
        }
    }

    /// Does `work` with what is held. Nothing panics while it is held, so a
    /// lock that was poisoned holds what is whole.
    fn with<T>(&self, work: impl FnOnce(&mut Held) -> T) -> T {
        work(&mut self.held.lock().unwrap_or_else(PoisonError::into_inner))
    }

    /// The server as it is.
    pub(crate) fn server(&self) -> Arc<Server> {
        self.with(|held| Arc::clone(&held.server))
    }

    /// The lists that changed, each once. Whoever takes them tells of them.
    pub(crate) fn lists(&self) -> Vec<List> {
        self.with(|held| std::mem::take(&mut held.lists))
    }

    /// Offers `server` from here on, whose `list` changed.
    pub(crate) fn change(&self, list: List, server: Server) {
        self.with(|held| {
            held.server = Arc::new(server);
            if !held.lists.contains(&list) {
                held.lists.push(list);
            }
        });
        self.changed.notify_one();
    }
}

/// The client whose request is being answered: what the work of a request
/// tells it before the answer.
///
/// It may be cloned and kept. Once its request was answered or cancelled,
/// [`progress`](Self::progress) says nothing, and
/// [`changed`](Self::changed) goes on.
#[derive(Clone)]
pub struct Caller {
    ticket: Ticket,
    wants: bool,
    telling: mpsc::Sender<Told>,
    offered: Arc<Offered>,
    noting: Noting,
}

/// Whether its client is told how far the request has come.
impl fmt::Debug for Caller {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Caller")
            .field("wants_progress", &self.wants)
            .finish_non_exhaustive()
    }
}

impl Caller {
    /// The client of the request `ticket`, which `wants` its progress told
    /// through `telling`, of a server that is `offered`, and whose program
    /// takes notes by `noting`.
    pub(crate) const fn new(
        ticket: Ticket,
        wants: bool,
        telling: mpsc::Sender<Told>,
        offered: Arc<Offered>,
        noting: Noting,
    ) -> Self {
        Self {
            ticket,
            wants,
            telling,
            offered,
            noting,
        }
    }

    /// Whether the client asked to be told how far the request has come, for
    /// work that costs something to measure.
    #[must_use]
    pub const fn wants_progress(&self) -> bool {
        self.wants
    }

    /// Tells the client that the request has come as far as `progress`, of
    /// `total` where that is known, with `message` for a person to read.
    ///
    /// It never waits. Where the client did not ask, it is passed over, and
    /// so is what is not above the last told, as the protocol has it rise,
    /// and what a client reads too slowly to be sent: the next says more.
    pub fn progress(&self, progress: f64, total: Option<f64>, message: Option<&str>) {
        if self.wants {
            let told = Told {
                ticket: self.ticket,
                progress,
                total,
                message: message.map(str::to_owned),
            };
            self.telling.try_send(told).ok();
        }
    }

    /// Hands `note` to the program's log, as [`Serve::noting`] says, and tells
    /// the client nothing: why the work failed, most often, where the client is
    /// told only that it did.
    ///
    /// [`Serve::noting`]: crate::Serve::noting
    pub fn note(&self, note: &Note) {
        hand(&self.noting, note);
    }

    /// Offers `server` from here on, and tells the client that `list` of it
    /// changed.
    ///
    /// What is read after this is answered by `server`, and what is under way
    /// is answered as the server it was asked of has it. A client that reads
    /// slowly is told once of several changes to one list, and one that has
    /// not said it is ready yet is told once it has.
    ///
    /// A client is told only by a server that is
    /// [`changing`](Server::changing), as the greeting says it. One of
    /// `2026-07-28`, which is not greeted, is never told, and goes by how long
    /// it may keep a list ([`fresh_for`](Server::fresh_for)). How long a
    /// line may be stays what the server it was begun with says.
    pub fn changed(&self, list: List, server: Server) {
        self.offered.change(list, server);
    }
}

#[cfg(test)]
mod tests {
    use lunarlight_mcp::{Info, Limits};

    use super::*;

    fn server() -> Server {
        Server::new(Info::new("acme", "1"), Limits::new())
    }

    /// A program that takes no note.
    fn unnoted() -> Noting {
        Arc::new(|_: &Note| {})
    }

    #[test]
    fn a_note_of_the_work_reaches_the_program_and_one_it_panics_on_is_lost() {
        let kept = Arc::new(Mutex::new(Vec::new()));
        let notes = Arc::clone(&kept);
        let noting: Noting = Arc::new(move |note: &Note| {
            assert_ne!(note.kind(), "cut", "asked to");
            notes.lock().unwrap().push(note.clone());
        });
        let (telling, _told) = mpsc::channel(1);
        let offered = Arc::new(Offered::new(server()));
        let caller = Caller::new(Ticket::of(1), false, telling, offered, noting);
        let what = "the tool `forecast`".to_owned();
        let panicked = Note::Panicked { what };
        caller.note(&Note::Cut { requests: 1 });
        caller.note(&panicked);
        assert_eq!(*kept.lock().unwrap(), [panicked]);
    }

    #[test]
    fn progress_is_sent_where_it_was_asked_for_and_there_is_room() {
        let offered = Arc::new(Offered::new(server()));
        let (telling, mut told) = mpsc::channel(1);
        let caller = |wants| {
            let (telling, offered) = (telling.clone(), Arc::clone(&offered));
            Caller::new(Ticket::of(7), wants, telling, offered, unnoted())
        };
        let unasked = caller(false);
        assert!(!unasked.wants_progress());
        unasked.progress(1.0, None, None);
        assert!(told.try_recv().is_err());
        let asked = caller(true);
        assert!(asked.wants_progress());
        asked.progress(1.0, Some(2.0), Some("half"));
        asked.progress(2.0, None, None);
        let first = Told {
            ticket: Ticket::of(7),
            progress: 1.0,
            total: Some(2.0),
            message: Some("half".to_owned()),
        };
        assert_eq!(told.try_recv(), Ok(first));
        assert!(told.try_recv().is_err(), "there was no room for the second");
        assert_eq!(format!("{asked:?}"), "Caller { wants_progress: true, .. }");
    }

    #[test]
    fn a_list_that_changed_twice_is_told_of_once_and_the_newest_server_offered() {
        let offered = Arc::new(Offered::new(server()));
        let (telling, _told) = mpsc::channel(1);
        let caller = Caller::new(
            Ticket::of(1),
            false,
            telling,
            Arc::clone(&offered),
            unnoted(),
        );
        assert_eq!(offered.lists().len(), 0);
        let before = offered.server();
        caller.changed(List::Tools, server());
        caller.changed(List::Prompts, server());
        let between = offered.server();
        caller.changed(List::Tools, server());
        assert_eq!(offered.lists(), [List::Tools, List::Prompts]);
        assert_eq!(offered.lists().len(), 0);
        assert!(!Arc::ptr_eq(&before, &between));
        assert!(!Arc::ptr_eq(&between, &offered.server()));
    }
}
