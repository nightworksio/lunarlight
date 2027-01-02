//! Which rows of a list are chosen: one, or several.

use std::ops::Range;

use super::{List, Walked, Walks};
use crate::Step;

impl List {
    /// With several rows chosen at a time, each by [`toggle`](Self::toggle)
    /// and those a person walks over with Shift by
    /// [`step_choosing`](Self::step_choosing).
    #[must_use]
    pub const fn several(mut self) -> Self {
        self.several = true;
        self
    }

    /// Chooses the row `key` and no other, or none. It may be a row that is
    /// not in the list for now, as a filter may have taken it out.
    pub fn choose(&mut self, key: Option<&str>) {
        self.began = None;
        self.walks = Walks::default();
        self.chosen = key.map(str::to_owned).into_iter().collect();
    }

    /// Chooses the row `key`, or lets go of it where it is chosen, as the
    /// space bar does on it. The others stay as they are where several may
    /// be chosen, and are let go of where one may.
    pub fn toggle(&mut self, key: &str) {
        if !self.several {
            let chosen = self.is_chosen(key);
            self.choose((!chosen).then_some(key));
            return;
        }
        self.keep();
        if !self.chosen.remove(key) {
            self.chosen.insert(key.to_owned());
        }
    }

    /// Whether the row `key` is chosen, be it in the list or filtered out.
    #[must_use]
    pub fn is_chosen(&self, key: &str) -> bool {
        let walked = |at| {
            let walking = self.walked().is_some_and(|walk| walk.contains(&at));
            walking || self.walks.has(at)
        };
        self.chosen.contains(key) || self.place(key).is_some_and(walked)
    }

    /// The rows that are chosen, in the order of the list. One that a filter
    /// took out is not among them, so that what is done with all of them is
    /// done with none that a person does not find there.
    #[must_use]
    pub fn chosen(&self) -> Vec<&str> {
        let keys = self.keys.iter().map(String::as_str);
        keys.filter(|key| self.is_chosen(key)).collect()
    }

    /// Takes `step` as [`step`](Self::step) does and chooses the rows it
    /// walks over, as Shift with an arrow does: those from the row that was
    /// active as Shift was first held to the one come to. A step back lets
    /// go of what the last one chose, and what was chosen before stays.
    ///
    /// Choosing begins anew once the list is walked without it. Where one
    /// row may be chosen, it is the one come to.
    pub fn step_choosing(&mut self, step: Step, page: u32) -> Walked {
        let Some(at) = self.leads(step, page) else {
            return Walked::Past(step.towards());
        };
        if self.several {
            self.began = self.began.or(self.active).or(Some(at));
            return Walked::of(step, self.arrive(at));
        }
        let moved = self.arrive(at);
        self.choose(moved.as_ref().map(|to| to.key.as_str()));
        Walked::of(step, moved)
    }

    /// The places of the rows that the person is walking over with Shift.
    fn walked(&self) -> Option<Range<usize>> {
        let (began, active) = self.began.zip(self.active)?;
        Some(began.min(active)..began.max(active).saturating_add(1))
    }

    /// Keeps the rows that Shift walked over chosen, whatever is active from
    /// here on. They are held by their places, so that it takes as long
    /// whatever was walked over.
    pub(super) fn settle(&mut self) {
        if let Some(walk) = self.walked() {
            self.walks.add(walk);
        }
        self.began = None;
    }

    /// Keeps the rows that Shift walked over chosen by their keys, which hold
    /// where the places do not: as the rows change, and as one of them is let
    /// go of.
    pub(super) fn keep(&mut self) {
        self.settle();
        for walk in self.walks.take() {
            let walked = self.keys.get(walk).unwrap_or_default();
            self.chosen.extend(walked.iter().cloned());
        }
    }
}
