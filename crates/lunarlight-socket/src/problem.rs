//! A dial no connection can be made to, explained.

use lunarlight_problem::{Code, Explain, Problem};

use crate::dial::NotADial;

/// What it means that a dial was refused.
const MEANS: &str = "No connection was made, so nothing was sent.";

impl Explain for NotADial {
    fn explain(&self, code: Code) -> Problem {
        let (what, todo) = match self {
            Self::Host(_) => (
                "The host to connect to is neither an address nor a host name.",
                "Check the host in the settings: a name in another script is written as its A-labels.",
            ),
            Self::Port => (
                "The port to connect to is 0.",
                "Check the port in the settings.",
            ),
        };
        Problem::new(code, what, MEANS, todo).with_detail(&self.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Dial;

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        UNDIALED = "ACME-1" { status: 500, title: "No connection", docs: "Check the settings." }
    }

    #[test]
    fn each_refusal_says_what_to_do() {
        let host = Dial::tls("a_b.example", 465).unwrap_err();
        let port = Dial::plain("mail.example", 0).unwrap_err();
        for (error, what, todo) in [
            (
                host,
                "The host to connect to is neither an address nor a host name.",
                "Check the host in the settings: a name in another script is written as its A-labels.",
            ),
            (
                port,
                "The port to connect to is 0.",
                "Check the port in the settings.",
            ),
        ] {
            let problem = error.explain(UNDIALED);
            assert_eq!(problem.code(), UNDIALED);
            assert_eq!(problem.what(), what);
            assert_eq!(
                problem.means(),
                "No connection was made, so nothing was sent."
            );
            assert_eq!(problem.todo(), todo);
            assert_eq!(problem.detail(), Some(error.to_string().as_str()));
        }
    }
}
