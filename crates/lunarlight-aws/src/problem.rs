//! A request that cannot be signed, credentials and a region that are not
//! had, a service that cannot be reached, a secret that cannot be read, an
//! object of S3's that cannot be, and a Lambda event that is not a request,
//! explained.

use lunarlight_http::Credential;
use lunarlight_problem::{Code, Explain, Problem};

use crate::lambda::PayloadError;
use crate::messages;
use crate::s3::{S3Error, S3Kind};
use crate::secrets::{SecretsError, SecretsKind};
use crate::{CredentialsError, CredentialsKind, Error, NoRegion};

/// Each is a setting to correct: a name, a URL or a credential the
/// application was given. Nothing was sent, so nothing changed at AWS. A
/// credential is refused as every component refuses one.
impl Explain for Error {
    fn explain(&self, code: Code) -> Problem {
        let unsent = messages::explained_unsent();
        let (what, means, todo) = match self {
            Self::Name => (
                messages::explained_name_what(),
                unsent,
                messages::explained_name_todo(),
            ),
            Self::Url => (
                messages::explained_url_what(),
                unsent,
                messages::explained_url_todo(),
            ),
            Self::Expires => (
                messages::explained_expires_what(),
                unsent,
                messages::explained_expires_todo(),
            ),
            Self::Credentials => Credential::explained(),
            Self::Misdirected => (
                messages::explained_misdirected_what(),
                unsent,
                messages::explained_misdirected_todo(),
            ),
        };
        Problem::saying(code, &what, &means, &todo)
    }
}

/// The region is a setting of whoever runs the program, and none is guessed.
impl Explain for NoRegion {
    fn explain(&self, code: Code) -> Problem {
        Problem::saying(
            code,
            &messages::explained_region_what(),
            &messages::explained_unasked(),
            &messages::explained_region_todo(),
        )
        .detailed(self)
    }
}

/// A setting or a secret is for whoever runs the program to correct, and a
/// refusal for whoever keeps the role; a source that gives none at the moment
/// is asked again. The detail is the error's own sentence, which holds no
/// credential.
impl Explain for CredentialsError {
    fn explain(&self, code: Code) -> Problem {
        let (what, todo) = match self.reason() {
            CredentialsKind::Unset => (
                messages::explained_credentials_unset_what(),
                messages::explained_credentials_unset_todo(),
            ),
            CredentialsKind::Unreadable => (
                messages::explained_credentials_unreadable_what(),
                messages::explained_credentials_unreadable_todo(),
            ),
            CredentialsKind::NotAllowed => (
                messages::explained_credentials_not_allowed_what(),
                messages::explained_credentials_not_allowed_todo(),
            ),
            CredentialsKind::Unavailable => (
                messages::explained_credentials_unavailable_what(),
                messages::explained_credentials_unavailable_todo(),
            ),
            CredentialsKind::Refused => (
                messages::explained_credentials_refused_what(),
                messages::explained_credentials_refused_todo(),
            ),
            CredentialsKind::Malformed => (
                messages::explained_credentials_malformed_what(),
                messages::explained_credentials_malformed_todo(),
            ),
        };
        let means = messages::explained_credentials_means();
        Problem::saying(code, &what, &means, &todo).with_detail(self.detail())
    }
}

