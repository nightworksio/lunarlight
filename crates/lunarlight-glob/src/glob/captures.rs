//! What each wildcard of a glob took of a path it matches.
//!
//! The path is walked once, as [`Glob::matches`] walks it, keeping every
//! place in the glob the path so far can have reached, and each place
//! carries the trail that led there: where the path stood each time it
//! reached a place at which a wildcard starts or ends. Of two trails that
//! reach one place, the one that gave the wildcards before it the shortest
//! texts, the first from the left, is kept, and the other has no future the
//! first has not: what is left of the glob takes what is left of the path
//! alike from both. So the walk never backtracks, and the trail that reaches
//! the end is the match in which each wildcard, the first first, takes as
//! little as the rest of the glob lets it.
//!
//! A named slot is the exception: whether it may end where it does depends
//! on where it started, which the caller's predicate is asked of, so a slot
//! keeps a place for each byte it may have started at, up to its bound. A
//! word is not: whether it ends where it does is told by the character
//! after it alone, so it keeps two places, one before it has taken a
//! character and one after, and costs what a `*` costs.

use std::collections::HashSet;
use std::ops::Range;
use std::rc::Rc;

use super::{Glob, SLASH, Token, in_word, stays_below};

/// What a wildcard of a glob is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Wildcard<'a> {
    /// `*`, a run of stars, and `**` where it is no deep segment.
    Star,
    /// `?`.
    One,
    /// A class, such as `[a-z]`, with [`Options::classes`](crate::Options::classes).
    Class,
    /// A deep segment, `**` alone, which takes any number of segments: a
    /// `**/` takes each with the `/` after it, so that its text is what
    /// stands in its place, none at all among them.
    Deep,
    /// A named slot, `{name}`, or a word, `{name:word}`, with
    /// [`Options::slots`](crate::Options::slots), with its name.
    Slot(&'a str),
}

/// What one wildcard of a glob took of a path.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Capture<'a> {
    wildcard: Wildcard<'a>,
    text: &'a str,
    start: usize,
}

impl<'a> Capture<'a> {
    /// The wildcard that took it.
    #[must_use]
    pub const fn wildcard(&self) -> Wildcard<'a> {
        self.wildcard
    }

    /// What it took, which may be nothing.
    #[must_use]
    pub const fn as_str(&self) -> &'a str {
        self.text
    }

    /// Where in the path what it took is, in bytes.
    #[must_use]
    pub const fn range(&self) -> Range<usize> {
        self.start..self.start.saturating_add(self.text.len())
    }
}

/// What a named slot would take of a path, which the predicate of
/// [`Glob::captures_with`] is asked of: the slot's name, the text, where in
/// the path it is, and what of the path follows it, so that a caller may
/// hold a slot to what stands after it as well as to what it takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Candidate<'a> {
    name: &'a str,
    text: &'a str,
    start: usize,
    after: &'a str,
}

impl<'a> Candidate<'a> {
    /// The name of the slot.
    #[must_use]
    pub const fn name(&self) -> &'a str {
        self.name
    }

    /// What the slot would take, which may be nothing.
    #[must_use]
    pub const fn as_str(&self) -> &'a str {
        self.text
    }

    /// Where in the path what it would take is, in bytes.
    #[must_use]
    pub const fn range(&self) -> Range<usize> {
        self.start..self.start.saturating_add(self.text.len())
    }

    /// The rest of the path after it, which the rest of the glob is to
    /// take: empty where the slot would take the path to its end.
    #[must_use]
    pub const fn after(&self) -> &'a str {
        self.after
    }
}

/// What each wildcard of a glob took of a path it matches, in the order the
/// glob writes them: [`Glob::captures`].
///
/// A glob and a path name files, never a secret, so it shows what it holds.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Captures<'a> {
    taken: Vec<Capture<'a>>,
}

impl<'a> Captures<'a> {
    /// How many wildcards the glob has.
    #[must_use]
    pub fn len(&self) -> usize {
        self.taken.len()
    }

    /// Whether the glob has no wildcard.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.taken.is_empty()
    }

    /// What the wildcard at `at` took, the first at `0`.
    #[must_use]
    pub fn get(&self, at: usize) -> Option<Capture<'a>> {
        self.taken.get(at).copied()
    }

    /// What each wildcard took, the first first.
    pub fn iter(&self) -> impl Iterator<Item = Capture<'a>> + '_ {
        self.taken.iter().copied()
    }

    /// What the first slot named `name` took.
    #[must_use]
    pub fn named(&self, name: &str) -> Option<&'a str> {
        self.iter()
            .find(|capture| capture.wildcard == Wildcard::Slot(name))
            .map(|capture| capture.text)
    }
}

