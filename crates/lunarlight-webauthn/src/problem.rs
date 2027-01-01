//! A relying party not built, a ceremony not begun, a passkey refused, or
//! the metadata of authenticator models not taken, explained.

use lunarlight_problem::{Code, Explain, Problem};
use lunarlight_said::Sentence;

use crate::{Error, Kind, MetadataError, MetadataKind, explained};

/// What happened, what it means and what to do.
type Explained = (Sentence<'static>, Sentence<'static>, Sentence<'static>);

impl Explain for Error {
    fn explain(&self, code: Code) -> Problem {
        let (what, means, todo) = setting(self.reason()).unwrap_or_else(|| refusal(self.reason()));
        Problem::saying(code, &what, &means, &todo).detailed(self)
    }
}

impl Explain for MetadataError {
    fn explain(&self, code: Code) -> Problem {
        let (what, todo) = match self.reason() {
            MetadataKind::Unanswered(_) => (
                explained::explained_metadata_unanswered_what(),
                explained::explained_metadata_unanswered_todo(),
            ),
            MetadataKind::Answered => (
                explained::explained_metadata_answered_what(),
                explained::explained_metadata_answered_todo(),
            ),
            MetadataKind::TooLong => (
                explained::explained_metadata_too_long_what(),
                explained::explained_metadata_too_long_todo(),
            ),
            MetadataKind::Chain => (
                explained::explained_metadata_chain_what(),
                explained::explained_metadata_chain_todo(),
            ),
            MetadataKind::Signer => (
                explained::explained_metadata_signer_what(),
                explained::explained_metadata_signer_todo(),
            ),
            MetadataKind::Older | MetadataKind::Expired => (
                explained::explained_metadata_stale_what(),
                explained::explained_metadata_stale_todo(),
            ),
            _ => (
                explained::explained_metadata_unread_what(),
                explained::explained_metadata_unread_todo(),
            ),
        };
        Problem::saying(code, &what, &explained::explained_metadata_untaken(), &todo).detailed(self)
    }
}

/// What happened, what it means and what to do, where the relying party's
/// configuration or the caller's own values are wrong.
fn setting(kind: Kind) -> Option<Explained> {
    Some(match kind {
        Kind::Configuration => (
            explained::explained_configuration_what(),
            explained::explained_unbuilt(),
            explained::explained_configuration_todo(),
        ),
        Kind::RpId => (
            explained::explained_rp_id_what(),
            explained::explained_unbuilt(),
            explained::explained_rp_id_todo(),
        ),
        Kind::AppId => (
            explained::explained_app_id_what(),
            explained::explained_unbuilt(),
            explained::explained_app_id_todo(),
        ),
        Kind::AndroidApps => (
            explained::explained_android_apps_what(),
            explained::explained_unbuilt(),
            explained::explained_android_apps_todo(),
        ),
        Kind::Origins => (
            explained::explained_origins_what(),
            explained::explained_unbuilt(),
            explained::explained_origins_todo(),
        ),
        Kind::TopOrigins => (
            explained::explained_top_origins_what(),
            explained::explained_unbuilt(),
            explained::explained_top_origins_todo(),
        ),
        Kind::Algorithms => (
            explained::explained_algorithms_what(),
            explained::explained_unbuilt(),
            explained::explained_algorithms_todo(),
        ),
        Kind::Formats => (
            explained::explained_formats_what(),
            explained::explained_unbuilt(),
            explained::explained_formats_todo(),
        ),
        Kind::Roots => (
            explained::explained_roots_what(),
            explained::explained_unbuilt(),
            explained::explained_roots_todo(),
        ),
        Kind::StatusList => (
            explained::explained_status_list_what(),
            explained::explained_unbuilt(),
            explained::explained_status_list_todo(),
        ),
        Kind::Models => (
            explained::explained_models_what(),
            explained::explained_unbuilt(),
            explained::explained_models_todo(),
        ),
        Kind::Lifetime => (
            explained::explained_lifetime_what(),
            explained::explained_unbuilt(),
            explained::explained_lifetime_todo(),
        ),
        Kind::User => (
            explained::explained_user_what(),
            explained::explained_unbegun(),
            explained::explained_user_todo(),
        ),
        Kind::Listed => (
            explained::explained_listed_what(),
            explained::explained_unbegun(),
            explained::explained_listed_todo(),
        ),
        Kind::Random => (
            explained::explained_random_what(),
            explained::explained_unbegun(),
            explained::explained_random_todo(),
        ),
        Kind::Record => (
            explained::explained_record_what(),
            explained::explained_unread(),
            explained::explained_record_todo(),
        ),
        Kind::AppKey => (
            explained::explained_app_key_what(),
            explained::explained_unread(),
            explained::explained_app_key_todo(),
        ),
        Kind::Ceremony => (
            explained::explained_ceremony_what(),
            explained::explained_unread(),
            explained::explained_ceremony_todo(),
        ),
        _ => return None,
    })
}

/// What happened, what it means and what to do, where the browser's
/// answer was refused.
const fn refusal(kind: Kind) -> Explained {
    match kind {
        Kind::Response => (
            explained::explained_response_what(),
            explained::explained_refused(),
            explained::explained_response_todo(),
        ),
        Kind::Expired => (
            explained::explained_expired_what(),
            explained::explained_refused(),
            explained::explained_expired_todo(),
        ),
        Kind::ModelsExpired => (
            explained::explained_models_expired_what(),
            explained::explained_refused(),
            explained::explained_models_expired_todo(),
        ),
        Kind::Unverifiable => (
            explained::explained_unverifiable_what(),
            explained::explained_refused(),
            explained::explained_unverifiable_todo(),
        ),
        _ => (
            explained::explained_probed_what(),
            explained::explained_refused(),
            explained::explained_probed_todo(),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lunarlight_http::UnansweredKind;

    const UNBUILT: &str = "The relying party was not built, so no ceremony can begin.";
    const UNBEGUN: &str = "No ceremony was begun, and nothing was handed to the browser.";
    const UNREAD: &str = "Nothing was checked.";
    const REFUSED: &str = "The passkey was not taken: nothing was registered and nobody signed in. Show the person one refusal whatever the reason, and ask them to try again.";
    const UNTAKEN_LIST: &str =
        "No list of models was read from it, and the one held stands as it did.";
    const PROBED: &str = "Log the reason; tell the person only that it did not work, since a refusal that names its reason answers whoever probes it.";

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        UNTAKEN = "ACME-1" { status: 422, title: "Passkey refused", docs: "Try again." }
    }

    #[test]
    fn each_refusal_says_what_happened_and_what_to_do() {
        let cases = [
            (Kind::Configuration, UNBUILT, "JSON object"),
            (Kind::RpId, UNBUILT, "example.org"),
            (Kind::Origins, UNBUILT, "scheme is android."),
            (Kind::TopOrigins, UNBUILT, "framed"),
            (Kind::Algorithms, UNBUILT, "Ed448"),
            (Kind::Formats, UNBUILT, "none and packed"),
            (Kind::Roots, UNBUILT, "reach none"),
            (Kind::StatusList, UNBUILT, "android.googleapis.com"),
            (Kind::Models, UNBUILT, "its own roots"),
            (Kind::ModelsExpired, REFUSED, "again"),
            (Kind::Model, REFUSED, PROBED),
            (Kind::ModelStatus, REFUSED, PROBED),
            (Kind::Revoked, REFUSED, PROBED),
            (Kind::Lifetime, UNBUILT, "10 minutes"),
            (Kind::User, UNBEGUN, "random bytes"),
            (Kind::Listed, UNBEGUN, "64"),
            (Kind::Random, UNBEGUN, "source of random"),
            (Kind::Record, UNREAD, "whole"),
            (Kind::AppId, UNBUILT, "Team ID"),
            (Kind::AndroidApps, UNBUILT, "package name"),
            (Kind::AndroidApp, REFUSED, PROBED),
            (Kind::SecurityLevel, REFUSED, PROBED),
            (Kind::RootOfTrust, REFUSED, PROBED),
            (Kind::AppKey, UNREAD, "last assertion"),
            (Kind::KeyId, REFUSED, PROBED),
            (Kind::Ceremony, UNREAD, "sealed"),
            (Kind::Response, REFUSED, "toJSON()"),
            (Kind::Expired, REFUSED, "again"),
            (Kind::Unverifiable, REFUSED, "every algorithm"),
            (Kind::Signature, REFUSED, PROBED),
            (Kind::Origin, REFUSED, PROBED),
        ];
        for (kind, means, todo) in cases {
            let error = Error::new(kind);
            let problem = error.explain(UNTAKEN);
            assert_eq!(problem.code(), UNTAKEN);
            assert_eq!(problem.means(), means);
            assert_ne!(problem.what(), "");
            assert!(problem.todo().contains(todo), "{kind:?}");
            assert_eq!(problem.detail(), Some(error.to_string().as_str()));
            // What to do is of the same group as what happened: the kind's
            // own, or the one of every refusal that is probed.
            let said = problem.said().unwrap();
            let group = if todo == PROBED {
                "probed"
            } else {
                kind.name()
            };
            for (sentence, part) in [(said.what(), "what"), (said.todo(), "todo")] {
                let id = format!("webauthn.explained.{group}.{part}");
                assert_eq!(sentence.id(), id, "{kind:?}");
            }
        }
    }

    #[test]
    fn metadata_not_taken_says_what_happened_and_what_to_do() {
        let unanswered = MetadataKind::Unanswered(UnansweredKind::TimedOut);
        let cases = [
            (unanswered, "did not answer", "reached"),
            (MetadataKind::Answered, "with no metadata", "address"),
            (MetadataKind::TooLong, "longer", "ten megabytes"),
            (MetadataKind::Chain, "certificates", "revocation lists"),
            (MetadataKind::Signer, "by another", "made out to"),
            (MetadataKind::Older, "newest", "clock"),
            (MetadataKind::Expired, "newest", "clock"),
            (MetadataKind::Unreadable, "cannot be read", "whole"),
            (MetadataKind::Algorithm, "cannot be read", "whole"),
            (MetadataKind::Signature, "does not hold", "whole"),
            (MetadataKind::Contents, "cannot be read", "whole"),
        ];
        for (kind, what, todo) in cases {
            let error = MetadataError::new(kind);
            let problem = error.explain(UNTAKEN);
            assert_eq!(problem.code(), UNTAKEN);
            assert_eq!(problem.means(), UNTAKEN_LIST);
            assert!(problem.what().contains(what), "{kind:?}");
            assert!(problem.todo().contains(todo), "{kind:?}");
            assert_eq!(problem.detail(), Some(error.to_string().as_str()));
        }
    }
}