/// A request is the caller's to correct; a refusal is the account's, its
/// role's or Secrets Manager's own; an answer that cannot be read is in the
/// way between; and a secret that holds no named values is the operator's
/// to write again.
impl Explain for SecretsError {
    fn explain(&self, code: Code) -> Problem {
        let (what, means, todo) = match self.reason() {
            SecretsKind::Asked => (
                messages::explained_secrets_asked_what(),
                messages::explained_unasked(),
                messages::explained_secrets_asked_todo(),
            ),
            SecretsKind::Refused => (
                messages::explained_secrets_refused_what(),
                messages::explained_secrets_refused_means(),
                messages::explained_secrets_refused_todo(),
            ),
            SecretsKind::TooLong => (
                messages::explained_secrets_too_long_what(),
                messages::explained_secrets_too_long_means(),
                messages::explained_secrets_endpoint(),
            ),
            SecretsKind::Malformed => (
                messages::explained_secrets_malformed_what(),
                messages::explained_secrets_malformed_means(),
                messages::explained_secrets_endpoint(),
            ),
            SecretsKind::NotObject => (
                messages::explained_secrets_not_an_object_what(),
                messages::explained_secrets_untaken(),
                messages::explained_secrets_not_an_object_todo(),
            ),
            SecretsKind::NotText => (
                messages::explained_secrets_not_text_what(),
                messages::explained_secrets_untaken(),
                messages::explained_secrets_not_text_todo(),
            ),
        };
        let problem = Problem::saying(code, &what, &means, &todo);
        // The detail names the member alone: the error's own sentence would
        // say no more, and a refusal's words are the service's.
        match self.name() {
            Some(name) => problem.detailed(&messages::detail_secrets_not_text(name)),
            None => problem,
        }
    }
}

/// A bucket's name or a key is the caller's to correct; a refusal is the
/// account's, its role's or the bucket's, and one with a status of 500 or
/// more S3's own, after which a write or a removal may have been done; an
/// object larger than the read is the read's bound speaking.
impl Explain for S3Error {
    fn explain(&self, code: Code) -> Problem {
        let (what, means, todo) = match self.reason() {
            S3Kind::Bucket | S3Kind::Key => (
                messages::explained_s3_named_what(),
                messages::explained_unasked(),
                messages::explained_s3_named_todo(),
            ),
            S3Kind::MediaType => (
                messages::explained_s3_media_type_what(),
                messages::explained_s3_media_type_means(),
                messages::explained_s3_media_type_todo(),
            ),
            S3Kind::Refused => (
                messages::explained_s3_refused_what(),
                if self.status().is_some_and(|status| status >= 500) {
                    messages::explained_s3_refused_failed()
                } else {
                    messages::explained_s3_refused_unchanged()
                },
                messages::explained_s3_refused_todo(),
            ),
            S3Kind::TooLarge => (
                messages::explained_s3_too_large_what(),
                messages::explained_s3_too_large_means(),
                messages::explained_s3_too_large_todo(),
            ),
            S3Kind::Undated => (
                messages::explained_s3_undated_what(),
                messages::explained_s3_undated_means(),
                messages::explained_s3_undated_todo(),
            ),
            S3Kind::Listing => (
                messages::explained_s3_listing_what(),
                messages::explained_s3_listing_means(),
                messages::explained_s3_listing_todo(),
            ),
            S3Kind::Part => (
                messages::explained_s3_part_what(),
                messages::explained_s3_part_means(),
                messages::explained_s3_part_todo(),
            ),
            S3Kind::Changed => (
                messages::explained_s3_changed_what(),
                messages::explained_s3_changed_means(),
                messages::explained_s3_changed_todo(),
            ),
            S3Kind::Unversioned | S3Kind::Piece => (
                messages::explained_s3_piece_what(),
                messages::explained_s3_piece_means(),
                messages::explained_s3_piece_todo(),
            ),
        };
        Problem::saying(code, &what, &means, &todo)
    }
}

/// An event is Lambda's, or whatever invoked the function in its place; a
/// response's status is the function's own.
impl Explain for PayloadError {
    fn explain(&self, code: Code) -> Problem {
        let (what, means, todo) = match self {
            Self::NotHttp => (
                messages::explained_payload_not_http_what(),
                messages::explained_payload_unanswered(),
                messages::explained_payload_not_http_todo(),
            ),
            Self::Status => (
                messages::explained_payload_status_what(),
                messages::explained_payload_status_means(),
                messages::explained_payload_status_todo(),
            ),
            Self::Unreadable
            | Self::TooLarge
            | Self::TooDeep
            | Self::Repeated
            | Self::Malformed => (
                messages::explained_payload_event_what(),
                messages::explained_payload_unanswered(),
                messages::explained_payload_event_todo(),
            ),
        };
        Problem::saying(code, &what, &means, &todo)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What it means that a request was not signed: nothing was sent.
    const UNSENT: &str = "Nothing was sent to AWS, so nothing was changed there.";

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        AWS = "ACME-3" { status: 500, title: "AWS not reached", docs: "Correct the setting." }
    }

