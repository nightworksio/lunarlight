//! A frame that was not read, a frame that was not sent, or a session that
//! stopped, explained.

use lunarlight_http::Credential;
use lunarlight_problem::{Code, Explain, Problem};

use crate::error::{Error, Reason};

/// What it means that a frame was not read: the session is as it was, and
/// the next frame is read as if it had not come.
const UNREAD: &str = "The session is as it was before the frame came, and goes on.";

/// What it means that a frame was not sent: nothing of it went.
const UNSENT: &str = "Nothing of it was sent, and the session goes on.";

/// What it means that a session stopped: it connects no more.
const STOPPED: &str = "The session stopped, and connects no more.";

impl Explain for Error {
    fn explain(&self, code: Code) -> Problem {
        let (what, means, todo) = match self.reason() {
            Reason::Unreadable | Reason::Malformed | Reason::Repeated => (
                "A frame the platform sent could not be read.",
                UNREAD,
                "Check that the connection is to the platform the session is for.",
            ),
            Reason::TooLarge | Reason::TooDeep => (
                "A frame the platform sent is larger than the session reads.",
                UNREAD,
                "Raise the session's limits where the platform sends frames this large.",
            ),
            Reason::Closed => (
                "Discord closed the connection for good.",
                STOPPED,
                "Check the bot's token, its shard and the intents the application may ask for.",
            ),
            Reason::Disabled => (
                "Slack turned Socket Mode off for the app.",
                STOPPED,
                "Turn Socket Mode on in the app's settings, then start the session again.",
            ),
            Reason::Refused => (
                "Slack refused the app-level token.",
                STOPPED,
                "Check that the token is the app's app-level token, with connections:write.",
            ),
            Reason::Unreachable => (
                "The request for a connection may not reach its host.",
                STOPPED,
                "Allow the session's Web API host in the egress policy.",
            ),
            Reason::Outside => (
                "The platform named an address outside the domains the session may reach.",
                STOPPED,
                "Add the address's domain to the session's domains, where it is the platform's.",
            ),
            Reason::Url => (
                "The address given for the session is not a WebSocket address.",
                UNSENT,
                "Give a wss URL with a host and no login.",
            ),
            // A token is refused as every component refuses a credential.
            Reason::BadToken => Credential::EXPLAINED,
            Reason::BadAgent => (
                "The User-Agent given for the session cannot be sent as a header.",
                "The session is not made, so nothing is sent.",
                "Give a User-Agent of printable ASCII, such as the app's name and version.",
            ),
            Reason::NotReady => (
                "There is no connection ready to send on.",
                UNSENT,
                "Send once the platform has taken the session up.",
            ),
            Reason::Payload | Reason::Oversized | Reason::Reserved => (
                "What was to be sent cannot be sent.",
                UNSENT,
                "Send a JSON value within the platform's size, of an opcode the session does not send itself.",
            ),
            Reason::Limited => (
                "Sending more now would pass the platform's rate limit.",
                UNSENT,
                "Send it again once the wait the error names is over.",
            ),
        };
        Problem::new(code, what, means, todo).with_detail(&self.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
        }
        assert_eq!(
            Error::closed(4004).explain(NO_SESSION).what(),
            "Discord closed the connection for good."
        );
    }
}