impl Glob {
    /// What each wildcard took of `path`, where the whole of it matches, as
    /// [`Glob::matches`] says: each wildcard, the first first, takes as
    /// little as the rest of the glob lets it, so `*.*` over `a.b.c` takes
    /// `a` and `b.c`, and `**/*.md` over `docs/a.md` takes `docs/` and `a`.
    ///
    /// A named slot takes what a `*` would; [`Glob::captures_with`] asks a
    /// predicate of it. A word takes the whole run up to white space, a `/`
    /// over paths, or the end.
    #[must_use]
    pub fn captures<'a>(&'a self, path: &'a str) -> Option<Captures<'a>> {
        self.captures_with(path, |_| true)
    }

    /// What each wildcard took of `path`, as [`Glob::captures`] says, where
    /// each named slot takes only a text that `accepts` accepts, asked with
    /// a [`Candidate`]: the slot's name, the text, and what of the path
    /// follows it. `lang/{locale}/*.php` matches `lang/nl/auth.php` where
    /// `accepts` takes `nl` for `locale`, and `{locale}.*` over
    /// `pt.BR.json`, where `pt` is no language the predicate knows and
    /// `pt.BR` is not either, takes nothing. A slot is tried from its
    /// shortest text on, so a predicate that takes a run only where white
    /// space or the end follows it has the slot take the whole run.
    ///
    /// A word is never asked: it takes the whole run up to white space, a
    /// `/` over paths, or the end, whatever `accepts` would say.
    ///
    /// It walks the path once, never backtracking, so it takes time in
    /// proportion to the glob's length times the path's, and for each slot
    /// [`Limits::most_slot`](crate::Limits::most_slot) times more: a slot
    /// keeps a place for each byte it may have started at, as the predicate
    /// is asked of where it started, so where the bound is as long as the
    /// path, the time is the glob's length times the square of the path's.
    /// `accepts` is asked at most once for each slot and each text of at
    /// most that many bytes the slot may take. A word costs what a `*`
    /// costs, so a glob of words and other wildcards alone is matched in
    /// time in proportion to its length times the path's.
    pub fn captures_with<'a>(
        &'a self,
        path: &'a str,
        mut accepts: impl FnMut(Candidate<'_>) -> bool,
    ) -> Option<Captures<'a>> {
        if self.confined && stays_below(path).is_err() {
            return None;
        }
        let spans = self.spans();
        let mut walk = self.walk_of(path, &spans, &mut accepts);
        let trail = walk.walk()?;
        let marks: Vec<usize> = (0..walk.marked.len())
            .filter(|place| walk.marked.get(*place) == Some(&true))
            .collect();
        let reached = trail.positions();
        let at = |place: usize| {
            let index = marks.binary_search(&place).ok()?;
            reached.get(index).copied()
        };
        let taken = spans.into_iter().map(|(wildcard, first, past)| {
            let start = at(first)?;
            let text = path.get(start..at(past)?)?;
            Some(Capture {
                wildcard,
                text,
                start,
            })
        });
        taken
            .collect::<Option<Vec<_>>>()
            .map(|taken| Captures { taken })
    }

    /// The walk of `path`, each place at which one of `spans` starts or ends
    /// marked, each slot asked of `accepts`.
    fn walk_of<'g, 'f>(
        &'g self,
        path: &'g str,
        spans: &[(Wildcard<'_>, usize, usize)],
        accepts: &'f mut dyn FnMut(Candidate<'_>) -> bool,
    ) -> Walk<'g, 'f> {
        let mut marked = vec![false; self.tokens.len().saturating_add(1)];
        for &(_, first, past) in spans {
            for place in [first, past] {
                if let Some(mark) = marked.get_mut(place) {
                    *mark = true;
                }
            }
        }
        Walk {
            glob: self,
            path,
            accepts,
            marked,
            seen: vec![0; self.tokens.len().saturating_add(1)],
            slots: HashSet::new(),
            step: 1,
            #[cfg(test)]
            steps: 0,
        }
    }

    /// How many places the walk of `path` reached, each as many times as
    /// it was reached, every slot's text accepted: what the tests hold the
    /// walk's time to.
    #[cfg(test)]
    fn steps(&self, path: &str) -> usize {
        let spans = self.spans();
        let mut accepts = |_: Candidate<'_>| true;
        let mut walk = self.walk_of(path, &spans, &mut accepts);
        let _ = walk.walk();
        walk.steps
    }

    /// Each wildcard, with the place it starts at and the place past it: a
    /// `**/` spans its leap, its run and its `/`.
    fn spans(&self) -> Vec<(Wildcard<'_>, usize, usize)> {
        let mut spans = Vec::new();
        let mut at = 0;
        while let Some(token) = self.tokens.get(at) {
            let next = at.saturating_add(1);
            let (wildcard, past) = match *token {
                Token::Char(_) => {
                    at = next;
                    continue;
                }
                Token::One => (Wildcard::One, next),
                Token::Star => (Wildcard::Star, next),
                Token::Class(_) => (Wildcard::Class, next),
                Token::Rest => (Wildcard::Deep, next),
                Token::Skip(past) => (Wildcard::Deep, past),
                Token::Slot(slot) | Token::Word(slot) => {
                    let name = self.slots.get(slot).map_or("", String::as_str);
                    (Wildcard::Slot(name), next)
                }
            };
            spans.push((wildcard, at, past));
            at = past;
        }
        spans
    }
}

