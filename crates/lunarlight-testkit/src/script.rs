//! What a scripted fake is told it will be asked, and what it was asked.

use std::fmt;

use crate::held::Held;

/// The script of a fake: exchanges `E` that are still to come, and what it was
/// `A`sked. Each exchange happens once, and in any order, because what asks two
/// things at once does not say which is first.
#[derive(Debug)]
pub(crate) struct Script<E, A>(Held<Told<E, A>>);

struct Told<E, A> {
    /// Each with how it is shown, and so is what strayed.
    left: Vec<(String, E)>,
    asked: Vec<A>,
    strayed: Vec<String>,
    /// Whether the test lets what strayed be refused, and so `finish`
    /// leaves it out.
    strays_answered: bool,
}

impl<E, A> Default for Script<E, A> {
    fn default() -> Self {
        Self(Held::from(Told {
            left: Vec::new(),
            asked: Vec::new(),
            strayed: Vec::new(),
            strays_answered: false,
        }))
    }
}

impl<E, A: Clone> Script<E, A> {
    pub(crate) fn plan(&self, shown: String, exchange: E) {
        self.0.lock().left.push((shown, exchange));
    }

    /// The first exchange that `is` the one `asked` for, which is then done.
    pub(crate) fn take(&self, shown: String, asked: A, is: impl Fn(&E) -> bool) -> Option<E> {
        let mut told = self.0.lock();
        told.asked.push(asked);
        let Some(at) = told.left.iter().position(|(_, exchange)| is(exchange)) else {
            told.strayed.push(shown);
            return None;
        };
        Some(told.left.remove(at).1)
    }

    /// Lets what strays be refused without `finish` failing on it. Only
    /// the HTTP fake offers it: a statement no test scripted is never what
    /// a test of a store means to send.
    #[cfg(feature = "http")]
    pub(crate) fn answer_strays(&self) {
        self.0.lock().strays_answered = true;
    }

    pub(crate) fn asked(&self) -> Vec<A> {
        self.0.lock().asked.clone()
    }

    pub(crate) fn finish(&self) -> Result<(), ScriptError> {
        let told = self.0.lock();
        let unexpected = if told.strays_answered {
            Vec::new()
        } else {
            told.strayed.clone()
        };
        if told.left.is_empty() && unexpected.is_empty() {
            return Ok(());
        }
        Err(ScriptError {
            unexpected,
            unused: told.left.iter().map(|(shown, _)| shown.clone()).collect(),
        })
    }
}

/// What was asked and what was scripted are not the same.
#[derive(Clone, PartialEq, Eq)]
pub struct ScriptError {
    unexpected: Vec<String>,
    unused: Vec<String>,
}

impl ScriptError {
    /// What strayed in a conversation: what was asked and not scripted, and
    /// what was scripted and not asked, or nothing where both are empty.
    #[cfg(feature = "socket")]
    pub(crate) fn of(unexpected: Vec<String>, unused: Vec<String>) -> Result<(), Self> {
        if unexpected.is_empty() && unused.is_empty() {
            return Ok(());
        }
        Err(Self { unexpected, unused })
    }

    /// The kind of the error, in `snake_case`: the name it has in every
    /// language, whatever its message is worded as. It has one.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        "strayed"
    }
}

impl fmt::Display for ScriptError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("what was asked is not what was scripted")?;
        for shown in &self.unexpected {
            write!(f, "\n- asked, and not scripted: {shown}")?;
        }
        for shown in &self.unused {
            write!(f, "\n- scripted, and not asked: {shown}")?;
        }
        Ok(())
    }
}

/// The list as it reads, for the test that unwraps it.
impl fmt::Debug for ScriptError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

impl std::error::Error for ScriptError {}
