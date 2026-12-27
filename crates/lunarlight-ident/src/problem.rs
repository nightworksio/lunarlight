//! An identifier that is not one, explained.

use lunarlight_problem::{Code, Explain, Problem};

use crate::{Error, Kind, Scheme, messages};

impl Explain for Error {
    fn explain(&self, code: Code) -> Problem {
        let todo = match self.reason() {
            Kind::Check | Kind::Unissued => messages::explained_todo_check(),
            Kind::Country => messages::explained_todo_country(),
            Kind::National => messages::explained_todo_national(),
            Kind::TooLong | Kind::Character | Kind::Empty | Kind::Length | Kind::Form => {
                messages::explained_todo_other()
            }
        };
        let what = match self.scheme() {
            Scheme::Gtin => messages::explained_what_gtin(),
            Scheme::Iban => messages::explained_what_iban(),
            Scheme::Vat => messages::explained_what_vat(),
            Scheme::Kvk => messages::explained_what_kvk(),
            Scheme::Postcode => messages::explained_what_postcode(),
            Scheme::Phone => messages::explained_what_phone(),
        };
        Problem::saying(code, &what, &messages::explained_means(), &todo).detailed(self)
    }
}

#[cfg(test)]
mod tests {
    use lunarlight_said::Says as _;

    use super::*;
    use crate::{Gtin, Iban, Phone, Vat};

    const UNTAKEN: &str = "It was not taken, and nothing was done with it.";

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        NO_NUMBER = "ACME-1" { status: 422, title: "No number", docs: "Send another number." }
    }

    #[test]
    fn each_refusal_says_what_it_means_and_what_to_do() {
        let cases = [
            (
                Iban::read("NL91ABNA0417164301").unwrap_err(),
                "The IBAN is not valid.",
                "Check it against",
            ),
            (
                Vat::read("US123").unwrap_err(),
                "The VAT number is not valid.",
                "Check the country's",
            ),
            (
                Phone::read("0612345678").unwrap_err(),
                "The phone number is not valid.",
                "Write it in",
            ),
            (
                Gtin::read("12").unwrap_err(),
                "The GTIN is not valid.",
                "Give it as",
            ),
            (
                Vat::read("BE2403019261").unwrap_err(),
                "The VAT number is not valid.",
                "Check it against",
            ),
        ];
        for (error, what, todo) in cases {
            let problem = error.explain(NO_NUMBER);
            assert_eq!(problem.code(), NO_NUMBER);
            assert_eq!(problem.what(), what);
            assert_eq!(problem.means(), UNTAKEN);
            assert!(problem.todo().starts_with(todo), "{error}");
            assert_eq!(problem.detail(), Some(error.to_string().as_str()));
        }
    }

    #[test]
    fn each_scheme_is_explained_by_its_name_and_each_kind_says_its_id() {
        for scheme in Scheme::ALL {
            let problem = Error::new(scheme, Kind::Check).explain(NO_NUMBER);
            assert_eq!(
                problem.what(),
                format!("The {} is not valid.", scheme.called())
            );
            assert_eq!(
                scheme.said().id(),
                format!("ident.scheme.{}", scheme.name())
            );
        }
        for kind in Kind::ALL {
            assert_eq!(kind.said().id(), format!("ident.kind.{}", kind.name()));
        }
        assert_eq!(
            Error::new(Scheme::Iban, Kind::Check).said().json(),
            r#"{"id":"ident.refused","arguments":{"scheme":{"id":"ident.scheme.iban","arguments":{}},"fault":{"id":"ident.kind.check","arguments":{}}}}"#
        );
    }
}
