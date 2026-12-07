//! A request that cannot be signed, or a service that cannot be reached,
//! explained.

use lunarlight_problem::{Code, Explain, Problem};

use crate::Error;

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
}