    #[test]
    fn each_error_says_which_setting_to_correct() {
        for (error, (what, means, todo)) in [
            (
                Error::Name,
                (
                    "The AWS region or service is not named as AWS names one.",
                    UNSENT,
                    "Set the region as AWS writes it, such as eu-west-1, and the service as it signs, such as dynamodb.",
                ),
            ),
            (
                Error::Url,
                (
                    "The AWS endpoint is not a URL this can reach.",
                    UNSENT,
                    "Set the endpoint to an http or https URL of a host, without a login, a query or a fragment.",
                ),
            ),
            (
                Error::Expires,
                (
                    "A presigned AWS URL is asked to hold for a time AWS does not honour.",
                    UNSENT,
                    "Ask for a URL that holds for at least a second and at most seven days.",
                ),
            ),
            (Error::Credentials, Credential::EXPLAINED),
            (
                Error::Misdirected,
                (
                    "An AWS key is bound to hosts, and the request is to another.",
                    UNSENT,
                    "Set the endpoint to a host the key is bound to, over https, or bind the key to the endpoint's host where it is read.",
                ),
            ),
        ] {
            let problem = error.explain(AWS);
            assert_eq!(problem.code(), AWS);
            assert_eq!(problem.what(), what);
            assert_eq!(problem.means(), means);
            assert_eq!(problem.todo(), todo);
            assert!(problem.said().is_some());
        }
        assert_eq!(
            UNSENT,
            "Nothing was sent to AWS, so nothing was changed there."
        );
    }

    #[test]
    fn a_region_that_is_not_set_names_the_settings() {
        let problem = NoRegion.explain(AWS);
        assert_eq!(problem.code(), AWS);
        assert_eq!(
            [problem.what(), problem.means(), problem.todo()],
            [
                "No AWS region is set.",
                "Nothing was sent to AWS.",
                "Set `AWS_REGION` or `AWS_DEFAULT_REGION` to the region to reach, such as `eu-west-1`.",
            ]
        );
        assert_eq!(
            problem.detail(),
            Some("neither AWS_REGION nor AWS_DEFAULT_REGION is set")
        );
        assert_eq!(
            problem.detail_said().map(lunarlight_said::Said::id),
            Some("aws.region.unset")
        );
    }

    #[test]
    fn credentials_not_had_say_whose_to_correct_it_is() {
        for (kind, what, todo) in [
            (
                CredentialsKind::Unset,
                "A setting the AWS credentials are found by is not there.",
                "Set what the detail names",
            ),
            (
                CredentialsKind::Unreadable,
                "A secret the AWS credentials are read from, or asked for with, cannot be used.",
                "Write the secret again",
            ),
            (
                CredentialsKind::NotAllowed,
                "The address the AWS credentials are asked of is not one they may be asked of.",
                "Give the address as the platform set it",
            ),
            (
                CredentialsKind::Unavailable,
                "The source of the AWS credentials gives none at the moment.",
                "Try again in a moment",
            ),
            (
                CredentialsKind::Refused,
                "The source of the AWS credentials did not give them to this program.",
                "Check that the role is there",
            ),
            (
                CredentialsKind::Malformed,
                "What the source answered is not AWS credentials.",
                "Check that the address is the one of the source",
            ),
        ] {
            let error = CredentialsError::new(kind, "the source answered 403");
            let problem = error.explain(AWS);
            assert_eq!(problem.code(), AWS);
            assert_eq!(problem.what(), what);
            assert!(problem.means().starts_with("The request was not signed"));
            assert!(problem.todo().starts_with(todo), "{}", problem.todo());
            assert_eq!(problem.detail(), Some("the source answered 403"));
            assert!(problem.said().is_some(), "{kind:?}");
        }
    }

