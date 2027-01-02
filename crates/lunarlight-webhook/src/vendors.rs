//! The catalogue: how each known vendor proves that a delivery is its own.
//!
//! Every row follows the vendor's own documentation, which
//! `.docs/webhook-vendors.md` links, with the vendors that prove nothing and
//! so have no row.

use crate::scheme::{
    Algorithm, Carried, Encoding, FIVE_MINUTES, Hash, KeyForm, Part, SIGNED_BODY, STAMP_LABEL,
    STAMPED, Scheme, Time, Unit,
};

/// A time in Unix seconds, in a header of its own that the row names.
const SENT_AT: Time<'static> = Time {
    header: None,
    unit: Unit::Seconds,
    tolerance: FIVE_MINUTES,
};

/// Standard Webhooks, signed with a shared secret (`whsec_…`).
pub const STANDARD_WEBHOOKS: Scheme<'static> = Scheme {
    name: "standard_webhooks",
    carried: Carried::Labelled {
        header: "webhook-signature",
        label: "v1,",
    },
    encoding: Encoding::Base64,
    key: KeyForm::Base64 { prefix: "whsec_" },
    content: &[
        Part::Id,
        Part::Text("."),
        Part::Time,
        Part::Text("."),
        Part::Body,
    ],
    time: Some(Time {
        header: Some("webhook-timestamp"),
        ..SENT_AT
    }),
    id: Some("webhook-id"),
    ..SIGNED_BODY
};

/// Standard Webhooks, signed with the vendor's private key (`v2a`).
///
/// The key is the public one (`whpk_…`), and its id the endpoint id the
/// vendor gave with it, which the signature covers.
pub const STANDARD_WEBHOOKS_ASYMMETRIC: Scheme<'static> = Scheme {
    name: "standard_webhooks_asymmetric",
    carried: Carried::Labelled {
        header: "webhook-signature",
        label: "v2a,",
    },
    algorithm: Algorithm::Ed25519OfSha256,
    key: KeyForm::Base64 { prefix: "whpk_" },
    content: &[
        Part::KeyId,
        Part::Text("."),
        Part::Id,
        Part::Text("."),
        Part::Time,
        Part::Text("."),
        Part::Body,
    ],
    ..STANDARD_WEBHOOKS
};

/// GitHub.
pub const GITHUB: Scheme<'static> = Scheme {
    name: "github",
    carried: Carried::Whole {
        header: "x-hub-signature-256",
        prefix: "sha256=",
    },
    ..SIGNED_BODY
};

/// Forgejo and Gitea, which sign alike: a hex HMAC-SHA256 of the body, in a
/// header named after each. Forgejo sends Gitea's header beside its own, so
/// its own is read where it is there, and Gitea's otherwise.
///
/// One row serves both, so a delivery has one id whichever header carried
/// its signature. Both also sign as GitHub does, which [`GITHUB`] reads.
pub const FORGEJO_GITEA: Scheme<'static> = Scheme {
    name: "forgejo_gitea",
    carried: Carried::Either {
        header: "x-forgejo-signature",
        or: "x-gitea-signature",
        prefix: "",
    },
    ..SIGNED_BODY
};

/// GitLab, with a signing token.
pub const GITLAB: Scheme<'static> = Scheme {
    name: "gitlab",
    ..STANDARD_WEBHOOKS
};

/// GitLab, with the older secret token, which signs nothing.
pub const GITLAB_TOKEN: Scheme<'static> = Scheme {
    name: "gitlab_token",
    ..Scheme::token("x-gitlab-token")
};

/// Stripe.
pub const STRIPE: Scheme<'static> = Scheme {
    name: "stripe",
    carried: Carried::Stamped {
        header: "stripe-signature",
        label: STAMP_LABEL,
    },
    ..STAMPED
};

/// Slack.
pub const SLACK: Scheme<'static> = Scheme {
    name: "slack",
    carried: Carried::Whole {
        header: "x-slack-signature",
        prefix: "v0=",
    },
    content: &[Part::Text("v0:"), Part::Time, Part::Text(":"), Part::Body],
    time: Some(Time {
        header: Some("x-slack-request-timestamp"),
        ..SENT_AT
    }),
    ..SIGNED_BODY
};

