//! A request that cannot be signed, a service that cannot be reached, a
//! secret that cannot be read, an object of S3's that cannot be, and a
//! Lambda event that is not a request, explained.

use lunarlight_http::Credential;
use lunarlight_problem::{Code, Explain, Problem};

use crate::Error;
use crate::lambda::PayloadError;
use crate::s3::{S3Error, S3Kind};
use crate::secrets::{SecretsError, SecretsKind};

/// What it means that a request was not signed: nothing was sent.
const UNSENT: &str = "Nothing was sent to AWS, so nothing was changed there.";

/// Each is a setting to correct: a name, a URL or a credential the
/// application was given. Nothing was sent, so nothing changed at AWS. A
/// credential is refused as every component refuses one.
impl Explain for Error {
    fn explain(&self, code: Code) -> Problem {
        let (what, means, todo) = match self {
            Self::Name => (
                "The AWS region or service is not named as AWS names one.",
                UNSENT,
                "Set the region as AWS writes it, such as eu-west-1, and the service as it signs, such as dynamodb.",
            ),
            Self::Url => (
                "The AWS endpoint is not a URL this can reach.",
                UNSENT,
                "Set the endpoint to an http or https URL of a host, without a login, a query or a fragment.",
            ),
            Self::Expires => (
                "A presigned AWS URL is asked to hold for a time AWS does not honour.",
                UNSENT,
                "Ask for a URL that holds for at least a second and at most seven days.",
            ),
            Self::Credentials => Credential::EXPLAINED,
            Self::Misdirected => (
                "An AWS key is bound to hosts, and the request is to another.",
                UNSENT,
                "Set the endpoint to a host the key is bound to, over https, or bind the key to the endpoint's host where it is read.",
            ),
        };
        Problem::new(code, what, means, todo)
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
                "The secret is asked for in a way Secrets Manager does not take.",
                "Nothing was sent to AWS.",
                "Name the secret by its ARN or its name, and a version or a stage as Secrets Manager writes them.",
            ),
            SecretsKind::Refused => (
                "Secrets Manager refused to give the secret's value.",
                "No secret was read.",
                "Check that the secret exists in the region asked, and that the role may read it and decrypt it with its key.",
            ),
            SecretsKind::TooLong => (
                "Secrets Manager's answer is longer than a secret's value can be.",
                "The answer was not read, so no secret was taken from it.",
                "Check that the endpoint is Secrets Manager's.",
            ),
            SecretsKind::Malformed => (
                "Secrets Manager's answer is not a secret's value.",
                "Nothing was taken from it.",
                "Check that the endpoint is Secrets Manager's.",
            ),
            SecretsKind::NotObject => (
                "The secret holds no JSON object of names and their values.",
                "No value was taken from it.",
                "Write the secret as one JSON object of each name and its value, each name once, as the console writes key/value pairs.",
            ),
            SecretsKind::NotText => (
                "The secret holds a value that is not text, a number, true or false.",
                "No value was taken from it.",
                "Write each value of the secret as text; a list or an object is held as text of its own.",
            ),
        };
        let problem = Problem::new(code, what, means, todo);
        match self.name() {
            Some(name) => problem.with_detail(&format!("The value of {name} is not text.")),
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
                "The S3 object is named in a way S3 does not take.",
                "Nothing was sent to AWS.",
                "Name the bucket as S3 names one, and the object by a key of at most 1024 bytes with no segment that is . or ..",
            ),
            S3Kind::MediaType => (
                "The media type an upload is held to is not one.",
                "Nothing was signed, and nothing was sent to AWS.",
                "Name one as a Content-Type writes it, such as image/png.",
            ),
            S3Kind::Refused => (
                "S3 refused the request for an object.",
                if self.status().is_some_and(|status| status >= 500) {
                    "S3, or what stands before it, failed: a write or a removal may still have been done, though nothing was read."
                } else {
                    "Nothing was read or changed by it."
                },
                "Check that the bucket exists at the endpoint asked, and that the role may read, write and list it.",
            ),
            S3Kind::TooLarge => (
                "The S3 object holds more than the read takes.",
                "It was not read.",
                "Read it with a larger bound, where the object is one to read whole.",
            ),
            S3Kind::Undated => (
                "S3 answered that the object is there, and not when it was last written.",
                "The object is there, and nothing was changed.",
                "Check that the endpoint is S3's or one that speaks its API whole: it leaves out Last-Modified.",
            ),
            S3Kind::Listing => (
                "S3 answered a listing of keys that is not one, or not whole.",
                "No key was read from it, and nothing was changed.",
                "Check that the endpoint is S3's or one that speaks its API whole: it answers ListObjectsV2 with a ListBucketResult.",
            ),
            S3Kind::Part => (
                "An S3 object was not put in parts.",
                "No object was put, and any that was there is there still.",
                "Put 1 to 10000 parts, at an endpoint that is S3's or speaks its API whole: it names each upload and tags each part.",
            ),
            S3Kind::Changed => (
                "The S3 object was replaced or taken away while it was being read.",
                "What was read of it is the start of the old one, and nothing of the new one was read.",
                "Read it again from its start.",
            ),
            S3Kind::Unversioned | S3Kind::Piece => (
                "The S3 object cannot be read a piece at a time.",
                "Nothing was read from the answer, and nothing was changed.",
                "Check that the endpoint is S3's or one that speaks its API whole: it answers a HEAD with a Content-Length and an ETag, and a Range with those bytes.",
            ),
        };
        Problem::new(code, what, means, todo)
    }
}

/// An event is Lambda's, or whatever invoked the function in its place; a
/// response's status is the function's own.
impl Explain for PayloadError {
    fn explain(&self, code: Code) -> Problem {
        let (what, means, todo) = match self {
            Self::NotHttp => (
                "The Lambda event is not an HTTP request of payload 2.0.",
                "It was not answered as a request.",
                "Invoke the function through its function URL, or an HTTP API whose integration sends payload format 2.0.",
            ),
            Self::Status => (
                "The response's status is one Lambda does not answer with.",
                "No response was written.",
                "Answer with a status from 100 to 599.",
            ),
            Self::Unreadable
            | Self::TooLarge
            | Self::TooDeep
            | Self::Repeated
            | Self::Malformed => (
                "The Lambda event is not a request as Lambda writes one.",
                "It was not answered as a request.",
                "Check what invoked the function: Lambda writes no such event, and a larger one is read where the limits are raised.",
            ),
        };
        Problem::new(code, what, means, todo)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
        }
        assert_eq!(
            UNSENT,
            "Nothing was sent to AWS, so nothing was changed there."
        );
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
