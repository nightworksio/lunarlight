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
}

/// A store that keeps the provided method as the port writes it.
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
