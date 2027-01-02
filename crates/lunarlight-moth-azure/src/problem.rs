//! Why an application whose jobs a client could start is not served,
//! explained.

use lunarlight_problem::{Code, Explain, Problem};

use crate::PrefixError;

impl Explain for PrefixError {
    fn explain(&self, code: Code) -> Problem {
        let (what, todo) = match self {
            Self::Open => (
                "Anyone could start the application's jobs and queues by their addresses.",
                "Set `extensions.http.routePrefix` in host.json to a word, such as `api`.",
            ),
            Self::Named(_) => (
                "Anyone could start one of the application's functions by its address.",
                "Set `extensions.http.routePrefix` in host.json to another word, or rename the function.",
            ),
            Self::Unread => (
                "What keeps a client from starting the application's jobs and queues could not be read.",
                "Put host.json where the handler is started, or name its route prefix as the handler is made.",
            ),
        };
        Problem::new(
            code,
            what,
            "The application is not served until they are out of a client's reach.",
            todo,
        )
        .with_detail(&self.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        HOST = "ACME-9" { status: 500, title: "Not served", docs: "Mend host.json." }
    }

    #[test]
    fn each_way_a_client_reaches_a_job_says_how_to_close_it() {
        for (error, what, means, todo) in [
            (
                PrefixError::Open,
                "Anyone could start the application's jobs and queues by their addresses.",
                "The application is not served until they are out of a client's reach.",
                "Set `extensions.http.routePrefix` in host.json to a word, such as `api`.",
            ),
            (
                PrefixError::Named("nightly".to_owned()),
                "Anyone could start one of the application's functions by its address.",
                "The application is not served until they are out of a client's reach.",
                "Set `extensions.http.routePrefix` in host.json to another word, or rename the function.",
            ),
            (
                PrefixError::Unread,
                "What keeps a client from starting the application's jobs and queues could not be read.",
                "The application is not served until they are out of a client's reach.",
                "Put host.json where the handler is started, or name its route prefix as the handler is made.",
            ),
        ] {
            let problem = error.explain(HOST);
            assert_eq!(problem.code(), HOST);
            assert_eq!(
                (problem.what(), problem.means(), problem.todo()),
                (what, means, todo)
            );
            assert_eq!(problem.detail(), Some(error.to_string().as_str()));
        }
    }
}
