//! A relying party not built, a ceremony not begun, a passkey refused, or
//! the metadata of authenticator models not taken, explained.

use lunarlight_problem::{Code, Explain, Problem};

use crate::{Error, Kind, MetadataError, MetadataKind};

/// What a configuration that does not hold means.
const UNBUILT: &str = "The relying party was not built, so no ceremony can begin.";

/// What a ceremony that could not begin means.
const UNBEGUN: &str = "No ceremony was begun, and nothing was handed to the browser.";

/// What a stored value that cannot be read means.
const UNREAD: &str = "Nothing was checked.";

/// What a refused ceremony means.
const REFUSED: &str = "The passkey was not taken: nothing was registered and nobody signed in. Show the person one refusal whatever the reason, and ask them to try again.";

/// What metadata that was not taken means.
const UNTAKEN_LIST: &str = "No list of models was read from it, and the one held stands as it did.";

/// What to do about a refusal an attacker could have caused as well as a
/// mistake.
const PROBED: &str = "Log the reason; tell the person only that it did not work, since a refusal that names its reason answers whoever probes it.";

impl Explain for Error {
    fn explain(&self, code: Code) -> Problem {
        let (what, means, todo) = setting(self.reason()).unwrap_or_else(|| refusal(self.reason()));
        Problem::new(code, what, means, todo).with_detail(&self.to_string())
    }
}

impl Explain for MetadataError {
    fn explain(&self, code: Code) -> Problem {
        let (what, todo) = match self.reason() {
            MetadataKind::Unanswered(_) => (
                "The metadata service did not answer.",
                "Check that it can be reached from here, then try again.",
            ),
            MetadataKind::Answered => (
                "The metadata service answered with no metadata.",
                "Check the address metadata is fetched from, and try again later.",
            ),
            MetadataKind::TooLong => (
                "The metadata is longer than is read.",
                "Check that the address is the metadata service's, which answers with some ten megabytes.",
            ),
            MetadataKind::Chain => (
                "The certificates of the metadata are not taken.",
                "Give the roots of the service that signs it, and see that the revocation lists of its authorities can be fetched.",
            ),
            MetadataKind::Signer => (
                "The metadata is signed by another than the metadata service.",
                "Give the name the service's certificate is made out to, and fetch the metadata from that service.",
            ),
            MetadataKind::Older | MetadataKind::Expired => (
                "The metadata is not the newest there is.",
                "Fetch it from the service itself rather than from a copy, and see that this machine's clock is right.",
            ),
            _ => (
                "The metadata cannot be read, or its signature does not hold.",
                "Fetch it again, whole, as the service serves it.",
            ),
        };
        Problem::new(code, what, UNTAKEN_LIST, todo).with_detail(&self.to_string())
    }
}

