//! Google's OAuth 2.0 service: where every token is asked for, who it says
//! issues its tokens, and how long it lets a token and an assertion last.
//!
//! Its discovery document is published at [`ISSUER`] and names it as it
//! was asked, so [`Metadata::read`](crate::Metadata::read) reads it as any
//! other (<https://developers.google.com/identity/openid-connect/openid-connect>,
//! "Discovery document").

use std::time::Duration;

/// Where every Google token is asked for: a refresh token exchanged, a
/// code redeemed, and a service account's assertion presented
/// (<https://developers.google.com/identity/protocols/oauth2/web-server>,
/// "Refreshing an access token";
/// <https://developers.google.com/identity/protocols/oauth2/service-account>,
/// whose assertion's `aud` is "always" this URL).
pub const TOKEN_URL: &str = "https://oauth2.googleapis.com/token";

/// The issuer Google's discovery document names, and the one its ID tokens
/// name most often.
pub const ISSUER: &str = "https://accounts.google.com";

/// Every issuer a Google ID token may name: [`ISSUER`], and the same
/// without its scheme, which Google writes too, so a check that takes only
/// one refuses tokens Google issued
/// (<https://developers.google.com/identity/openid-connect/openid-connect>,
/// "Validating an ID token").
pub const ID_TOKEN_ISSUERS: [&str; 2] = [ISSUER, "accounts.google.com"];

/// How long a token lasts, and the longest an assertion may: "a maximum of
/// 1 hour after the issued time" (the service account page above), which is
/// the lifetime an [`Assertion`](crate::Assertion) for Google is given.
pub const LIFETIME: Duration = Duration::from_secs(3600);

/// Google's security token service, where a token from another issuer,
/// such as a CI job's, is exchanged (RFC 8693) for a federated one by
/// Workload Identity Federation
/// (<https://cloud.google.com/iam/docs/reference/sts/rest/v1/TopLevel/token>).
pub const STS_TOKEN_URL: &str = "https://sts.googleapis.com/v1/token";

/// The audience a token exchange at [`STS_TOKEN_URL`] names for the
/// workload identity provider `provider`, given by its full resource name,
/// `projects/…/locations/global/workloadIdentityPools/…/providers/…`. It is
/// the provider's name after `//iam.googleapis.com/`, which is no URL, as
/// the same page gives it.
#[must_use]
pub fn workload_audience(provider: &str) -> String {
    format!("//iam.googleapis.com/{provider}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::WellKnown;

    #[test]
    fn the_issuers_discovery_document_is_where_google_publishes_it() {
        assert_eq!(
            WellKnown::OpenIdConfiguration.url(ISSUER).unwrap(),
            "https://accounts.google.com/.well-known/openid-configuration"
        );
        assert!(ID_TOKEN_ISSUERS.contains(&ISSUER));
    }

    #[test]
    fn a_providers_audience_is_its_name_under_iam() {
        assert_eq!(
            workload_audience("projects/1/locations/global/workloadIdentityPools/p/providers/q"),
            "//iam.googleapis.com/projects/1/locations/global/workloadIdentityPools/p/providers/q"
        );
    }
}
