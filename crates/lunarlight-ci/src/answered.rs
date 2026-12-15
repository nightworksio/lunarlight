//! What an error of a request holds of its answer, read one way for every
//! request here: the refusal the call read, or why nothing answered.

use lunarlight_http::{CallError, HttpError};
use lunarlight_secret::withheld::Quoted;

/// The refusal a call read, or why nothing answered; neither where the
/// error is the request's own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Answered {
    pub(crate) call: Option<CallError>,
    pub(crate) http: Option<HttpError>,
}

impl Answered {
    /// Neither: the error is the request's own.
    pub(crate) const NONE: Self = Self {
        call: None,
        http: None,
    };

    /// The answer to a call that read a refusal.
    pub(crate) const fn called(call: CallError) -> Self {
        Self {
            call: Some(call),
            http: None,
        }
    }

    /// A request nothing answered.
    pub(crate) const fn unanswered(http: HttpError) -> Self {
        Self {
            call: None,
            http: Some(http),
        }
    }

    /// The status the service answered with, where it answered.
    pub(crate) fn status(&self) -> Option<u16> {
        self.call.as_ref().map(CallError::status)
    }

    /// The most bytes of an answer too long that were read, where the call
    /// read one: the limit that held as the client read it.
    pub(crate) fn most(&self) -> Option<usize> {
        self.call.as_ref().and_then(CallError::most)
    }

    /// What a message says of the limit an answer too long was read
    /// within, as every component's error words it, or nothing where the
    /// call read none.
    pub(crate) fn clause(&self) -> String {
        self.call
            .as_ref()
            .and_then(CallError::too_long)
            .map(|long| long.clause().to_string())
            .unwrap_or_default()
    }

    /// What the service said of a refusal, with every credential withheld.
    pub(crate) fn said(&self) -> Option<&str> {
        self.call
            .as_ref()
            .and_then(CallError::said)
            .map(Quoted::as_str)
    }

    /// The error beneath: the call's refusal, or else why nothing answered.
    pub(crate) fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match (&self.call, &self.http) {
            (Some(call), _) => Some(call),
            (None, Some(http)) => Some(http),
            (None, None) => None,
        }
    }
}
