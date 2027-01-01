//! What a value holds that is no part of its JSON, each at the place the
//! JSON names it by. It is built for a test on the host as well, where there
//! is no handle of a component host's to write.

use std::cell::RefCell;
use std::rc::Rc;

/// What the value being written, or the answer being read, has beside its
/// JSON: serde hands a field's writer nothing but the field, so each puts
/// what it holds here, and writes the place it was given.
///
/// A place is given for what is put there and for nothing else, so a field
/// written twice is beside the JSON twice, and named right both times.
pub(crate) struct Places<T>(RefCell<Vec<Rc<T>>>);

impl<T> Places<T> {
    /// With nothing in them.
    pub(crate) const fn new() -> Self {
        Self(RefCell::new(Vec::new()))
    }

    /// The place `held` is put at: the next.
    pub(crate) fn place(&self, held: Rc<T>) -> usize {
        let mut placed = self.0.borrow_mut();
        let place = placed.len();
        placed.push(held);
        place
    }

    /// What is at `place`, where something is.
    pub(crate) fn at(&self, place: usize) -> Option<Rc<T>> {
        self.0.borrow().get(place).map(Rc::clone)
    }

    /// What `run` answers with `beside` at the places from the first, and
    /// nothing of any other value's, and what is at them after it.
    ///
    /// A value written while another is has places of its own, and leaves
    /// the other's as they were: cleared, the other would go on from the
    /// first place again, and name a secret that is not its own.
    pub(crate) fn within<R>(&self, beside: Vec<Rc<T>>, run: impl FnOnce() -> R) -> (R, Vec<Rc<T>>) {
        let outer = self.0.replace(beside);
        let answer = run();
        (answer, self.0.replace(outer))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What `placed` holds, in the order of the places.
    fn values(placed: &[Rc<&'static str>]) -> Vec<&'static str> {
        placed.iter().map(|held| **held).collect()
    }

    #[test]
    fn each_is_at_the_place_it_was_given_and_written_twice_is_there_twice() {
        let places = Places::new();
        let (given, lent) = places.within(Vec::new(), || {
            ["a", "b", "a"].map(|held| places.place(Rc::new(held)))
        });
        assert_eq!(given, [0, 1, 2]);
        assert_eq!(values(&lent), ["a", "b", "a"]);
        // Nothing is kept once the value is written.
        assert!(places.at(0).is_none());
    }

    #[test]
    fn an_answer_reads_what_is_beside_it_alone() {
        let places = Places::new();
        let beside = vec![Rc::new("a"), Rc::new("b")];
        let (read, left) = places.within(beside, || {
            [2, 1, 0].map(|place| places.at(place).map(|held| *held))
        });
        assert_eq!(read, [None, Some("b"), Some("a")]);
        assert_eq!(values(&left), ["a", "b"]);
        assert!(places.at(0).is_none());
    }

    #[test]
    fn a_value_written_while_another_is_moves_none_of_the_others_places() {
        let places = Places::new();
        let ((first, inner, last), outer) = places.within(Vec::new(), || {
            let first = places.place(Rc::new("outer"));
            let inner = places.within(Vec::new(), || places.place(Rc::new("inner")));
            (first, inner, places.place(Rc::new("last")))
        });
        assert_eq!((first, inner.0, last), (0, 0, 1));
        assert_eq!(values(&inner.1), ["inner"]);
        assert_eq!(values(&outer), ["outer", "last"]);
    }
}
