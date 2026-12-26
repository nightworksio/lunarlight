//! A port written with [`port!`](crate::port) offers every forward: a reference, a `Box`
//! and an `Arc` of it, its twin as a trait object, sendable or not, and a
//! `Box` and an `Arc` of that.

use std::future::{Future, ready};
use std::sync::{Arc, Mutex};
use std::task::Poll;

use crate::{Boxed, poll_once};

/// What a borrowed argument of a type of the caller's looks like.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Seal<'a> {
    /// What the seal is for.
    pub purpose: &'a str,
}

/// Why a note was not kept.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refused;

port! {
    /// A port with every kind of method a port has.
    pub trait Notes: Sync {
        /// What names the store, answered at once.
        fn name(&self) -> &str => name_erased;

        /// How long a note under `key` may be: a method the port provides.
        fn longest(&self, key: &str) -> usize => longest_erased {
            self.name().len().saturating_add(key.len())
        }

        /// Keeps a note, waiting for the store, and answers what it was kept as.
        ///
        /// # Errors
        ///
        /// When the store refuses it.
        fn keep(&self, key: &str, value: Vec<u8>, seal: Seal<'_>)
            -> impl Future<Output = Result<Vec<String>, Refused>> + Send => keep_boxed;

        /// Fills `into` with what is kept, and answers how much it wrote.
        fn fill(&self, into: &mut [u8]) -> impl Future<Output = usize> + Send => fill_boxed;

        /// Keeps a mark at `key`, a note of one byte, and answers what it
        /// was kept as: a waiting method the port provides.
        ///
        /// # Errors
        ///
        /// When the store refuses it.
        fn mark(&self, key: &str)
            -> impl Future<Output = Result<Vec<String>, Refused>> + Send => mark_boxed {
            self.keep(key, vec![0], Seal { purpose: "mark" })
        }
    }

    /// [`Notes`] as a trait object: every `Notes` is one.
    pub trait DynNotes;
}

port! {
    /// A port that answers at once, which needs no twin.
    pub trait Count: Sync {
        /// How many there are.
        fn count(&self) -> u64;

        /// Twice as many: a method the port provides.
        fn twice(&self) -> u64 {
            self.count().saturating_mul(2)
        }
    }
}

/// A store that notes what it was asked, and overrides the provided method.
#[derive(Default)]
struct Noted(Mutex<Vec<String>>);

impl Noted {
    fn asked(&self) -> Vec<String> {
        self.0.lock().unwrap().clone()
    }
}

impl Notes for Noted {
    fn name(&self) -> &'static str {
        "noted"
    }

    fn longest(&self, key: &str) -> usize {
        key.len().saturating_mul(10)
    }

    fn keep(
        &self,
        key: &str,
        value: Vec<u8>,
        seal: Seal<'_>,
    ) -> impl Future<Output = Result<Vec<String>, Refused>> + Send {
        if value.is_empty() {
            return ready(Err(Refused));
        }
        let note = format!("{key}={}:{}", value.len(), seal.purpose);
        let mut asked = self.0.lock().unwrap();
        asked.push(note);
        ready(Ok(asked.clone()))
    }

    fn fill(&self, into: &mut [u8]) -> impl Future<Output = usize> + Send {
        into.fill(7);
        self.0.lock().unwrap().push(format!("fill {}", into.len()));
        ready(into.len())
    }

    fn mark(&self, key: &str) -> impl Future<Output = Result<Vec<String>, Refused>> + Send {
        ready(Ok(vec![format!("marked {key}")]))
    }
}

/// A store that keeps the provided methods as the port writes them.
struct Plain;

impl Notes for Plain {
    fn name(&self) -> &'static str {
        "plain"
    }

    fn keep(
        &self,
        _: &str,
        _: Vec<u8>,
        _: Seal<'_>,
    ) -> impl Future<Output = Result<Vec<String>, Refused>> + Send {
        ready(Err(Refused))
    }

    fn fill(&self, _: &mut [u8]) -> impl Future<Output = usize> + Send {
        ready(0)
    }
}

struct Three;

impl Count for Three {
    fn count(&self) -> u64 {
        3
    }
}

struct Overridden;

impl Count for Overridden {
    fn count(&self) -> u64 {
        3
    }

    fn twice(&self) -> u64 {
        5
    }
}

/// What `future` answers: these ports answer at once.
fn polled<F: Future>(future: F) -> F::Output {
    match poll_once(future) {
        Poll::Ready(answer) => answer,
        Poll::Pending => panic!("a note is kept at once"),
    }
}