/// What happened, what it means and what to do, where the relying party's
/// configuration or the caller's own values are wrong.
fn setting(kind: Kind) -> Option<(&'static str, &'static str, &'static str)> {
    Some(match kind {
        Kind::Configuration => (
            "The configuration is not one a relying party is read from.",
            UNBUILT,
            "Write it as a JSON object with id, name and origins, and only the other names a configuration has.",
        ),
        Kind::RpId => (
            "The relying party's id is not a domain.",
            UNBUILT,
            "Give the domain the passkeys are for, in lower case, with no scheme, port or path: example.org.",
        ),
        Kind::AppId => (
            "An App ID is not one App Attest names an app by.",
            UNBUILT,
            "List each App ID once, as the app's Team ID, a dot and its bundle ID: ABCDE12345.com.example.app.",
        ),
        Kind::AndroidApps => (
            "An Android app is not one a key attestation names an app by.",
            UNBUILT,
            "List each app once, by its package name and the SHA-256 of each certificate it is signed with, in base64url.",
        ),
        Kind::Origins => (
            "An origin is one no browser writes.",
            UNBUILT,
            "List each origin once, as https://host with a port only where it is not 443, http://localhost while developing, or an Android app's android:apk-key-hash: origin.",
        ),
        Kind::TopOrigins => (
            "A top origin is one no browser writes.",
            UNBUILT,
            "List each page a ceremony may be framed in once, as https://host.",
        ),
        Kind::Algorithms => (
            "The algorithms are not ones a passkey signs with here.",
            UNBUILT,
            "List COSE numbers once each, such as -8, -7 and -257; ES512 and Ed448 are not checked here.",
        ),
        Kind::Formats => (
            "The attestation formats are not ones read here.",
            UNBUILT,
            "List each format once, such as none and packed, and compound only beside the formats its statements are in.",
        ),
        Kind::Roots => (
            "The roots are not ones an attestation's chain is checked to.",
            UNBUILT,
            "Give each format's roots once each, as certificates in DER in base64, only for the formats that are allowed and never for none or compound; and give roots for every format that vouches by a chain alone, or allow chains that reach none.",
        ),
        Kind::StatusList => (
            "Google's status list is not one an Android key is checked against.",
            UNBUILT,
            "Hand over the JSON Google serves at https://android.googleapis.com/attestation/status, whole, and only where android-key is allowed.",
        ),
        Kind::Models => (
            "The authenticator models are not ones an attestation is held to.",
            UNBUILT,
            "Hand over the list as it was read from the metadata or kept, with a model in it; list only formats that vouch by a chain, not none, and give no roots beside it and no leave for chains that reach none, since each model has its own roots.",
        ),
        Kind::Lifetime => (
            "The challenge's lifetime is out of bounds.",
            UNBUILT,
            "Have a challenge stand between 30 seconds and 10 minutes; 5 minutes is usual.",
        ),
        Kind::User => (
            "The user's handle or a name is out of bounds.",
            UNBEGUN,
            "Give a handle of 1 to 64 random bytes, never a name or an address, and names of at most 1024 bytes.",
        ),
        Kind::Listed => (
            "Too many passkeys are named.",
            UNBEGUN,
            "Name at most 64 of the user's passkeys.",
        ),
        Kind::Random => (
            "No challenge could be drawn.",
            UNBEGUN,
            "Run where the host has a source of random bytes, and try again.",
        ),
        Kind::Record => (
            "A stored passkey's record cannot be read.",
            UNREAD,
            "Keep the record as the relying party wrote it, whole.",
        ),
        Kind::AppKey => (
            "An app's stored key cannot be read.",
            UNREAD,
            "Keep the key as its attestation answered it, written whole, and its counter as the last assertion left it.",
        ),
        Kind::Ceremony => (
            "The pending ceremony cannot be read, or is of the other ceremony.",
            UNREAD,
            "Keep the ceremony as it was begun, sealed where the person could change it, and hand it back with the answer to it.",
        ),
        _ => return None,
    })
}

/// What happened, what it means and what to do, where the browser's
/// answer was refused.
const fn refusal(kind: Kind) -> (&'static str, &'static str, &'static str) {
    match kind {
        Kind::Response => (
            "The browser's answer is not a passkey's response.",
            REFUSED,
            "Send what PublicKeyCredential.toJSON() wrote, whole.",
        ),
        Kind::Expired => (
            "The challenge is not good at this time.",
            REFUSED,
            "Begin the ceremony again.",
        ),
        Kind::ModelsExpired => (
            "The metadata of the authenticator models is overdue.",
            REFUSED,
            "Fetch the metadata again, and build the relying party with what it lists.",
        ),
        Kind::Unverifiable => (
            "The signature could not be checked.",
            REFUSED,
            "Hand over a verifier that checks every algorithm the relying party takes.",
        ),
        _ => ("The passkey's answer did not hold.", REFUSED, PROBED),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lunarlight_http::UnansweredKind;

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        UNTAKEN = "ACME-1" { status: 422, title: "Passkey refused", docs: "Try again." }
    }

    #[test]
    fn each_refusal_says_what_happened_and_what_to_do() {
        let cases = [
            (Kind::Configuration, UNBUILT, "JSON object"),
            (Kind::RpId, UNBUILT, "example.org"),
            (Kind::Origins, UNBUILT, "apk-key-hash"),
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
