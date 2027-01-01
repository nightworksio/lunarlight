//! Why a store of the service's was not opened, explained.

use lunarlight_problem::{Code, Explain, Problem};

use crate::Unopened;

impl Explain for Unopened {
    fn explain(&self, code: Code) -> Problem {
        Problem::new(
            code,
            "A store of the service's could not be opened.",
            "Nothing the application keeps in it can be read.",
            "Link the store the detail names to the service, and deploy it.",
        )
        .with_detail(&self.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        HOST = "ACME-9" { status: 500, title: "Not opened", docs: "Link the store." }
    }

    #[test]
    fn a_store_that_was_not_opened_says_how_to_link_it() {
        for (error, what, means, todo) in [(
            Unopened::new("settings", "no such store"),
            "A store of the service's could not be opened.",
            "Nothing the application keeps in it can be read.",
            "Link the store the detail names to the service, and deploy it.",
        )] {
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