fn sendable<T: Send>(value: T) -> T {
    value
}

/// A component as one is written: generic over the port. It asks every
/// method, and moves each future across a `Send` bound on the way.
fn used(notes: &impl Notes, key: &str) -> (String, usize, Vec<String>, usize) {
    let purpose = String::from("audit");
    let kept = polled(sendable(notes.keep(
        key,
        vec![1, 2],
        Seal { purpose: &purpose },
    )));
    let mut buffer = [0; 3];
    let filled = polled(sendable(notes.fill(&mut buffer)));
    assert_eq!(buffer, [7, 7, 7]);
    let refused = polled(notes.keep(key, Vec::new(), Seal { purpose: &purpose }));
    assert_eq!(refused, Err(Refused));
    (
        notes.name().to_owned(),
        notes.longest(key),
        kept.unwrap(),
        filled,
    )
}

fn expected(times: usize) -> (String, usize, Vec<String>, usize) {
    let mut asked = Vec::new();
    for _ in 0..times {
        asked.push("k=2:audit".to_owned());
        asked.push("fill 3".to_owned());
    }
    asked.pop();
    ("noted".to_owned(), 10, asked, 3)
}

#[test]
fn a_port_is_asked_through_every_owner_of_it() {
    let noted = Arc::new(Noted::default());
    assert_eq!(used(&*noted, "k"), expected(1));
    assert_eq!(used(&&*noted, "k"), expected(2));
    assert_eq!(used(&Box::new(&*noted), "k"), expected(3));
    assert_eq!(used(&Arc::clone(&noted), "k"), expected(4));
    assert_eq!(noted.asked().len(), 8);
}

#[test]
fn a_twin_is_the_port_again() {
    let noted = Arc::new(Noted::default());
    let erased: &dyn DynNotes = &*noted;
    assert_eq!(used(&erased, "k"), expected(1));
    let boxed: Box<dyn DynNotes + '_> = Box::new(&*noted);
    assert_eq!(used(&boxed, "k"), expected(2));
    let sent: Box<dyn DynNotes + Send + '_> = Box::new(&*noted);
    assert_eq!(used(&sent, "k"), expected(3));
    let shared: Arc<dyn DynNotes + Send> = Arc::clone(&noted) as _;
    assert_eq!(used(&shared, "k"), expected(4));
    let owned = sendable(async move { shared.fill(&mut [0; 2]).await });
    assert_eq!(polled(owned), 2);
}

#[test]
fn a_twin_answers_as_the_port_it_erases() {
    let noted = Noted::default();
    let erased: &dyn DynNotes = &noted;
    assert_eq!(erased.name_erased(), "noted");
    assert_eq!(erased.longest_erased("ab"), 20);
    let purpose = "audit";
    let boxed: Boxed<'_, _> = erased.keep_boxed("k", vec![1], Seal { purpose });
    assert_eq!(polled(boxed), Ok(vec!["k=1:audit".to_owned()]));
    assert_eq!(polled(erased.fill_boxed(&mut [0; 4])), 4);
}

#[test]
fn a_provided_method_is_the_implementation_s_where_it_has_one() {
    assert_eq!(Plain.longest("ab"), 7);
    let plain: Box<dyn DynNotes> = Box::new(Plain);
    assert_eq!(plain.longest("ab"), 7);
    assert_eq!(plain.name(), "plain");
    assert_eq!(polled(plain.fill(&mut [])), 0);
    let noted: Box<dyn DynNotes> = Box::new(Noted::default());
    assert_eq!(noted.longest("ab"), 20);
    assert_eq!(Arc::new(Noted::default()).longest("ab"), 20);
}

/// What `notes` marks `k` as, asked through the port.
fn marked(notes: &impl Notes) -> Result<Vec<String>, Refused> {
    polled(sendable(notes.mark("k")))
}

#[test]
fn a_provided_waiting_method_is_the_implementation_s_where_it_has_one() {
    let kept = Noted::default();
    let mut owners: Vec<Box<dyn DynNotes + '_>> = vec![Box::new(Plain), Box::new(&kept)];
    owners.push(Box::new(Arc::new(Noted::default())));
    let answered: Vec<_> = owners.iter().map(marked).collect();
    let noted = Ok(vec!["marked k".to_owned()]);
    assert_eq!(answered, [Err(Refused), noted.clone(), noted.clone()]);
    assert_eq!(marked(&Plain), Err(Refused));
    assert_eq!(marked(&&kept), noted);
    assert_eq!(marked(&Box::new(&kept)), noted);
    let erased: &dyn DynNotes = &Plain;
    assert_eq!(polled(erased.mark_boxed("k")), Err(Refused));
    assert!(kept.asked().is_empty(), "the override is asked, not keep");
}

