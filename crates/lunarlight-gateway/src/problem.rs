//! A frame that was not read, a frame that was not sent, or a session that
//! stopped, explained.

use lunarlight_http::Credential;
use lunarlight_problem::{Code, Explain, Problem};

use crate::error::{Error, Reason};
use crate::messages;

/// A frame that was not read leaves the session as it was; one that was not
/// sent leaves it going on; a refusal by the platform stops it.
impl Explain for Error {
    fn explain(&self, code: Code) -> Problem {
        let unread = messages::explained_unread();
        let unsent = messages::explained_unsent();
        let stopped = messages::explained_stopped();
        let (what, means, todo) = match self.reason() {
            Reason::Unreadable | Reason::Malformed | Reason::Repeated => (
                messages::explained_frame_what(),
                unread,
                messages::explained_frame_todo(),
            ),
            Reason::TooLarge | Reason::TooDeep => (
                messages::explained_large_what(),
                unread,
                messages::explained_large_todo(),
            ),
            Reason::Closed => (
                messages::explained_closed_what(),
                stopped,
                messages::explained_closed_todo(),
            ),
            Reason::Disabled => (
                messages::explained_disabled_what(),
                stopped,
                messages::explained_disabled_todo(),
            ),
            Reason::Refused => (
                messages::explained_refused_what(),
                stopped,
                messages::explained_refused_todo(),
            ),
            Reason::Unreachable => (
                messages::explained_unreachable_what(),
                stopped,
                messages::explained_unreachable_todo(),
            ),
            Reason::Outside => (
                messages::explained_outside_what(),
                stopped,
                messages::explained_outside_todo(),
            ),
            Reason::Url => (
                messages::explained_url_what(),
                unsent,
                messages::explained_url_todo(),
            ),
            // A token is refused as every component refuses a credential.
            Reason::BadToken => Credential::explained(),
            Reason::BadAgent => (
                messages::explained_agent_what(),
                messages::explained_agent_means(),
                messages::explained_agent_todo(),
            ),
            Reason::NotReady => (
                messages::explained_not_ready_what(),
                unsent,
                messages::explained_not_ready_todo(),
            ),
            Reason::Payload | Reason::Oversized | Reason::Reserved => (
                messages::explained_payload_what(),
                unsent,
                messages::explained_payload_todo(),
            ),
            Reason::Limited => (
                messages::explained_limited_what(),
                unsent,
                messages::explained_limited_todo(),
            ),
        };
        Problem::saying(code, &what, &means, &todo).detailed(self)
    }
}

#[cfg(test)]
mod tests {
    use lunarlight_said::{Said, Says};

    use super::*;

    const UNREAD: &str = "The session is as it was before the frame came, and goes on.";
    const UNSENT: &str = "Nothing of it was sent, and the session goes on.";
    const STOPPED: &str = "The session stopped, and connects no more.";

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        NO_SESSION = "ACME-1" { status: 502, title: "No session", docs: "Try again." }
    }

    #[test]
    fn each_reason_says_what_it_means_and_what_to_do() {
        let cases = [
            (Reason::Unreadable, UNREAD, "Check that the connection"),
            (Reason::Malformed, UNREAD, "Check that the connection"),
            (Reason::Repeated, UNREAD, "Check that the connection"),
            (Reason::TooLarge, UNREAD, "Raise"),
            (Reason::TooDeep, UNREAD, "Raise"),
            (Reason::Closed, STOPPED, "Check the bot's token"),
            (Reason::Disabled, STOPPED, "Turn Socket Mode on"),
            (Reason::Refused, STOPPED, "Check that the token"),
            (Reason::Unreachable, STOPPED, "Allow"),
            (Reason::Outside, STOPPED, "Add the address's domain"),
            (Reason::Url, UNSENT, "Give a wss URL"),
            (
                Reason::BadToken,
                "No request carries it, so it is sent nowhere.",
                "Give it as it was issued",
            ),
            (
                Reason::BadAgent,
                "The session is not made, so nothing is sent.",
                "Give a User-Agent",
            ),
            (Reason::NotReady, UNSENT, "Send once"),
            (Reason::Payload, UNSENT, "Send a JSON value"),
            (Reason::Oversized, UNSENT, "Send a JSON value"),
            (Reason::Reserved, UNSENT, "Send a JSON value"),
            (Reason::Limited, UNSENT, "Send it again"),
        ];
        for (reason, means, todo) in cases {
            let error = Error::new(reason);
            let problem = error.explain(NO_SESSION);
            assert_eq!(problem.code(), NO_SESSION);
            assert_eq!(problem.means(), means, "{reason:?}");
            assert!(problem.todo().starts_with(todo), "{reason:?}");
            assert_eq!(problem.detail(), Some(error.to_string().as_str()));
            assert_eq!(
                problem.detail_said().map(Said::json),
                Some(Says::said(&error).json())
            );
            assert!(problem.said().is_some(), "{reason:?}");
        }
        assert_eq!(
            Error::closed(4004).explain(NO_SESSION).what(),
            "Discord closed the connection for good."
        );
    }
}
