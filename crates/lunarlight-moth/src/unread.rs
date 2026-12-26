//! Why a request's body was not read whole.

use crate::refusal::Refusal;

/// Why a host could not read the body of a request whose head it read,
/// which it tells the application with
/// [`App::answer_unread`](crate::App::answer_unread).
///
/// No handler is handed part of a body, as it would act on what was never
/// sent. The application refuses the request itself, so that its client
/// meets the refusal every other request meets, with the request's id, its
/// CORS and its line in the log, on every host alike.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Unread {
    /// The body did not arrive in the time the host waits for one:
    /// [`Refusal::Late`].
    Late,
    /// The body broke off before its end, or was sent as no body is
    /// written: [`Refusal::Broken`].
    Broken,
}

impl From<Unread> for Refusal {
    fn from(unread: Unread) -> Self {
        match unread {
            Unread::Late => Self::Late,
            Unread::Broken => Self::Broken,
        }
    }
}

#[cfg(test)]
mod tests;
