//! Why a request held to its key is refused, and what it is answered with.

use std::time::Duration;

use http::header::RETRY_AFTER;
use http::{HeaderValue, StatusCode};
use lunarlight_said::Sentence;

use crate::answer::{Answer, Answered};
use crate::feature::FeatureRefusal;
use crate::messages;
use crate::refusal::{Refusal, whole_seconds};

/// Why [`Idempotent`](crate::Idempotent) refused a request, which the application's refusal is
/// made of.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum IdempotencyRefused {
    /// It names no key: `400`.
    Missing,
    /// Its key cannot be read, or it names more than one: `400`.
    Unread,
    /// Nobody was found to have sent it, so its key is nobody's: `403`.
    Callerless,
    /// Its key was used for another request: `422`.
    Reused,
    /// The first of its key is under way: `409`.
    Busy {
        /// How long until it is no longer thought to be.
        wait: Duration,
    },
    /// The first of its key was begun, and what became of it is not known:
    /// `409`.
    Unsettled,
    /// The first of its key was carried out, and its answer is not given
    /// again: `409`.
    Unkept,
    /// The first of its key, which it waited for, broke off before it was answered, and
    /// the next that is sent is carried out: `409`.
    Broken,
    /// Whoever sent it holds as many keys as
    /// [`OnceBounds::attempts`](lunarlight_store::OnceBounds::attempts) lets it, and none that may be forgotten: `429`.
    Full,
    /// The store did not say whether its key was used: `503`.
    Unavailable,
}

impl IdempotencyRefused {
    /// Its kind, in `snake_case`: what a caller matches on, whatever the
    /// message is worded as.
    #[must_use]
    pub const fn kind(self) -> &'static str {
        match self {
            Self::Missing => "idempotency_key_missing",
            Self::Unread => "idempotency_key_unread",
            Self::Callerless => "idempotency_key_callerless",
            Self::Reused => "idempotency_key_reused",
            Self::Busy { .. } => "idempotency_key_busy",
            Self::Unsettled => "idempotency_key_unsettled",
            Self::Unkept => "idempotency_key_unkept",
            Self::Broken => "idempotency_key_broken",
            Self::Full => "idempotency_key_full",
            Self::Unavailable => "idempotency_key_unavailable",
        }
    }

    /// The status it is answered with.
    #[must_use]
    pub const fn status(self) -> StatusCode {
        match self {
            Self::Missing | Self::Unread => StatusCode::BAD_REQUEST,
            Self::Callerless => StatusCode::FORBIDDEN,
            Self::Reused => StatusCode::UNPROCESSABLE_ENTITY,
            Self::Busy { .. } | Self::Unsettled | Self::Unkept | Self::Broken => {
                StatusCode::CONFLICT
            }
            Self::Full => StatusCode::TOO_MANY_REQUESTS,
            Self::Unavailable => StatusCode::SERVICE_UNAVAILABLE,
        }
    }

    /// What happened, what it means and what to do.
    pub(super) const fn sentences(self) -> [Sentence<'static>; 3] {
        match self {
            Self::Missing => [
                messages::feature_idempotency_missing_what(),
                messages::feature_idempotency_missing_means(),
                messages::feature_idempotency_missing_todo(),
            ],
            Self::Unread => [
                messages::feature_idempotency_unread_what(),
                messages::nothing_done(),
                messages::feature_idempotency_unread_todo(),
            ],
            Self::Callerless => [
                messages::feature_idempotency_callerless_what(),
                messages::feature_idempotency_callerless_means(),
                messages::feature_idempotency_callerless_todo(),
            ],
            Self::Reused => [
                messages::feature_idempotency_reused_what(),
                messages::nothing_done(),
                messages::feature_idempotency_reused_todo(),
            ],
            Self::Busy { .. } => [
                messages::feature_idempotency_busy_what(),
                messages::not_twice(),
                messages::feature_idempotency_busy_todo(),
            ],
            Self::Unsettled => [
                messages::feature_idempotency_unsettled_what(),
                messages::feature_idempotency_unsettled_means(),
                messages::feature_idempotency_unsettled_todo(),
            ],
            Self::Unkept => [
                messages::feature_idempotency_unkept_what(),
                messages::not_twice(),
                messages::feature_idempotency_unkept_todo(),
            ],
            Self::Broken => [
                messages::feature_idempotency_broken_what(),
                messages::feature_idempotency_broken_means(),
                messages::feature_idempotency_broken_todo(),
            ],
            Self::Full => [
                messages::feature_idempotency_full_what(),
                messages::nothing_done(),
                messages::feature_idempotency_full_todo(),
            ],
            Self::Unavailable => [
                messages::feature_idempotency_unavailable_what(),
                messages::nothing_done(),
                messages::feature_idempotency_unavailable_todo(),
            ],
        }
    }

    /// What was refused, as a sentence.
    const fn message(self) -> Sentence<'static> {
        match self {
            Self::Missing => messages::feature_idempotency_missing_detail(),
            Self::Unread => messages::feature_idempotency_unread_detail(),
            Self::Callerless => messages::feature_idempotency_callerless_detail(),
            Self::Reused => messages::feature_idempotency_reused_detail(),
            Self::Busy { .. } => messages::feature_idempotency_busy_detail(),
            Self::Unsettled => messages::feature_idempotency_unsettled_detail(),
            Self::Unkept => messages::feature_idempotency_unkept_detail(),
            Self::Broken => messages::feature_idempotency_broken_detail(),
            Self::Full => messages::feature_idempotency_full_detail(),
            Self::Unavailable => messages::feature_idempotency_unavailable_detail(),
        }
    }
}

lunarlight_said::says!(IdempotencyRefused);

impl std::error::Error for IdempotencyRefused {}

impl From<IdempotencyRefused> for Refusal {
    fn from(refused: IdempotencyRefused) -> Self {
        let feature = FeatureRefusal::new(refused, refused.kind(), refused.status());
        let feature = feature.saying(refused.message(), refused.sentences());
        let IdempotencyRefused::Busy { wait } = refused else {
            return feature.into();
        };
        let wait = HeaderValue::from(whole_seconds(wait));
        feature.header(RETRY_AFTER, wait).into()
    }
}

/// Answered as the refusal it is.
impl Answer for IdempotencyRefused {
    fn answer(self) -> Answered {
        Refusal::from(self).answer()
    }
}
