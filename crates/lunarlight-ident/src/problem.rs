//! An identifier that is not one, explained.

use lunarlight_problem::{Code, Explain, Problem};

use crate::{Error, Kind};

/// What it means that an identifier was not read: nothing was kept or
/// sent with it.
const UNTAKEN: &str = "It was not taken, and nothing was done with it.";

impl Explain for Error {
    fn explain(&self, code: Code) -> Problem {
        let todo = match self.reason() {
            Kind::Check | Kind::Unissued => {
                "Check it against where it is written: a character is most likely mistyped, or two are swapped."
            }
            Kind::Country => "Check the country's letters it starts with.",
            Kind::National => {
                "Write it in international form, with + and the country's calling code."
            }
            Kind::TooLong | Kind::Character | Kind::Empty | Kind::Length | Kind::Form => {
                "Give it as it is written where it comes from, its letters and digits and nothing else."
            }
        };
        let what = format!("The {} is not valid.", self.scheme().called());
        Problem::new(code, what, UNTAKEN, todo).with_detail(&self.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Gtin, Iban, Phone, Vat};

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
}
