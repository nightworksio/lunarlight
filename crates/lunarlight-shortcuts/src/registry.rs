//! The list of an application's shortcuts, and what a press does by it.

use std::mem;

use crate::written::written;
use crate::{
    Error, Help, Keeper, Keys, Kind, Platform, Press, Scope, Shortcut, Stroke, Typing, Way, keeper,
};

/// The most shortcuts of a list. Each is held against every other as it is
/// listed, and no person learns a tenth of them.
pub const MOST_SHORTCUTS: usize = 1_000;

/// What a press comes to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Answer<A> {
    /// It is nobody's here: the browser does with it what it does.
    Passed,
    /// It is a shortcut's, and there is nothing to do for it: the key is
    /// only still down. The browser is kept from acting on it.
    Kept,
    /// It begins a sequence, or goes on with one. The browser is kept from
    /// acting on it.
    Begun,
    /// This is to be done. The browser is kept from acting on it.
    Act(A),
}

/// A shortcut with the keys it has at this moment.
#[derive(Debug, Clone)]
struct Listed<A, S> {
    shortcut: Shortcut<A, S>,
    /// The place of its scope in the list of scopes.
    scope: usize,
    keys: Vec<Keys>,
    on: bool,
}

/// What presses so far are, by the shortcuts of the scopes that are open.
enum Found {
    Nothing,
    Start,
    /// All the keys of the shortcut listed at this place.
    Whole(usize),
}

/// An application's shortcuts: the whole list, the scopes that are open,
/// and the sequence a person is in the middle of.
#[derive(Debug, Clone)]
pub struct Shortcuts<A, S> {
    platform: Platform,
    pause_ms: u64,
    scopes: Vec<Scope<S>>,
    listed: Vec<Listed<A, S>>,
    /// The place of a scope for each part of the page that holds one open,
    /// the last opened at the end. The first of the list is always there.
    open: Vec<usize>,
    begun: Vec<Press>,
    last_ms: u64,
    /// Whether what the last press was to do was declined, for as long as
    /// its key is down.
    declined: bool,
}

impl<A: Clone + PartialEq, S: Clone + PartialEq> Shortcuts<A, S> {
    /// The list of `shortcuts`, each in one of `scopes`, for a person on
    /// `platform`. The first scope is the lowest and is always open. The
    /// next stroke of a sequence is waited for `pause_ms` milliseconds.
    ///
    /// The list is held to its rules on every platform, so that it is
    /// refused where it is written and not where it is used.
    ///
    /// # Errors
    ///
    /// Where a shortcut may not be as it is, by the first such in the list:
    /// [`Kind::Scope`], [`Kind::Twice`], [`Kind::System`],
    /// [`Kind::Assistive`], [`Kind::Browser`], [`Kind::Character`] or
    /// [`Kind::Clash`]. And [`Kind::Many`] where there are more than
    /// [`MOST_SHORTCUTS`].
    pub fn new(
        platform: Platform,
        pause_ms: u64,
        scopes: Vec<Scope<S>>,
        shortcuts: Vec<Shortcut<A, S>>,
    ) -> Result<Self, Error> {
        if shortcuts.len() > MOST_SHORTCUTS {
            return Err(Error::new(Kind::Many));
        }
        let twice = scopes.iter().enumerate().any(|(at, scope)| {
            let mut before = scopes.iter().take(at);
            before.any(|other| other.name == scope.name)
        });
        if twice {
            return Err(Error::new(Kind::Scope));
        }
        let mut list = Self {
            platform,
            pause_ms,
            scopes,
            listed: Vec::with_capacity(shortcuts.len()),
            open: vec![0],
            begun: Vec::new(),
            last_ms: 0,
            declined: false,
        };
        for (at, shortcut) in shortcuts.into_iter().enumerate() {
            let Some(scope) = list.scope(&shortcut.scope) else {
                return Err(Error::of(Kind::Scope, at, None));
            };
            if let Some(same) = list.place(&shortcut.does) {
                return Err(Error::of(Kind::Twice, at, Some(same)));
            }
            let listed = Listed {
                scope,
                keys: shortcut.keys.clone(),
                on: true,
                shortcut,
            };
            if let Some(error) = list.refusal(at, &listed, listed.shortcut.takes_over) {
                return Err(error);
            }
            list.listed.push(listed);
        }
        Ok(list)
    }

    /// The place of the scope `name`.
    fn scope(&self, name: &S) -> Option<usize> {
        self.scopes.iter().position(|scope| scope.name == *name)
    }

    /// The place of the shortcut that does `does`.
    fn place(&self, does: &A) -> Option<usize> {
        self.listed
            .iter()
            .position(|listed| listed.shortcut.does == *does)
    }