/// Discord's interactions and webhook events. The key is the application's
/// public key.
pub const DISCORD: Scheme<'static> = Scheme {
    name: "discord",
    carried: Carried::Whole {
        header: "x-signature-ed25519",
        prefix: "",
    },
    algorithm: Algorithm::Ed25519,
    key: KeyForm::Hex,
    content: &[Part::Time, Part::Body],
    time: Some(Time {
        header: Some("x-signature-timestamp"),
        ..SENT_AT
    }),
    ..SIGNED_BODY
};

/// Shopify. The key is the app's client secret.
pub const SHOPIFY: Scheme<'static> = Scheme {
    name: "shopify",
    carried: Carried::Whole {
        header: "x-shopify-hmac-sha256",
        prefix: "",
    },
    encoding: Encoding::Base64,
    ..SIGNED_BODY
};

/// `WooCommerce`.
pub const WOOCOMMERCE: Scheme<'static> = Scheme {
    name: "woocommerce",
    carried: Carried::Whole {
        header: "x-wc-webhook-signature",
        prefix: "",
    },
    encoding: Encoding::Base64,
    ..SIGNED_BODY
};

/// Mollie's webhooks with a signing secret. Its classic webhooks, which carry
/// an id and nothing else, are not signed.
pub const MOLLIE: Scheme<'static> = Scheme {
    name: "mollie",
    carried: Carried::Several {
        header: "x-mollie-signature",
        prefix: "sha256=",
    },
    ..SIGNED_BODY
};

/// Mailchimp's webhooks that were made with a signing secret.
pub const MAILCHIMP: Scheme<'static> = Scheme {
    name: "mailchimp",
    carried: Carried::Stamped {
        header: "x-mailchimp-signature",
        label: STAMP_LABEL,
    },
    ..STAMPED
};

/// Calendly, whose documentation gives a delivery three minutes.
pub const CALENDLY: Scheme<'static> = Scheme {
    name: "calendly",
    carried: Carried::Stamped {
        header: "calendly-webhook-signature",
        label: STAMP_LABEL,
    },
    time: Some(Time {
        header: None,
        unit: Unit::Seconds,
        tolerance: 180,
    }),
    ..STAMPED
};

/// A Matrix homeserver calling an application service. The key is the
/// `hs_token` of the service's registration, which the homeserver sends as a
/// bearer token and which signs nothing. The `Authorization` it is in is
/// read as `http` reads credentials, so `bearer` is as good as `Bearer`.
///
/// The `access_token` in the query, which homeservers sent before version 1.4
/// of the specification, is not read: since that version the header is
/// required. The specification answers a refusal with a 403 and the error
/// code `M_FORBIDDEN`.
///
/// A transaction is sent again under the same id in its path until it is
/// answered, and nothing signs that id, so it is the service's to remember.
pub const MATRIX_APPSERVICE: Scheme<'static> = Scheme {
    name: "matrix_appservice",
    carried: Carried::AuthScheme { name: "Bearer" },
    ..Scheme::token("")
};

/// Meta: Facebook, Instagram and `WhatsApp`. The key is the app secret.
pub const META: Scheme<'static> = Scheme {
    name: "meta",
    ..GITHUB
};

/// Twilio. It signs the address it sends to, so it is verified with
/// [`verify_sent`](crate::verify_sent).
///
/// The key is the account's auth token, or a shared key with its id.
pub const TWILIO: Scheme<'static> = Scheme {
    name: "twilio",
    carried: Carried::Whole {
        header: "x-twilio-signature",
        prefix: "",
    },
    encoding: Encoding::Base64,
    algorithm: Algorithm::Hmac(Hash::Sha1),
    content: &[Part::Url, Part::Fields],
    settings: Some("x-twilio-webhooks-signature-settings"),
    ..SIGNED_BODY
};