    #[test]
    fn an_object_not_reached_says_whose_to_correct_it_is() {
        use crate::Endpoint;
        use crate::s3::{Bucket, SERVICE, object};
        use lunarlight_http::{Headers, Response};

        let endpoint = Endpoint::regional(SERVICE, "eu-west-1").unwrap();
        let named = Bucket::new("No", &endpoint).unwrap_err().explain(AWS);
        assert_eq!(named.code(), AWS);
        assert_eq!(named.means(), "Nothing was sent to AWS.");
        let bucket = Bucket::new("notes", &endpoint).unwrap();
        let untyped = bucket.upload("kept", "png", 1).unwrap_err().explain(AWS);
        assert_eq!(
            untyped.what(),
            "The media type an upload is held to is not one."
        );
        assert_eq!(
            untyped.means(),
            "Nothing was signed, and nothing was sent to AWS."
        );
        let refused = object(Response::new(403, Headers::new(), ""), 1)
            .unwrap_err()
            .explain(AWS);
        assert_eq!(refused.what(), "S3 refused the request for an object.");
        assert_eq!(refused.means(), "Nothing was read or changed by it.");
        let failed = crate::s3::done(&Response::new(503, Headers::new(), ""))
            .unwrap_err()
            .explain(AWS);
        assert_eq!(
            failed.means(),
            "S3, or what stands before it, failed: a write or a removal may still have been done, though nothing was read."
        );
        let large = object(Response::new(200, Headers::new(), "kept"), 1)
            .unwrap_err()
            .explain(AWS);
        assert_eq!(large.means(), "It was not read.");
        let undated = crate::s3::modified(&Response::new(200, Headers::new(), ""))
            .unwrap_err()
            .explain(AWS);
        assert_eq!(
            undated.what(),
            "S3 answered that the object is there, and not when it was last written."
        );
        assert_eq!(
            undated.means(),
            "The object is there, and nothing was changed."
        );
        let unlisted = crate::s3::listed(&Response::new(200, Headers::new(), ""))
            .unwrap_err()
            .explain(AWS);
        assert_eq!(
            unlisted.what(),
            "S3 answered a listing of keys that is not one, or not whole."
        );
        assert_eq!(
            unlisted.means(),
            "No key was read from it, and nothing was changed."
        );
    }

    #[test]
    fn an_object_in_parts_or_pieces_says_what_the_endpoint_has_to_answer() {
        use crate::s3;
        use lunarlight_http::range::Part;
        use lunarlight_http::{Headers, Response};

        let answer = |status| Response::new(status, Headers::new(), "");
        let first = Part::new(0, 0).unwrap();
        let whole = "Check that the endpoint is S3's or one that speaks its API whole: it answers a HEAD with a Content-Length and an ETag, and a Range with those bytes.";
        let unread = "Nothing was read from the answer, and nothing was changed.";
        let pieces = "The S3 object cannot be read a piece at a time.";
        for (error, what, means, todo) in [
            (
                s3::begun(&answer(200)).unwrap_err(),
                "An S3 object was not put in parts.",
                "No object was put, and any that was there is there still.",
                "Put 1 to 10000 parts, at an endpoint that is S3's or speaks its API whole: it names each upload and tags each part.",
            ),
            (
                s3::piece(answer(412), "", first).unwrap_err(),
                "The S3 object was replaced or taken away while it was being read.",
                "What was read of it is the start of the old one, and nothing of the new one was read.",
                "Read it again from its start.",
            ),
            (s3::stored(&answer(200)).unwrap_err(), pieces, unread, whole),
            (
                s3::piece(answer(200), "", first).unwrap_err(),
                pieces,
                unread,
                whole,
            ),
        ] {
            let problem = error.explain(AWS);
            assert_eq!(problem.code(), AWS);
            assert_eq!(problem.what(), what);
            assert_eq!(problem.means(), means);
            assert_eq!(problem.todo(), todo);
        }
    }