    /// Why `one`, listed at `at`, may not have its keys beside the others
    /// that are listed, where it may not. `said` is whether taking a
    /// browser's keys was said to be meant.
    fn refusal(&self, at: usize, one: &Listed<A, S>, said: bool) -> Option<Error> {
        let strokes = one.keys.iter().flat_map(Keys::strokes);
        for stroke in strokes {
            for platform in Platform::ALL {
                let kind = match keeper(stroke, platform) {
                    Some(Keeper::System) => Kind::System,
                    Some(Keeper::Assistive) => Kind::Assistive,
                    Some(Keeper::Browser) if !said => Kind::Browser,
                    Some(Keeper::Browser) | None => continue,
                };
                return Some(Error::of(kind, at, None));
            }
        }
        let spared = match one.shortcut.way {
            Some(Way::Setting) => true,
            Some(Way::Focus) => one.scope > 0,
            None => false,
        };
        if !spared && one.keys.iter().any(Keys::is_character) {
            return Some(Error::of(Kind::Character, at, None));
        }
        let clash = self.listed.iter().enumerate().position(|(with, other)| {
            with != at
                && other.scope == one.scope
                && other
                    .keys
                    .iter()
                    .any(|theirs| one.keys.iter().any(|ours| ours.clashes(theirs)))
        });
        clash.map(|with| Error::of(Kind::Clash, at, Some(with)))
    }

    /// The place of the scope `name`, where it is one a part of the page
    /// opens and closes: the lowest is open whatever is done.
    fn upper(&self, name: &S) -> Option<usize> {
        self.scope(name).filter(|scope| *scope > 0)
    }

    /// Opens the scope `name` over those that are open, for one part of the
    /// page. Each part that holds it calls this once and
    /// [`close`](Self::close) once, and it is open until the last of them
    /// lets go. Two parts need not know of each other so.
    ///
    /// Answers whether the scope came to cover another, which forgets a
    /// sequence that was begun below it. It does not where it was the last
    /// opened already, and it does where a dialog was opened over it since.
    pub fn open(&mut self, name: &S) -> bool {
        let Some(scope) = self.upper(name) else {
            return false;
        };
        let covers = self.open.last() != Some(&scope);
        self.open.push(scope);
        if covers {
            self.begun.clear();
        }
        covers
    }

    /// Lets go of the scope `name` for one part that opened it. What was
    /// opened last is let go of first, so a part of a dialog that held a
    /// scope of the page behind it leaves that scope where the page had it.
    ///
    /// Answers whether the scope closed, there or altogether, which forgets
    /// a sequence that was begun. It does not where another part holds it
    /// there still, or where nobody had opened it.
    pub fn close(&mut self, name: &S) -> bool {
        let Some(scope) = self.upper(name) else {
            return false;
        };
        let Some(at) = self.open.iter().rposition(|open| *open == scope) else {
            return false;
        };
        self.open.remove(at);
        let closed = self.open.get(..at).and_then(<[usize]>::last) != Some(&scope);
        if closed {
            self.begun.clear();
        }
        closed
    }

    /// Turns the shortcut that does `does` on or off. Answers whether it is
    /// listed.
    pub fn turn(&mut self, does: &A, on: bool) -> bool {
        self.begun.clear();
        let mut listed = self.listed.iter_mut();
        let found = listed.find(|listed| listed.shortcut.does == *does);
        found.is_some_and(|listed| {
            listed.on = on;
            true
        })
    }

    /// Gives the shortcut that does `does` the keys a person chose, which
    /// may be a browser's: it is theirs to say. Answers whether it is
    /// listed.
    ///
    /// # Errors
    ///
    /// [`Kind::Empty`] where there are none, since a shortcut is turned off
    /// by [`turn`](Self::turn), and else as [`new`](Self::new) refuses
    /// them. The shortcut keeps the keys it had.
    pub fn remap(&mut self, does: &A, keys: Vec<Keys>) -> Result<bool, Error> {
        let mut listed = self.listed.iter().enumerate();
        let Some((at, held)) = listed.find(|(_, listed)| listed.shortcut.does == *does) else {
            return Ok(false);
        };
        if keys.is_empty() {
            return Err(Error::of(Kind::Empty, at, None));
        }
        let changed = Listed {
            keys,
            ..held.clone()
        };
        if let Some(error) = self.refusal(at, &changed, true) {
            return Err(error);
        }
        self.begun.clear();
        if let Some(listed) = self.listed.get_mut(at) {
            *listed = changed;
        }
        Ok(true)
    }

    /// Gives the shortcut that does `does` the keys it was listed with.
    /// Answers whether it is listed.
    ///
    /// # Errors
    ///
    /// As [`remap`](Self::remap): another may have been given those keys.
    pub fn restore(&mut self, does: &A) -> Result<bool, Error> {
        let mut listed = self.listed.iter();
        let given = listed
            .find(|listed| listed.shortcut.does == *does)
            .map(|listed| listed.shortcut.keys.clone());
        given.map_or(Ok(false), |keys| self.remap(does, keys))
    }