/// `HubSpot`'s third signature. It signs the address it sends to, so it is
/// verified with [`verify_sent`](crate::verify_sent).
pub const HUBSPOT: Scheme<'static> = Scheme {
    name: "hubspot",
    carried: Carried::Whole {
        header: "x-hubspot-signature-v3",
        prefix: "",
    },
    encoding: Encoding::Base64,
    content: &[Part::Method, Part::DecodedUrl, Part::Body, Part::Time],
    time: Some(Time {
        header: Some("x-hubspot-request-timestamp"),
        unit: Unit::Milliseconds,
        ..SENT_AT
    }),
    ..SIGNED_BODY
};

/// `LinkedIn`. The key is the app's client secret.
pub const LINKEDIN: Scheme<'static> = Scheme {
    name: "linkedin",
    carried: Carried::Whole {
        header: "x-li-signature",
        prefix: "",
    },
    content: &[Part::Text("hmacsha256="), Part::Body],
    ..SIGNED_BODY
};

/// Google Ads lead forms, which send the form's key in the body and sign
/// nothing.
pub const GOOGLE_ADS: Scheme<'static> = Scheme {
    name: "google_ads",
    carried: Carried::Field("google_key"),
    ..Scheme::token("")
};

/// Typeform.
pub const TYPEFORM: Scheme<'static> = Scheme {
    name: "typeform",
    carried: Carried::Whole {
        header: "typeform-signature",
        prefix: "sha256=",
    },
    encoding: Encoding::Base64,
    ..SIGNED_BODY
};

/// Tally.
pub const TALLY: Scheme<'static> = Scheme {
    name: "tally",
    carried: Carried::Whole {
        header: "tally-signature",
        prefix: "",
    },
    encoding: Encoding::Base64,
    ..SIGNED_BODY
};

/// Leat.
pub const LEAT: Scheme<'static> = Scheme {
    name: "leat",
    ..Scheme::body("signature", "", Hash::Sha256, Encoding::Hex)
};

/// Trengo.
pub const TRENGO: Scheme<'static> = Scheme {
    name: "trengo",
    carried: Carried::Paired {
        header: "trengo-signature",
    },
    ..STAMPED
};

/// Weeztix, which sends the webhook's nonce and signs nothing.
pub const WEEZTIX: Scheme<'static> = Scheme {
    name: "weeztix",
    ..Scheme::token("openticket-identifier")
};

/// Pipedrive, which sends the user name and password it was given as HTTP
/// Basic credentials, its scheme in any case, and signs nothing. The key is
/// `<user name>:<password>`.
pub const PIPEDRIVE: Scheme<'static> = Scheme {
    name: "pipedrive",
    carried: Carried::AuthScheme { name: "Basic" },
    encoding: Encoding::Base64,
    ..Scheme::token("")
};

/// Booking Experts, which signs its webhooks and its commands alike: as
/// GitHub does, in a header of its own name. The key is the app's client
/// secret.
pub const BOOKING_EXPERTS: Scheme<'static> = Scheme {
    name: "booking_experts",
    ..Scheme::body("x-be-signature", "sha256=", Hash::Sha256, Encoding::Hex)
};

/// Plug&Pay's webhooks, for a rule that was given a webhook key. A rule
/// without one signs nothing, and its deliveries have no row.
pub const PLUG_AND_PAY: Scheme<'static> = Scheme {
    name: "plug_and_pay",
    ..Scheme::body("x-signature", "", Hash::Sha256, Encoding::Hex)
};

/// `WebinarGeek`, for a webhook that was given a secret. The `ID` header it
/// sends beside the signature is not signed, so it is not the delivery's
/// id; the `id` in the body is signed with the rest of it.
pub const WEBINARGEEK: Scheme<'static> = Scheme {
    name: "webinargeek",
    ..Scheme::body("signature", "sha256=", Hash::Sha256, Encoding::Hex)
};

/// Resos, which signs as Stripe does, in a header of its own name, and
/// gives a delivery five minutes. Its `Resos-Event-Id` header is not
/// signed, so it is not the delivery's id.
///
/// Resos asks that a header with any entry beside `t` and `v1` be refused.
/// Such an entry is passed over here, as Stripe asks: it is signed by
/// nobody, so passing it over takes no delivery that Resos did not sign.
pub const RESOS: Scheme<'static> = Scheme {
    name: "resos",
    ..Scheme::stamped("resos-signature")
};