/// Where the path stood when it reached a place at which a wildcard starts
/// or ends, and where it stood at each such place before.
struct Reached {
    at: usize,
    before: Trail,
}

/// The places at which a wildcard starts or ends that a path reached on its
/// way to one place of the glob, the latest first.
#[derive(Clone, Default)]
struct Trail(Option<Rc<Reached>>);

impl Trail {
    /// The trail, having reached a place at `at`.
    fn and(self, at: usize) -> Self {
        Self(Some(Rc::new(Reached { at, before: self })))
    }

    /// Where the path stood at the place it reached last.
    fn last(&self) -> Option<usize> {
        self.0.as_ref().map(|reached| reached.at)
    }

    /// Where the path stood at each place it reached, the first first.
    fn positions(&self) -> Vec<usize> {
        let mut positions = Vec::new();
        let mut on = self.0.as_deref();
        while let Some(reached) = on {
            positions.push(reached.at);
            on = reached.before.0.as_deref();
        }
        positions.reverse();
        positions
    }
}

/// Lets a trail go a step at a time: dropped the plain way, each step would
/// drop the one before it within its own call, and a trail as long as a
/// glob with many wildcards would run out of stack.
impl Drop for Reached {
    fn drop(&mut self) {
        let mut before = self.before.0.take();
        while let Some(reached) = before {
            before = match Rc::try_unwrap(reached) {
                Ok(mut alone) => alone.before.0.take(),
                // Another trail goes on from here, and keeps the rest.
                Err(_) => None,
            };
        }
    }
}

/// One step of the closure of a place: a place reached, which is followed
/// past whatever it may take nothing of, or a place kept as it is, where a
/// run stays to take the next character.
enum Next {
    Reach(usize, Trail, bool),
    Keep(usize, Trail),
}

/// The walk of a path through a glob.
struct Walk<'g, 'f> {
    glob: &'g Glob,
    path: &'g str,
    accepts: &'f mut dyn FnMut(Candidate<'_>) -> bool,
    /// Whether a wildcard starts or ends at each place.
    marked: Vec<bool>,
    /// The step at which each place was last reached, so that a place is
    /// reached once in a step, by the trail that reached it first.
    seen: Vec<usize>,
    /// Each slot reached in this step, with where it started: a slot is
    /// reached once in a step for each place it started at.
    slots: HashSet<(usize, usize)>,
    /// The step, which counts from one, so that no place was seen in it
    /// before it starts.
    step: usize,
    /// How many places the walk reached, each as many times as it was.
    #[cfg(test)]
    steps: usize,
}

impl Walk<'_, '_> {
    /// The trail of the match, where the whole path matches.
    fn walk(&mut self) -> Option<Trail> {
        let mut reached = Vec::new();
        self.reach(&mut reached, 0, Trail::default(), 0, true);
        let path = self.path;
        for (at, character) in path.char_indices() {
            let after = at.saturating_add(character.len_utf8());
            self.step = self.step.saturating_add(1);
            self.slots.clear();
            let mut next = Vec::with_capacity(reached.len());
            for (place, trail) in reached.drain(..) {
                if let Some((to, arrives)) = self.taken(place, &trail, character, after) {
                    self.reach(&mut next, to, trail, after, arrives);
                }
            }
            if next.is_empty() {
                return None;
            }
            reached = next;
        }
        let end = self.glob.tokens.len();
        reached
            .into_iter()
            .find(|(place, _)| *place == end)
            .map(|(_, trail)| trail)
    }