fn counted(count: &impl Count) -> (u64, u64) {
    (count.count(), count.twice())
}

#[test]
fn a_port_without_a_twin_is_asked_through_every_owner_of_it() {
    assert_eq!(counted(&Three), (3, 6));
    assert_eq!(counted(&&Three), (3, 6));
    assert_eq!(counted(&Box::new(Three)), (3, 6));
    assert_eq!(counted(&Arc::new(Three)), (3, 6));
    let erased: &dyn Count = &Overridden;
    assert_eq!(counted(&erased), (3, 5));
    let boxed: Box<dyn Count> = Box::new(Overridden);
    assert_eq!(counted(&boxed), (3, 5));
    let shared: Arc<dyn Count + Send> = Arc::new(Overridden);
    assert_eq!(counted(&shared), (3, 5));
}

#[test]
fn a_future_is_polled_once() {
    assert_eq!(poll_once(ready(7)), Poll::Ready(7));
    assert_eq!(poll_once(std::future::pending::<u8>()), Poll::Pending);
    let mut turned = false;
    let turn = std::future::poll_fn(|context| {
        if turned {
            return Poll::Ready(());
        }
        turned = true;
        context.waker().wake_by_ref();
        Poll::Pending
    });
    assert_eq!(poll_once(turn), Poll::Pending, "one poll, and no more");
}

