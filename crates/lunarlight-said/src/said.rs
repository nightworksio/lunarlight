//! What was said: an id and its arguments, in no language.

use std::fmt;

use crate::Argument;

/// Who an argument may be shown to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Marking {
    /// Whoever reads the message.
    Public,
    /// Whoever holds the value the message was made of, and nobody else
    /// unless the application says so: a text a stranger sent, or a path on
    /// the machine it runs on.
    Private,
}

/// An argument by its name, with who may see it.
#[derive(Clone, PartialEq, Eq)]
pub struct Given<'a> {
    name: &'static str,
    marking: Marking,
    argument: Argument<'a>,
}

impl<'a> Given<'a> {
    /// The name the message knows it by.
    #[must_use]
    pub const fn name(&self) -> &'static str {
        self.name
    }

    /// Who may see it.
    #[must_use]
    pub const fn marking(&self) -> Marking {
        self.marking
    }

    /// The value, whoever may see it: whoever asks for it is asked to read
    /// the [`marking`](Self::marking) first.
    #[must_use]
    pub const fn argument(&self) -> &Argument<'a> {
        &self.argument
    }
}

/// The value of a public one alone, and of a text or a list of them none.
impl fmt::Debug for Given<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.marking {
            Marking::Public => write!(f, "{}: {:?}", self.name, self.argument),
            Marking::Private => write!(f, "{}: [withheld]", self.name),
        }
    }
}

/// What was said: a message's id with its arguments, in no language.
///
/// The id is the message's in its catalog, `locale.tag.too_long`, which is
/// the same in every language and stays the same where the message is
/// reworded.
///
/// Its `Debug` shows the value of a public argument alone, and no text
/// whoever may see it, as an [`Argument`] shows none.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Said<'a> {
    id: &'static str,
    arguments: Vec<Given<'a>>,
}

impl<'a> Said<'a> {
    /// The message `id`, with no argument.
    #[must_use]
    pub const fn new(id: &'static str) -> Self {
        Self {
            id,
            arguments: Vec::new(),
        }
    }

    /// The same, with the argument `name`, which whoever reads the message
    /// may see.
    #[must_use]
    pub fn public(self, name: &'static str, argument: impl Into<Argument<'a>>) -> Self {
        self.with(name, Marking::Public, argument.into())
    }

    /// The same, with the argument `name`, which leaves neither in
    /// [`json`](Self::json) nor in a `Debug`.
    #[must_use]
    pub fn private(self, name: &'static str, argument: impl Into<Argument<'a>>) -> Self {
        self.with(name, Marking::Private, argument.into())
    }

    fn with(mut self, name: &'static str, marking: Marking, argument: Argument<'a>) -> Self {
        self.arguments.push(Given {
            name,
            marking,
            argument,
        });
        self
    }

    /// The message's id.
    #[must_use]
    pub const fn id(&self) -> &'static str {
        self.id
    }

    /// Its arguments, in the order they were given.
    #[must_use]
    pub fn arguments(&self) -> &[Given<'a>] {
        &self.arguments
    }

    /// The same as whoever reads the message may see it: each private
    /// argument, a nested message's too, [`Argument::Withheld`].
    #[must_use]
    pub fn shown(self) -> Self {
        let arguments = self.arguments.into_iter().map(|given| Given {
            argument: match (given.marking, given.argument) {
                (Marking::Private, _) => Argument::Withheld,
                (Marking::Public, Argument::Said(said)) => Argument::Said(said.shown()),
                (Marking::Public, argument) => argument,
            },
            ..given
        });
        Self {
            id: self.id,
            arguments: arguments.collect(),
        }
    }

    /// The same, with each text, and each of a list, as `held` answers it,
    /// whoever may see it, and those of a nested message: for whoever keeps
    /// what was said and has to withhold from it what was in a text.
    #[must_use]
    pub fn with_texts(self, held: &mut dyn FnMut(&str) -> String) -> Self {
        self.each(&mut |argument| argument.with_texts(held))
    }

    /// The same with every value [withheld](Argument::Withheld), a nested
    /// message's too, but a [`Name`](crate::Name), which is one of the
    /// program's own words and no value.
    #[must_use]
    pub fn without_values(self) -> Self {
        self.each(&mut |argument| match argument {
            Argument::Name(name) => Argument::Name(name),
            Argument::Said(said) => Argument::Said(said.without_values()),
            _ => Argument::Withheld,
        })
    }

    /// The same with each argument as `made` answers it.
    fn each(self, made: &mut dyn FnMut(Argument<'a>) -> Argument<'a>) -> Self {
        let arguments = self.arguments.into_iter().map(|given| Given {
            argument: made(given.argument),
            ..given
        });
        Self {
            id: self.id,
            arguments: arguments.collect(),
        }
    }

    /// Whether whoever reads the message may see all of it: no argument is
    /// private or withheld, a nested message's neither.
    #[must_use]
    pub fn is_open(&self) -> bool {
        self.arguments.iter().all(|given| match &given.argument {
            Argument::Withheld => false,
            Argument::Said(said) => given.marking == Marking::Public && said.is_open(),
            _ => given.marking == Marking::Public,
        })
    }

    /// The same, holding every text itself, for a value that outlives what
    /// it was made of.
    #[must_use]
    pub fn into_owned(self) -> Said<'static> {
        let arguments = self.arguments.into_iter().map(|given| Given {
            name: given.name,
            marking: given.marking,
            argument: given.argument.into_owned(),
        });
        Said {
            id: self.id,
            arguments: arguments.collect(),
        }
    }
}

#[cfg(test)]
mod tests;