/// Zapier's connection webhooks.
pub const ZAPIER: Scheme<'static> = Scheme {
    name: "zapier",
    ..STANDARD_WEBHOOKS
};

/// Every vendor of the catalogue.
pub const ALL: &[Scheme<'static>] = &[
    BOOKING_EXPERTS,
    CALENDLY,
    DISCORD,
    FORGEJO_GITEA,
    GITHUB,
    GITLAB,
    GITLAB_TOKEN,
    GOOGLE_ADS,
    HUBSPOT,
    LEAT,
    LINKEDIN,
    MAILCHIMP,
    MATRIX_APPSERVICE,
    META,
    MOLLIE,
    PIPEDRIVE,
    PLUG_AND_PAY,
    RESOS,
    SHOPIFY,
    SLACK,
    STANDARD_WEBHOOKS,
    STANDARD_WEBHOOKS_ASYMMETRIC,
    STRIPE,
    TALLY,
    TRENGO,
    TWILIO,
    TYPEFORM,
    WEBINARGEEK,
    WEEZTIX,
    WOOCOMMERCE,
    ZAPIER,
];

/// The vendor `name`, for a caller that has it from its configuration or
/// from another language.
#[must_use]
pub fn named(name: &str) -> Option<Scheme<'static>> {
    ALL.iter().copied().find(|scheme| scheme.name == name)
}

#[cfg(test)]
mod tests {
    use jiff::Timestamp;
    use lunarlight_crypto_rustcrypto::RustCrypto;
    use lunarlight_http::Headers;
    use lunarlight_secret::Secret;
    use lunarlight_testkit::{StoppedClock, answered};

    use super::*;
    use crate::{Keys, Verified, VerifyError};

    fn verify(
        scheme: &Scheme<'_>,
        headers: &Headers,
        body: &[u8],
        keys: &Keys,
        now: Timestamp,
    ) -> Result<Verified, VerifyError> {
        let verifier = RustCrypto::verifying();
        let clock = StoppedClock::at(now);
        answered(crate::verify(
            &verifier, scheme, headers, body, keys, &clock,
        ))
        .unwrap()
    }

    #[test]
    fn every_vendor_is_found_by_a_name_of_its_own() {
        for scheme in ALL {
            assert_eq!(named(scheme.name()), Some(*scheme));
        }
        assert_eq!(named("nobody"), None);
    }

    #[test]
    fn a_matrix_token_is_printed_nowhere() {
        let token = "an-invented-homeserver-token";
        let keys = Keys::from(Secret::new(token));
        for sent in [format!("Bearer {token}x"), format!("Basic {token}")] {
            let headers = Headers::received([("Authorization", sent.as_str())]);
            let refused = verify(
                &MATRIX_APPSERVICE,
                &headers,
                b"",
                &keys,
                Timestamp::UNIX_EPOCH,
            )
            .err();
            let said = refused.as_ref().map(ToString::to_string);
            let shown = format!("{refused:?} {said:?} {keys:?} {headers:?}");
            assert!(refused.is_some(), "{sent}");
            assert!(!shown.contains(token), "{shown}");
        }
    }

    #[test]
    fn forgejo_and_gitea_are_refused_by_the_header_that_was_read() {
        let refused = |headers: &[(&str, &str)]| {
            let keys = Keys::from(Secret::new("an invented signing secret"));
            let headers = Headers::received(headers.iter().copied());
            verify(&FORGEJO_GITEA, &headers, b"", &keys, Timestamp::UNIX_EPOCH).err()
        };
        let missing = refused(&[("X-Hub-Signature-256", "sha256=00")]);
        assert_eq!(
            missing.map(|refused| refused.to_string()),
            Some("the delivery carries no x-forgejo-signature or x-gitea-signature".to_owned())
        );
        for (headers, read) in [
            (&[("X-Gitea-Signature", "z")][..], "x-gitea-signature"),
            (
                &[("X-Forgejo-Signature", "z"), ("X-Gitea-Signature", "00")][..],
                "x-forgejo-signature",
            ),
        ] {
            let malformed = Some(VerifyError::Malformed {
                what: read.to_owned(),
            });
            assert_eq!(refused(headers), malformed, "{headers:?}");
        }
    }
}