port! {
    /// A connection with every kind of method a connection has.
    pub trait Line: Send {
        /// Whether it is open, answered at once.
        fn open(&self) -> bool => open_erased;

        /// How many bytes were taken in all, a method that changes it at once.
        fn taken(&mut self) -> usize => taken_erased;

        /// How much it would read into a buffer of `size`: a method the port
        /// provides.
        fn room(&self, size: usize) -> usize => room_erased {
            if self.open() { size } else { 0 }
        }

        /// Reads into `buffer`, and answers how much it read.
        fn read(&mut self, buffer: &mut [u8]) -> impl Future<Output = usize> + Send => read_boxed;

        /// Takes `bytes`, waiting for the other side, unless it is closed.
        ///
        /// # Errors
        ///
        /// Where it is closed.
        fn write(&mut self, bytes: Vec<u8>, seal: Seal<'_>)
            -> impl Future<Output = Result<(), Refused>> + Send => write_boxed;

        /// Reads into `buffer`, and answers whether it filled it: a waiting
        /// method the connection provides.
        fn filled(&mut self, buffer: &mut [u8]) -> impl Future<Output = bool> + Send => filled_boxed {
            let wanted = buffer.len();
            let read = self.read(buffer);
            async move { read.await == wanted }
        }
    }

    /// [`Line`] as a trait object: every `Line` is one.
    pub trait DynLine;
}

/// A line that hands out a count of reads, and keeps what it took.
#[derive(Default)]
struct Wire {
    reads: u8,
    took: Vec<String>,
    closed: bool,
}

impl Line for Wire {
    fn open(&self) -> bool {
        !self.closed
    }

    fn taken(&mut self) -> usize {
        self.took.len()
    }

    fn read(&mut self, buffer: &mut [u8]) -> impl Future<Output = usize> + Send {
        self.reads = self.reads.saturating_add(1);
        buffer.fill(self.reads);
        ready(buffer.len())
    }

    fn write(
        &mut self,
        bytes: Vec<u8>,
        seal: Seal<'_>,
    ) -> impl Future<Output = Result<(), Refused>> + Send {
        if self.closed {
            return ready(Err(Refused));
        }
        self.took.push(format!("{}:{}", bytes.len(), seal.purpose));
        ready(Ok(()))
    }
}

/// A connection used as a component uses one: generic over the port, every
/// method asked, each future moved across a `Send` bound.
fn spoken(line: &mut impl Line) -> (bool, usize, [u8; 2], usize) {
    let purpose = String::from("hello");
    let written = polled(sendable(
        line.write(vec![1, 2, 3], Seal { purpose: &purpose }),
    ));
    assert_eq!(written, Ok(()));
    let mut buffer = [0; 2];
    let read = polled(sendable(line.read(&mut buffer)));
    assert_eq!(read, 2);
    (line.open(), line.room(5), buffer, line.taken())
}

/// [`spoken`], over a connection the caller hands over whole.
fn held(mut line: impl Line) -> (bool, usize, [u8; 2], usize) {
    spoken(&mut line)
}

#[test]
fn a_connection_is_asked_through_every_owner_of_it() {
    let mut wire = Wire::default();
    assert_eq!(spoken(&mut wire), (true, 5, [1, 1], 1));
    assert_eq!(held(&mut wire), (true, 5, [2, 2], 2));
    assert_eq!(held(Box::new(&mut wire)), (true, 5, [3, 3], 3));
    assert_eq!(wire.took, ["3:hello", "3:hello", "3:hello"]);
    wire.closed = true;
    let refused = polled(wire.write(Vec::new(), Seal { purpose: "late" }));
    assert_eq!(refused, Err(Refused));
    assert_eq!(wire.room(5), 0);
}

/// Whether `line`, handed over whole, fills a buffer of one byte.
fn filled(mut line: impl Line) -> bool {
    polled(sendable(line.filled(&mut [0; 1])))
}

#[test]
fn a_connection_s_twin_is_the_connection_again() {
    let mut boxed: Box<dyn DynLine> = Box::new(Wire::default());
    assert_eq!(spoken(&mut boxed), (true, 5, [1, 1], 1));
    let mut shared: Box<dyn DynLine + Sync> = Box::new(Wire::default());
    assert_eq!(spoken(&mut shared), (true, 5, [1, 1], 1));
    let erased: &mut dyn DynLine = &mut *boxed;
    assert!(erased.open_erased());
    assert_eq!(erased.room_erased(4), 4);
    assert_eq!(erased.taken_erased(), 1);
    let mut buffer = [0; 3];
    let boxed_read: Boxed<'_, usize> = erased.read_boxed(&mut buffer);
    assert_eq!(polled(boxed_read), 3);
    let write = erased.write_boxed(vec![9], Seal { purpose: "again" });
    assert_eq!(polled(write), Ok(()));
    let mut whole = [0; 2];
    assert!(polled(erased.filled_boxed(&mut whole)));
    assert_eq!(whole, [3, 3]);
    let owned = sendable(async move { boxed.read(&mut [0; 4]).await });
    assert_eq!(polled(owned), 4);
    let mut wire = Wire::default();
    assert!(filled(&mut wire));
    assert!(filled(Box::new(&mut wire)));
    assert_eq!(wire.reads, 2);
}

/// Work that writes `name` down in `done` the `wakings`th time it is asked.
fn written(
    name: &'static str,
    wakings: u8,
    done: &Arc<Mutex<Vec<&'static str>>>,
) -> Boxed<'static, ()> {
    let (done, mut left) = (Arc::clone(done), wakings);
    Box::pin(std::future::poll_fn(move |_| {
        left = left.saturating_sub(1);
        if left > 0 {
            return Poll::Pending;
        }
        done.lock().unwrap().push(name);
        Poll::Ready(())
    }))
}

#[test]
fn works_done_beside_each_other_are_done_once_each_is() {
    use std::task::{Context, Waker};

    use crate::all;

    let done = Arc::new(Mutex::new(Vec::new()));
    let works = vec![
        written("slow", 2, &done),
        written("first", 1, &done),
        written("second", 1, &done),
    ];
    let mut both = Box::pin(sendable(all(works)));
    let mut context = Context::from_waker(Waker::noop());
    // What waits holds nothing after it up, and what is done is not asked
    // again.
    assert!(both.as_mut().poll(&mut context).is_pending());
    assert_eq!(*done.lock().unwrap(), ["first", "second"]);
    assert!(both.as_mut().poll(&mut context).is_ready());
    assert_eq!(*done.lock().unwrap(), ["first", "second", "slow"]);
    assert_eq!(poll_once(all(Vec::new())), Poll::Ready(()));
}

#[test]
fn the_first_of_two_futures_done_is_the_answer() {
    use crate::{Raced, first};

    let both = first(ready(1), ready("two"));
    assert_eq!(
        poll_once(both),
        Poll::Ready(Raced::One(1)),
        "one is asked first"
    );
    let other = first(std::future::pending::<u8>(), ready("two"));
    assert_eq!(poll_once(other), Poll::Ready(Raced::Other("two")));
    let neither = first(std::future::pending::<u8>(), std::future::pending::<()>());
    assert_eq!(poll_once(neither), Poll::Pending);
    let sent = sendable(first(ready(1_u8), ready(2_u8)));
    assert_eq!(polled(sent), Raced::One(1));
}