    #[test]
    fn a_secret_not_read_says_whose_to_correct_it_is() {
        use crate::secrets::{GetSecretValue, SecretValue};
        use lunarlight_http::{Headers, Response};
        use lunarlight_said::Said;

        let asked = GetSecretValue::new("").unwrap_err().explain(AWS);
        assert_eq!(asked.code(), AWS);
        assert_eq!(asked.means(), "Nothing was sent to AWS.");
        assert_eq!(asked.detail(), None);
        let read = |status: u16, body: &str| {
            let answer = Response::new(status, Headers::new(), body);
            SecretValue::read(answer).unwrap_err().explain(AWS)
        };
        let refused = read(400, r#"{"__type":"ResourceNotFoundException"}"#);
        assert_eq!(
            refused.what(),
            "Secrets Manager refused to give the secret's value."
        );
        let long = format!(
            r#"{{"SecretString":"{}"}}"#,
            "a".repeat(crate::secrets::MOST_ANSWER_BYTES)
        );
        assert_eq!(
            read(200, &long).means(),
            "The answer was not read, so no secret was taken from it."
        );
        let malformed = read(200, "{}");
        assert_eq!(
            malformed.what(),
            "Secrets Manager's answer is not a secret's value."
        );
        let value = |secret: &str| {
            let body = format!(r#"{{"SecretString":{}}}"#, lunarlight_json::quoted(secret));
            let answer = Response::new(200, Headers::new(), body);
            SecretValue::read(answer)
                .unwrap()
                .values()
                .unwrap_err()
                .explain(AWS)
        };
        let not_object = value("hunter2");
        assert_eq!(
            not_object.what(),
            "The secret holds no JSON object of names and their values."
        );
        assert_eq!(not_object.detail(), None);
        let not_text = value(r#"{"LIST":["hunter2"]}"#);
        assert_eq!(
            not_text.todo(),
            "Write each value of the secret as text; a list or an object is held as text of its own."
        );
        assert_eq!(not_text.detail(), Some("The value of LIST is not text."));
        assert_eq!(
            not_text.detail_said().map(Said::id),
            Some("aws.detail.secrets.not_text")
        );
        assert!(not_text.said().is_some());
        for problem in [asked, refused, malformed, not_object, not_text] {
            assert!(!format!("{problem:?}").contains("hunter2"));
        }
    }

    #[test]
    fn an_event_that_is_no_request_says_whose_it_is() {
        for (error, what) in [
            (
                PayloadError::NotHttp,
                "The Lambda event is not an HTTP request of payload 2.0.",
            ),
            (
                PayloadError::Status,
                "The response's status is one Lambda does not answer with.",
            ),
            (
                PayloadError::Unreadable,
                "The Lambda event is not a request as Lambda writes one.",
            ),
            (
                PayloadError::TooLarge,
                "The Lambda event is not a request as Lambda writes one.",
            ),
            (
                PayloadError::TooDeep,
                "The Lambda event is not a request as Lambda writes one.",
            ),
            (
                PayloadError::Repeated,
                "The Lambda event is not a request as Lambda writes one.",
            ),
            (
                PayloadError::Malformed,
                "The Lambda event is not a request as Lambda writes one.",
            ),
        ] {
            let problem = error.explain(AWS);
            assert_eq!(problem.code(), AWS);
            assert_eq!(problem.what(), what);
        }
        assert_eq!(
            PayloadError::Status.explain(AWS).todo(),
            "Answer with a status from 100 to 599."
        );
        assert_eq!(
            PayloadError::NotHttp.explain(AWS).means(),
            "It was not answered as a request."
        );
        assert_eq!(
            PayloadError::Malformed.explain(AWS).todo(),
            "Check what invoked the function: Lambda writes no such event, and a larger one is read where the limits are raised."
        );
    }
}