    /// The keys the shortcut that does `does` has, for an application that
    /// keeps what a person chose, each by its text.
    #[must_use]
    pub fn keys(&self, does: &A) -> Option<&[Keys]> {
        let mut listed = self.listed.iter();
        let found = listed.find(|listed| listed.shortcut.does == *does)?;
        Some(&found.keys)
    }

    /// The whole list as `platform` writes it, in its order, each word by
    /// `words`, as [`written`](crate::written()) takes them.
    #[must_use]
    pub fn help(&self, platform: Platform, words: &dyn Fn(&str) -> String) -> Vec<Help<A, S>> {
        self.listed
            .iter()
            .map(|listed| Help {
                does: listed.shortcut.does.clone(),
                label: listed.shortcut.label.clone(),
                scope: listed.shortcut.scope.clone(),
                on: listed.on,
                keys: listed
                    .keys
                    .iter()
                    .map(|keys| written(keys, platform, words))
                    .collect(),
            })
            .collect()
    }

    /// What `press`, at `now_ms` milliseconds by any clock that does not
    /// turn back, comes to.
    ///
    /// A press an input method has is passed on, and ends a sequence. One
    /// that does not go on with the sequence begun ends it, and is then a
    /// press of its own. A key that is still down never begins a sequence
    /// or goes on with one.
    pub fn press(&mut self, press: &Press, now_ms: u64) -> Answer<A> {
        if press.is_composing() {
            self.begun.clear();
            return Answer::Passed;
        }
        if press.is_held() {
            return Answer::Passed;
        }
        if !press.is_repeated() {
            self.declined = false;
        } else if !self.begun.is_empty() {
            return Answer::Kept;
        }
        let waited = now_ms.saturating_sub(self.last_ms);
        self.last_ms = now_ms;
        let mut presses = mem::take(&mut self.begun);
        if waited > self.pause_ms {
            presses.clear();
        }
        presses.push(press.clone());
        let mut found = self.find(&presses);
        if matches!(found, Found::Nothing) {
            presses = vec![press.clone()];
            found = self.find(&presses);
        }
        match found {
            Found::Nothing => Answer::Passed,
            Found::Start if press.is_repeated() => Answer::Kept,
            Found::Start => {
                self.begun = presses;
                Answer::Begun
            }
            Found::Whole(at) => self.done(at, press.is_repeated()),
        }
    }

    /// Says that what the last press was to do is not done at this moment,
    /// where [`press`](Self::press) answered [`Answer::Act`] and the
    /// application left the key to the browser. The browser has it for as
    /// long as it is held down, and not the first press alone.
    pub const fn decline(&mut self) {
        self.declined = true;
    }

    /// What pressing all the keys of the shortcut listed at `at` comes to.
    fn done(&self, at: usize, repeated: bool) -> Answer<A> {
        self.listed.get(at).map_or(Answer::Passed, |listed| {
            if !repeated || listed.shortcut.repeats {
                Answer::Act(listed.shortcut.does.clone())
            } else if self.declined {
                Answer::Passed
            } else {
                Answer::Kept
            }
        })
    }

    /// What `presses` are, by the open scopes from the highest down: the
    /// first in which they are anything decides, and one that stands alone
    /// lets nothing below it.
    fn find(&self, presses: &[Press]) -> Found {
        for open in self.open.iter().rev() {
            let mut started = false;
            for (at, listed) in self.listed.iter().enumerate() {
                if listed.scope != *open || !listed.on {
                    continue;
                }
                for keys in &listed.keys {
                    if !self.fits(keys, listed.shortcut.typing, presses) {
                        continue;
                    }
                    if keys.strokes().len() == presses.len() {
                        return Found::Whole(at);
                    }
                    started = true;
                }
            }
            if started {
                return Found::Start;
            }
            if self.scopes.get(*open).is_some_and(|scope| scope.alone) {
                break;
            }
        }
        Found::Nothing
    }

    /// Whether `presses` are `keys` or their start, and `typing` lets them
    /// hold where the first was pressed. What a `<select>` has a use for is
    /// its own, but for a shortcut that always holds. A sequence that was begun in a
    /// field is gone on with there, whatever its later strokes write.
    fn fits(&self, keys: &Keys, typing: Typing, presses: &[Press]) -> bool {
        let strokes = keys.strokes();
        let modified = |stroke: &Stroke| stroke.is_modified(self.platform);
        let holds = |first: &Press| {
            !first.is_typing()
                || match typing {
                    Typing::Modified => {
                        !first.is_choosing() && strokes.first().is_some_and(modified)
                    }
                    Typing::Always => true,
                    Typing::Never => false,
                }
        };
        presses.first().is_none_or(holds)
            && presses.len() <= strokes.len()
            && presses
                .iter()
                .zip(strokes)
                .all(|(press, stroke)| press.is(stroke, self.platform))
    }
}
