//! What a panic said, written on the console through the rules of every
//! application the module serves.
//!
//! The hook that hears a panic is the process's, and which application's code
//! panicked is not said to it. So it is set once, and reads what each
//! application would have written: one that starts beside another, or fails
//! to, takes none of the other's rules away.

use std::cell::RefCell;
use std::panic::{PanicHookInfo, set_hook};
use std::rc::{Rc, Weak};

use lunarlight_moth::{Level, Line, host_line};
use lunarlight_redact::Redactor;

use crate::host::Host;

/// What is said of a panic that says nothing, one whose payload is no text.
const WORDLESS: &str = "it said nothing";

/// What is said in place of a panic's words that the applications served
/// beside each other would each have written differently.
const DIFFERING: &str =
    "what it said is withheld, as the applications served here withhold different parts of it";

/// What the hook knows of the module.
struct Known {
    /// Whether the hook was set.
    hooked: bool,
    /// Each application that started and is still served.
    started: Vec<Weak<Host>>,
}

thread_local! {
    /// JavaScript runs on one thread, so a state of the thread is a state of
    /// the isolate or the process, which is what a panic's hook is.
    static KNOWN: RefCell<Known> = const {
        RefCell::new(Known {
            hooked: false,
            started: Vec::new(),
        })
    };
}

/// Has each panic written by `write`, in place of what the standard library
/// writes of it, which withholds nothing: a host's to call before it builds an
/// application.
///
/// Only the first call sets the hook. So an application that keeps a hook of
/// its own, as `App::keeping_panic_hook` says, sets it as it is built and has
/// it left alone, whatever starts after it.
pub(crate) fn note(write: fn(&Line)) {
    let hooked = KNOWN.with(|known| std::mem::replace(&mut known.borrow_mut().hooked, true));
    if !hooked {
        set_hook(Box::new(move |panicked| write(&line(panicked))));
    }
}

/// Has each panic pass through the rules of `host` too, for as long as it is
/// served.
pub(crate) fn heed(host: &Rc<Host>) {
    KNOWN.with(|known| {
        let started = &mut known.borrow_mut().started;
        started.retain(|host| host.strong_count() > 0);
        started.push(Rc::downgrade(host));
    });
}

/// The line of `panicked`: what it said where every application that started
/// would have written the same of it, and that it is withheld where they
/// would not, or through the rules that ship where none started.
///
/// Each reads the words as they were said and not what another left of them,
/// as a secret one rule took a part of is one no other rule knows. For that
/// reason nothing is cut or escaped before they read it: a line cuts what is
/// too long, and escapes what would begin another, once they have.
fn line(panicked: &PanicHookInfo<'_>) -> Line {
    let said = panicked.payload_as_str().unwrap_or(WORDLESS);
    let place = panicked
        .location()
        .map(|place| format!(" at {}:{}", place.file(), place.line()))
        .unwrap_or_default();
    let served = KNOWN.try_with(|known| {
        let known = known.try_borrow().ok()?;
        Some(known.started.iter().filter_map(Weak::upgrade).collect())
    });
    let Ok(Some(served)) = served else {
        // A panic within what is above, or as the thread ends.
        return Line::withheld(None);
    };
    let served: Vec<Rc<Host>> = served;
    let text = format!("a panic{place}: {said}");
    let written = |host: &Rc<Host>, text: &str| host.app().host_line(Level::Error, text);
    let Some((first, others)) = served.split_first() else {
        let redactor = Redactor::builder().build().ok();
        return host_line(redactor.as_ref(), Level::Error, &text);
    };
    let line = written(first, &text);
    if others
        .iter()
        .all(|host| written(host, &text).text() == line.text())
    {
        line
    } else {
        written(first, &format!("a panic{place}: {DIFFERING}"))
    }
}

#[cfg(test)]
mod tests;
