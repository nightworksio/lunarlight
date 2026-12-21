//! A Worker's count of the timers it set, which `lunarlight-egress`'s
//! `tests/hosted/timers.mjs` keeps for a Worker whose main module imports
//! it: what a test holds an adapter to where it must leave no timer behind,
//! as a timer forgotten keeps the isolate busy.

use std::fmt;

/// What a Worker's count of its timers says at one moment: how many it
/// set, and how many of those wait, neither cleared nor gone off.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Timers {
    set: u64,
    waiting: u64,
}

impl Timers {
    /// The count as `timers.mjs` writes it, `<set> <waiting>`, or none
    /// where `said` is not that.
    ///
    /// ```
    /// use lunarlight_testkit::hosted::Timers;
    ///
    /// assert!(Timers::read("3 1").is_some());
    /// assert!(Timers::read("3").is_none());
    /// ```
    #[must_use]
    pub fn read(said: &str) -> Option<Self> {
        let (set, waiting) = said.split_once(' ')?;
        Some(Self {
            set: set.parse().ok()?,
            waiting: waiting.parse().ok()?,
        })
    }

    /// The count as `count` hands it over, the text `timers.mjs` writes,
    /// or none where it could not be asked or is not that: `count` is the
    /// call into the Worker's JavaScript, which is all a Worker's test
    /// writes of its own.
    ///
    /// ```
    /// use lunarlight_testkit::hosted::Timers;
    ///
    /// assert_eq!(Timers::counted(|| Some("3 1".to_owned())), Timers::read("3 1"));
    /// assert_eq!(Timers::counted(|| None), None);
    /// ```
    #[must_use]
    pub fn counted(count: impl FnOnce() -> Option<String>) -> Option<Self> {
        Self::read(&count()?)
    }

    /// What is wrong with what `what` did between the count `before` it and
    /// the count `after` it, or nothing: a count that could not be read, no
    /// timer set, so the count shows nothing of it, or more timers left
    /// waiting than it found.
    ///
    /// ```
    /// use lunarlight_testkit::hosted::Timers;
    ///
    /// let (before, after) = (Timers::read("2 0"), Timers::read("3 0"));
    /// assert_eq!(Timers::left("a request", before, after), None);
    /// ```
    #[must_use]
    pub fn left(what: &str, before: Option<Self>, after: Option<Self>) -> Option<String> {
        let (Some(before), Some(after)) = (before, after) else {
            return Some(format!(
                "{what}: the Worker's timers were not counted, {} before and {} after",
                Counted(before),
                Counted(after)
            ));
        };
        if after.set <= before.set {
            return Some(format!(
                "{what} set no timer, so the count shows nothing of it: {before} before and {after} after"
            ));
        }
        (after.waiting > before.waiting)
            .then(|| format!("{what} left timers waiting: {before} before and {after} after"))
    }
}

/// The count as it is read: so many set, so many waiting.
impl fmt::Display for Timers {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} set, {} waiting", self.set, self.waiting)
    }
}

/// A count, or that there was none to read.
struct Counted(Option<Timers>);

impl fmt::Display for Counted {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.0 {
            Some(timers) => timers.fmt(f),
            None => f.write_str("none"),
        }
    }
}

#[cfg(test)]
mod tests;
