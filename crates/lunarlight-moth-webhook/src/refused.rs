//! Why a delivery to a webhook was refused.

use http::StatusCode;
use lunarlight_moth::{FeatureRefusal, Refusal};
use lunarlight_said::Sentence;
use lunarlight_webhook::VerifyError;

use crate::messages;

/// The request is not a delivery its webhook verifies, as
/// `lunarlight-webhook` says why: `403`; `500` where the application's keys
/// or its address can verify none, and `503` where its store of deliveries
/// did not answer, so that the vendor sends it again.
///
/// Its answer says that it was refused and never why, which would help
/// whoever forged it; the reason, by the name `lunarlight-webhook` gives
/// it and in its own sentence, is in the application's log.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unverified {
    refused: VerifyError,
}

impl Unverified {
    /// Its kind, in `snake_case`: what a caller matches on.
    pub const KIND: &str = "unverified";

    /// Its kind, [`KIND`](Self::KIND), the same in every language. Why it was
    /// refused is the kind of [`refused`](Self::refused).
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        Self::KIND
    }

    /// Why, as `lunarlight-webhook` says it.
    #[must_use]
    pub const fn refused(&self) -> &VerifyError {
        &self.refused
    }

    /// The status it is answered with.
    #[must_use]
    pub const fn status(&self) -> StatusCode {
        match self.refused {
            VerifyError::Unkept { .. } => StatusCode::SERVICE_UNAVAILABLE,
            VerifyError::NoKey | VerifyError::UnusableKey | VerifyError::Unaddressed => {
                StatusCode::INTERNAL_SERVER_ERROR
            }
            _ => StatusCode::FORBIDDEN,
        }
    }

    /// What happened, what it means and what to do: read by whoever sent
    /// the delivery, so it names nothing that was wrong with it.
    const fn explained() -> [Sentence<'static>; 3] {
        [
            messages::explained_unverified_what(),
            messages::undone(),
            messages::explained_unverified_todo(),
        ]
    }
}

// One sentence, which says nothing of what was wrong.
lunarlight_said::says!(Unverified => messages::refused_unverified());

impl std::error::Error for Unverified {}

impl From<VerifyError> for Unverified {
    fn from(refused: VerifyError) -> Self {
        Self { refused }
    }
}

impl From<Unverified> for FeatureRefusal {
    fn from(unverified: Unverified) -> Self {
        let (status, cause) = (unverified.status(), unverified.refused.kind());
        let reason = unverified.refused.to_string();
        let sentence = messages::refused_unverified();
        Self::new(unverified, Unverified::KIND, status)
            .because(Some(cause))
            .reasoned(reason)
            .saying(sentence, Unverified::explained())
    }
}

impl From<Unverified> for Refusal {
    fn from(unverified: Unverified) -> Self {
        FeatureRefusal::from(unverified).into()
    }
}

#[cfg(test)]
mod tests;
