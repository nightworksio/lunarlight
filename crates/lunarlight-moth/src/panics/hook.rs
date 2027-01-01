//! The panic hook of a process, which writes what a panic said through the rules
//! of every application the process started.
//!
//! The hook is the process's, and nothing says for sure whose code panicked: what
//! an application spawned runs outside its requests, and the words of one may hold
//! what another handed it. So no panic is taken for one application's. It is
//! written where the rules of each would write the same of it, which withholds
//! nothing more of a panic that says no secret, and its words are withheld where
//! they would not.

use std::any::TypeId;
use std::panic::{PanicHookInfo, set_hook};
use std::sync::{Arc, PoisonError, RwLock, Weak};

use lunarlight_redact::Redactor;

use super::words;
use crate::log::{Logs, host_line};
use lunarlight_log::{Level, Line};

/// What is said in place of a panic's words that the applications of one process
/// would each write differently.
const DIFFERING: &str =
    "what it said is withheld, as the applications of this process withhold different parts of it";

/// How many applications that stopped still have their rules read: a task one left
/// running, and what it handed another, may panic with a secret of its after it is
/// gone. The last ones are, so that a process that starts one after another holds
/// no more of them each time.
const MOST_STOPPED: usize = 16;

/// What writes a line of a panic.
type Write = Arc<dyn Fn(&Line) + Send + Sync>;

/// An application that started, as the hook knows it.
#[derive(Clone)]
struct Heeded {
    /// Its log, until the application and whatever logs through it are gone.
    logs: Weak<Logs>,
    /// Its rules, which outlive it.
    rules: Option<Redactor>,
    /// Where its host writes, unless it stopped and another started since.
    write: Option<Write>,
    /// What tells one way to write from another, where that is known for sure.
    way: Option<TypeId>,
}

impl Heeded {
    /// Whether it stopped.
    fn is_stopped(&self) -> bool {
        self.logs.strong_count() == 0
    }

    /// What `text` is written as by its rules, at the time of its clock.
    fn line(&self, text: &str) -> Line {
        match self.logs.upgrade() {
            Some(logs) => logs.host_line(Level::Error, text),
            None => host_line(self.rules.as_ref(), Level::Error, text),
        }
    }
}

/// What the hook knows of the process.
struct Known {
    /// Whether the hook is set, or an application keeps its own.
    hooked: bool,
    /// What writes a panic while no application has started.
    first: Option<Write>,
    /// Each application that started, in that order.
    heeded: Vec<Heeded>,
}

/// It is the process's, as its hook is. No code of an application's runs while it is
/// held, so nothing panics that holds it, and the hook may wait for it.
static KNOWN: RwLock<Known> = RwLock::new(Known {
    hooked: false,
    first: None,
    heeded: Vec::new(),
});

/// Has each panic written by `write` through the rules that ship, until an
/// application has started.
pub(super) fn before(write: impl Fn(&Line) + Send + Sync + 'static) {
    let write: Write = Arc::new(write);
    // A second is dropped once the lock is let go of, as it is the host's.
    let hooked = {
        let mut known = KNOWN.write().unwrap_or_else(PoisonError::into_inner);
        if known.first.is_none() {
            known.first = Some(Arc::clone(&write));
        }
        std::mem::replace(&mut known.hooked, true)
    };
    hook(hooked);
}

/// Has each panic pass through the rules of the application that logs to `logs`, of
/// those `rules`, beside those of every other, and be written by `write` too.
pub(super) fn heed<W>(logs: &Arc<Logs>, rules: Option<Redactor>, write: W)
where
    W: Fn(&Line) + Send + Sync + 'static,
{
    // A function that holds nothing is the same wherever it is handed over.
    let way = (size_of::<W>() == 0).then(TypeId::of::<W>);
    let started = Heeded {
        logs: Arc::downgrade(logs),
        rules,
        write: Some(Arc::new(write)),
        way,
    };
    // What is let go of is dropped once the lock is, as a sink is the host's.
    let (hooked, _gone) = {
        let mut known = KNOWN.write().unwrap_or_else(PoisonError::into_inner);
        let gone = std::mem::take(&mut known.heeded);
        known.heeded = kept(&gone);
        known.heeded.push(started);
        (std::mem::replace(&mut known.hooked, true), gone)
    };
    hook(hooked);
}

