//! A request that cannot be signed, a service that cannot be reached, and a
//! secret that cannot be read, explained.

use lunarlight_problem::{Code, Explain, Problem};

use crate::Error;
use crate::secrets::{SecretsError, SecretsKind};

/// Each is a setting to correct: a name or a URL the application was given.
/// Nothing was sent, so nothing changed at AWS.
impl Explain for Error {
    fn explain(&self, code: Code) -> Problem {
        let (what, todo) = match self {
            Self::Name => (
                "The AWS region or service is not named as AWS names one.",
                "Set the region as AWS writes it, such as eu-west-1, and the service as it signs, such as dynamodb.",
            ),
            Self::Url => (
                "The AWS endpoint is not a URL this can reach.",
                "Set the endpoint to an http or https URL of a host, without a login, a query or a fragment.",
            ),
            Self::Expires => (
                "A presigned AWS URL is asked to hold for a time AWS does not honour.",
                "Ask for a URL that holds for at least a second and at most seven days.",
            ),
        };
        Problem::new(
            code,
            what,
            "Nothing was sent to AWS, so nothing was changed there.",
            todo,
        )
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

#[cfg(test)]
mod tests {
    use super::*;

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        AWS = "ACME-3" { status: 500, title: "AWS not reached", docs: "Correct the setting." }
    }

    #[test]
    fn each_error_says_which_setting_to_correct() {
        for (error, what, todo) in [
            (
                Error::Name,
                "The AWS region or service is not named as AWS names one.",
                "Set the region as AWS writes it, such as eu-west-1, and the service as it signs, such as dynamodb.",
            ),
            (
                Error::Url,
                "The AWS endpoint is not a URL this can reach.",
                "Set the endpoint to an http or https URL of a host, without a login, a query or a fragment.",
            ),
            (
                Error::Expires,
                "A presigned AWS URL is asked to hold for a time AWS does not honour.",
                "Ask for a URL that holds for at least a second and at most seven days.",
            ),
        ] {
            let problem = error.explain(AWS);
            assert_eq!(problem.code(), AWS);
            assert_eq!(problem.what(), what);
            assert_eq!(
                problem.means(),
                "Nothing was sent to AWS, so nothing was changed there."
            );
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
}