    /// Where a path at `place`, by `trail`, goes once it takes `character`,
    /// which ends at `after`, and whether it reaches that place or stays in
    /// a run; `None` where the token there does not take it.
    fn taken(
        &self,
        place: usize,
        trail: &Trail,
        character: char,
        after: usize,
    ) -> Option<(usize, bool)> {
        let segments = self.glob.segments;
        let within = !segments || character != SLASH;
        let next = place.saturating_add(1);
        match *self.glob.tokens.get(place)? {
            Token::Char(wanted) => (wanted == character).then_some((next, true)),
            Token::One => within.then_some((next, true)),
            Token::Class(class) => {
                let class = self.glob.classes.get(class)?;
                class.takes(character, segments).then_some((next, true))
            }
            Token::Star => within.then_some((place, false)),
            Token::Rest => Some((place, false)),
            Token::Slot(_) => {
                let long = after.saturating_sub(trail.last().unwrap_or_default());
                (within && long <= self.glob.slot).then_some((place, false))
            }
            Token::Word(_) => in_word(character, segments).then_some((place, false)),
            Token::Skip(_) => None,
        }
    }

    /// Adds to `reached` every place the path reaches from `place` at `at`
    /// without taking a character, each with its trail, in the order of
    /// how little each wildcard before it took. `arrives` is whether the
    /// path comes to `place` here, rather than staying in a run there.
    fn reach(
        &mut self,
        reached: &mut Vec<(usize, Trail)>,
        place: usize,
        trail: Trail,
        at: usize,
        arrives: bool,
    ) {
        let mut ahead = vec![Next::Reach(place, trail, arrives)];
        while let Some(next) = ahead.pop() {
            #[cfg(test)]
            {
                self.steps = self.steps.saturating_add(1);
            }
            let (place, trail, arrives) = match next {
                Next::Keep(place, trail) => {
                    reached.push((place, trail));
                    continue;
                }
                Next::Reach(place, trail, arrives) => (place, trail, arrives),
            };
            let token = self.glob.tokens.get(place).copied();
            // Where a slot here started: where the path comes to it, or where
            // its trail says it came.
            let started = if arrives {
                at
            } else {
                trail.last().unwrap_or_default()
            };
            if !self.first(place, token, started, arrives) {
                continue;
            }
            let trail = if arrives && self.marked.get(place) == Some(&true) {
                trail.and(at)
            } else {
                trail
            };
            let next = place.saturating_add(1);
            // Each is pushed after what it gives way to, so that the less a
            // wildcard takes, the sooner its places are reached.
            match token {
                None | Some(Token::Char(_) | Token::One | Token::Class(_)) => {
                    reached.push((place, trail));
                }
                Some(Token::Star | Token::Rest) => {
                    ahead.push(Next::Keep(place, trail.clone()));
                    ahead.push(Next::Reach(next, trail, true));
                }
                Some(Token::Skip(past)) => {
                    ahead.push(Next::Reach(next, trail.clone(), true));
                    ahead.push(Next::Reach(past, trail, true));
                }
                Some(Token::Slot(slot)) => {
                    ahead.push(Next::Keep(place, trail.clone()));
                    let candidate = Candidate {
                        name: self.glob.slots.get(slot).map_or("", String::as_str),
                        text: self.path.get(started..at).unwrap_or_default(),
                        start: started,
                        after: self.path.get(at..).unwrap_or_default(),
                    };
                    if (self.accepts)(candidate) {
                        ahead.push(Next::Reach(next, trail, true));
                    }
                }
                Some(Token::Word(_)) => {
                    // A word takes a character at least, and then every one
                    // it can: the character after it alone says whether it
                    // ends here.
                    let rest = self.path.get(at..).unwrap_or_default();
                    let segments = self.glob.segments;
                    let more = rest
                        .chars()
                        .next()
                        .is_some_and(|character| in_word(character, segments));
                    if arrives || more {
                        reached.push((place, trail));
                    } else {
                        ahead.push(Next::Reach(next, trail, true));
                    }
                }
            }
        }
    }

    /// Whether `place`, holding `token`, is reached for the first time in
    /// this step: for a slot, from `started`, and for a word, as the path
    /// `arrives` at it or has taken a character of it.
    fn first(&mut self, place: usize, token: Option<Token>, started: usize, arrives: bool) -> bool {
        match token {
            Some(Token::Slot(_)) => return self.slots.insert((place, started)),
            Some(Token::Word(_)) => return self.slots.insert((place, usize::from(arrives))),
            _ => {}
        }
        match self.seen.get_mut(place) {
            Some(seen) if *seen != self.step => {
                *seen = self.step;
                true
            }
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests;