/// Has the hook be left as it is from then on, an application's own.
pub(super) fn leave() {
    let mut known = KNOWN.write().unwrap_or_else(PoisonError::into_inner);
    known.hooked = true;
}

/// What is kept of `known` as another starts: each that runs, and the rules alone of
/// the last that stopped.
fn kept(known: &[Heeded]) -> Vec<Heeded> {
    let stopped = known.iter().filter(|one| one.is_stopped()).count();
    let mut past = stopped.saturating_sub(MOST_STOPPED);
    let mut kept = Vec::new();
    for one in known {
        if !one.is_stopped() {
            kept.push(one.clone());
        } else if past > 0 {
            past = past.saturating_sub(1);
        } else {
            let write = None;
            kept.push(Heeded {
                write,
                ..one.clone()
            });
        }
    }
    kept
}

/// Sets the hook, unless it is `hooked`.
fn hook(hooked: bool) {
    if !hooked {
        set_hook(Box::new(heard));
    }
}

/// Writes the panic `panicked`, in each place an application that runs writes its
/// own, and once where two are known to be one. Where none runs, it is written where
/// the last that did wrote.
///
/// Each redactor reads the words as they were said, and not what another left of
/// them, as a secret one rule took a part of is one no other rule knows. For that
/// reason nothing is cut before they read it: a line cuts what is too long once they
/// have.
fn heard(panicked: &PanicHookInfo<'_>) {
    let (heeded, before) = {
        let known = KNOWN.read().unwrap_or_else(PoisonError::into_inner);
        (known.heeded.clone(), known.first.clone())
    };
    let place = panicked
        .location()
        .map(|place| format!(" at {}:{}", place.file(), place.line()))
        .unwrap_or_default();
    let mut text = format!("a panic{place}: {}", words(panicked.payload()));
    if heeded.is_empty() {
        let redactor = Redactor::builder().build().ok();
        let line = host_line(redactor.as_ref(), Level::Error, &text);
        if let Some(write) = before {
            write(&line);
        }
        return;
    }
    let lines: Vec<Line> = heeded.iter().map(|one| one.line(&text)).collect();
    let agreed = lines
        .iter()
        .zip(lines.iter().skip(1))
        .all(|(one, next)| one.text() == next.text());
    if !agreed {
        text = format!("a panic{place}: {DIFFERING}");
    }
    // Each that runs writes its own, and where none does the last that did.
    let running = heeded.iter().filter(|one| !one.is_stopped());
    let mut places: Vec<&Heeded> = running.collect();
    if places.is_empty() {
        places.extend(heeded.iter().rfind(|one| one.write.is_some()));
    }
    let mut ways = Vec::new();
    for one in places {
        if one.way.is_some() && ways.contains(&one.way) {
            continue;
        }
        ways.push(one.way);
        one.write.iter().for_each(|write| write(&one.line(&text)));
    }
}

#[cfg(test)]
mod tests {
    use lunarlight_secret::Secret;

    use super::*;

    /// One that stopped, whose rules know the value of the number `at`.
    fn stopped(at: usize) -> Heeded {
        Heeded {
            logs: Weak::new(),
            rules: Redactor::builder()
                .known(vec![Secret::new(format!("value-{at:04}"))])
                .build()
                .ok(),
            write: Some(Arc::new(|_: &Line| ())),
            way: None,
        }
    }

    #[test]
    fn the_rules_of_the_last_that_stopped_are_kept_and_of_no_more() {
        let shown = |kept: &[Heeded], at: usize| {
            kept.iter()
                .all(|one| one.line(&format!("value-{at:04}")).text() == format!("value-{at:04}"))
        };
        let most = (0..MOST_STOPPED).map(stopped).collect::<Vec<_>>();
        assert_eq!(kept(&most).len(), MOST_STOPPED);
        let over = (0..MOST_STOPPED + 2).map(stopped).collect::<Vec<_>>();
        let kept = kept(&over);
        assert_eq!(kept.len(), MOST_STOPPED);
        assert!(kept.iter().all(|one| one.write.is_none()));
        assert!(shown(&kept, 0) && shown(&kept, 1) && !shown(&kept, 2));
    }
}
