//! The form a problem is written in for whoever called.

use crate::problem::Problem;

/// How an application writes a problem for whoever called it.
///
/// A problem document (RFC 9457) is the form every client knows, and
/// [`Rfc9457`] is it. An application whose clients read another, or whose
/// contract was published before it took this crate, writes its own from what
/// a [`Problem`] says of itself, and hands it to what answers its requests.
/// There is no other way to change the form: nothing is configured, and
/// nothing is set for a whole process.
///
/// What it writes is read by whoever called, so it leaves out the technical
/// [`detail`](Problem::detail).
///
/// ```
/// use lunarlight_problem::{Problem, Remedy, Rfc9457, Wire};
///
/// lunarlight_problem::codes! {
///     index: "https://acme.example/errors",
///     ACME_E0001 = { status: 409, title: "Shipped", docs: "Return it instead." }
/// }
///
/// /// The form of an application that had one before.
/// struct Ours;
///
/// impl Wire for Ours {
///     fn media(&self) -> &str {
///         "application/json"
///     }
///
///     fn document(&self, problem: &Problem) -> String {
///         let remedies = problem.remedies();
///         let remedies: Vec<&str> = remedies.iter().map(Remedy::action).collect();
///         serde_json::json!({ "remedies": remedies, "summary": problem.what() }).to_string()
///     }
/// }
///
/// let problem = Problem::new(ACME_E0001, "Order 7 shipped.", "It is on its way.", "Return it.")
///     .or_try(Remedy::new("Call the carrier."));
/// assert_eq!(
///     Ours.document(&problem),
///     r#"{"remedies":["Return it.","Call the carrier."],"summary":"Order 7 shipped."}"#
/// );
/// assert_eq!(Rfc9457.document(&problem), problem.document());
/// ```
pub trait Wire {
    /// The media type of what it writes, as `Content-Type` names one.
    fn media(&self) -> &str;

    /// `problem` as a whole, its cause with it where the form has one.
    fn document(&self, problem: &Problem) -> String;
}

/// The form of [`Problem::document`]: a problem document (RFC 9457), as
/// `application/problem+json`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Rfc9457;

impl Wire for Rfc9457 {
    fn media(&self) -> &'static str {
        "application/problem+json"
    }

    fn document(&self, problem: &Problem) -> String {
        problem.document()
    }
}
