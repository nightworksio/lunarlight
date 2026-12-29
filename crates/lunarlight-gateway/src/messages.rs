//! What this crate says to a person, each message a function of its arguments.
//!
//! Written from `messages/en.toml` by `lunarlight-check messages --write`, and never by hand: a test
//! fails where the two differ.

use lunarlight_said::{Message, Says, Whole};
#[cfg(feature = "problem")]
use lunarlight_said::Sentence;

/// A frame is one message of the platform's gateway, a connection kept open to it.
pub(crate) const fn reason_unreadable() -> Message<'static> {
    Message::plain("gateway.reason.unreadable", "the frame is not JSON")
}

/// A frame is one message of the platform's gateway, a connection kept open to it. The session is what keeps the connection.
pub(crate) const fn reason_too_large() -> Message<'static> {
    Message::plain("gateway.reason.too_large", "the frame is longer than the session reads")
}

/// A frame is one message of the platform's gateway, a connection kept open to it.
pub(crate) const fn reason_too_deep() -> Message<'static> {
    Message::plain("gateway.reason.too_deep", "the frame nests deeper than the session reads")
}

/// A frame is one message of the platform's gateway, a connection kept open to it.
pub(crate) const fn reason_repeated() -> Message<'static> {
    Message::plain("gateway.reason.repeated", "the frame names a member twice")
}

/// A frame is one message of the platform's gateway, a connection kept open to it.
pub(crate) const fn reason_malformed() -> Message<'static> {
    Message::plain("gateway.reason.malformed", "the frame is not written as the platform writes one")
}

/// The platform is Discord or Slack, and the connection its gateway.
pub(crate) const fn reason_closed() -> Message<'static> {
    Message::plain("gateway.reason.closed", "the platform closed the connection, and reconnecting cannot help")
}

/// Socket Mode is Slack's gateway, and the app the one the session is for.
pub(crate) const fn reason_disabled() -> Message<'static> {
    Message::plain("gateway.reason.disabled", "Socket Mode is turned off for the app")
}

/// The token is what says who connects.
pub(crate) const fn reason_refused() -> Message<'static> {
    Message::plain("gateway.reason.refused", "the platform refused the token or the request for a connection")
}

/// The host is where the platform is asked for a connection, which a policy may not let a request reach.
pub(crate) const fn reason_unreachable() -> Message<'static> {
    Message::plain("gateway.reason.unreachable", "the request for a connection may not reach its host")
}

/// The address is where the platform said to connect.
pub(crate) const fn reason_outside() -> Message<'static> {
    Message::plain("gateway.reason.outside", "the platform named an address outside the domains the session may connect to")
}

/// wss is the scheme of an encrypted WebSocket address, and stays as it is.
pub(crate) const fn reason_bad_url() -> Message<'static> {
    Message::plain("gateway.reason.bad_url", "the URL is not a wss address with a host")
}

/// User-Agent is the name of a header, and stays as it is.
pub(crate) const fn reason_bad_agent() -> Message<'static> {
    Message::plain("gateway.reason.bad_agent", "the User-Agent is empty, or holds a byte its header cannot carry")
}

/// It is the gateway's connection.
pub(crate) const fn reason_not_ready() -> Message<'static> {
    Message::plain("gateway.reason.not_ready", "there is no connection ready to send on")
}

/// It is a frame to send on the gateway.
pub(crate) const fn reason_bad_payload() -> Message<'static> {
    Message::plain("gateway.reason.bad_payload", "what was to be sent is not JSON")
}

/// It is a frame to send on the gateway.
pub(crate) const fn reason_oversized() -> Message<'static> {
    Message::plain("gateway.reason.oversized", "what was to be sent is longer than the platform takes")
}

/// It is a frame of a kind the session sends of its own accord.
pub(crate) const fn reason_reserved() -> Message<'static> {
    Message::plain("gateway.reason.reserved", "the session sends that itself")
}

/// A rate limit is how many frames a platform takes in a while.
pub(crate) const fn reason_limited() -> Message<'static> {
    Message::plain("gateway.reason.limited", "sending more now would pass the platform's rate limit")
}

/// What is one of the messages under `reason`. The byte is where in the frame it went wrong, counted from 0.
pub(crate) fn part_at(what: &dyn Says, at: impl Into<Whole>) -> Message<'_> {
    let at: Whole = at.into();
    let english = format!("{what}, at byte {at}");
    Message::new("gateway.part.at", english)
        .public("what", what.said())
        .public("at", at)
}

/// What is one of the messages under `reason`, or one around it. A close code is the number a WebSocket connection is closed with.
pub(crate) fn part_code(what: &dyn Says, code: impl Into<Whole>) -> Message<'_> {
    let code: Whole = code.into();
    let english = format!("{what}, with close code {code}");
    Message::new("gateway.part.code", english)
        .public("what", what.said())
        .public("code", code)
}

/// What is one of the messages under `reason`, or one around it. The status is the number the platform answered with.
pub(crate) fn part_status(what: &dyn Says, status: impl Into<Whole>) -> Message<'_> {
    let status: Whole = status.into();
    let english = format!("{what}, with status {status}");
    Message::new("gateway.part.status", english)
        .public("what", what.said())
        .public("status", status)
}

/// What is one of the messages under `reason`, or one around it. What was said is the platform's code for its refusal, such as invalid_auth, and stays as it is.
pub(crate) fn part_said<'m>(what: &'m dyn Says, said: &'m str) -> Message<'m> {
    let english = format!("{what}, saying {said}");
    Message::new("gateway.part.said", english)
        .public("what", what.said())
        .private("said", said)
}

/// What is one of the messages under `reason`, or one around it. The milliseconds are how long until the rate limit lets one more through.
pub(crate) fn part_wait(what: &dyn Says, millis: impl Into<Whole>) -> Message<'_> {
    let millis: Whole = millis.into();
    let english = format!("{what}, for {millis} ms more");
    Message::new("gateway.part.wait", english)
        .public("what", what.said())
        .public("millis", millis)
}

/// The connection is the one to the platform's gateway. The error is the client's message of why.
pub(crate) fn lost_unopened(error: &dyn Says) -> Message<'_> {
    let english = format!("the connection could not be opened: {error}");
    Message::new("gateway.lost.unopened", english)
        .public("error", error.said())
}

/// The connection is the one to the platform's gateway. The error is the client's message of why.
pub(crate) fn lost_broke_off(error: &dyn Says) -> Message<'_> {
    let english = format!("the connection broke off: {error}");
    Message::new("gateway.lost.broke_off", english)
        .public("error", error.said())
}

/// The connection is the one to the platform's gateway. The code is the number a WebSocket connection is closed with.
pub(crate) fn lost_closed(code: impl Into<Whole>) -> Message<'static> {
    let code: Whole = code.into();
    let english = format!("the connection closed with code {code}");
    Message::new("gateway.lost.closed", english)
        .public("code", code)
}

/// The connection is the one to the platform's gateway.
pub(crate) const fn lost_ended() -> Message<'static> {
    Message::plain("gateway.lost.ended", "the connection ended")
}

/// The connection is the one to the platform's gateway. A ping asks the other end to answer.
pub(crate) const fn lost_silent() -> Message<'static> {
    Message::plain("gateway.lost.silent", "the connection said nothing, even when pinged")
}

/// The connection is the one to the platform's gateway. A platform greets a connection with its first frame.
pub(crate) const fn lost_ungreeted() -> Message<'static> {
    Message::plain("gateway.lost.ungreeted", "the platform did not greet the connection in time")
}

/// A beat is the frame a session sends Discord now and then to say it is there.
pub(crate) const fn lost_unacknowledged() -> Message<'static> {
    Message::plain("gateway.lost.unacknowledged", "Discord did not acknowledge a beat")
}

/// The connection is the one to the platform's gateway.
pub(crate) const fn lost_asked() -> Message<'static> {
    Message::plain("gateway.lost.asked", "the platform asked the session to connect again")
}

/// The session is what keeps the connection to Discord's gateway.
pub(crate) const fn lost_invalid() -> Message<'static> {
    Message::plain("gateway.lost.invalid", "Discord said the session is invalid")
}

/// The request is the one that asks the platform for a connection. The error is the client's message of why.
pub(crate) fn lost_unanswered(error: &dyn Says) -> Message<'_> {
    let english = format!("the request for a connection went unanswered: {error}");
    Message::new("gateway.lost.unanswered", english)
        .public("error", error.said())
}

/// The request is the one that asks the platform for a connection, and the address where to connect.
pub(crate) fn lost_unaddressed(status: impl Into<Whole>) -> Message<'static> {
    let status: Whole = status.into();
    let english = format!("the request for a connection was answered with status {status} and no address");
    Message::new("gateway.lost.unaddressed", english)
        .public("status", status)
}

/// The request is the one that asks the platform for a connection, and the address where to connect. What was said is the platform's code for its answer, and stays as it is.
pub(crate) fn lost_unaddressed_saying(status: impl Into<Whole>, said: &str) -> Message<'_> {
    let status: Whole = status.into();
    let english = format!("the request for a connection was answered with status {status}, saying {said}, and no address");
    Message::new("gateway.lost.unaddressed_saying", english)
        .public("status", status)
        .private("said", said)
}

/// A frame is one message of the platform's gateway, a connection kept open to it.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unread() -> Sentence<'static> {
    Sentence::plain("gateway.explained.unread", "The session is as it was before the frame came, and goes on.")
}

/// The session is what keeps the connection to the platform's gateway.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unsent() -> Sentence<'static> {
    Sentence::plain("gateway.explained.unsent", "Nothing of it was sent, and the session goes on.")
}

/// The session is what keeps the connection to the platform's gateway.
#[cfg(feature = "problem")]
pub(crate) const fn explained_stopped() -> Sentence<'static> {
    Sentence::plain("gateway.explained.stopped", "The session stopped, and connects no more.")
}

/// A frame is one message of the platform's gateway, a connection kept open to it.
#[cfg(feature = "problem")]
pub(crate) const fn explained_frame_what() -> Sentence<'static> {
    Sentence::plain("gateway.explained.frame.what", "A frame the platform sent could not be read.")
}

/// The connection is the one to the platform's gateway.
#[cfg(feature = "problem")]
pub(crate) const fn explained_frame_todo() -> Sentence<'static> {
    Sentence::plain("gateway.explained.frame.todo", "Check that the connection is to the platform the session is for.")
}

/// A frame is one message of the platform's gateway, a connection kept open to it.
#[cfg(feature = "problem")]
pub(crate) const fn explained_large_what() -> Sentence<'static> {
    Sentence::plain("gateway.explained.large.what", "A frame the platform sent is larger than the session reads.")
}

/// The limits are those a frame is read within.
#[cfg(feature = "problem")]
pub(crate) const fn explained_large_todo() -> Sentence<'static> {
    Sentence::plain("gateway.explained.large.todo", "Raise the session's limits where the platform sends frames this large.")
}

/// Discord is a chat platform, and the connection its gateway.
#[cfg(feature = "problem")]
pub(crate) const fn explained_closed_what() -> Sentence<'static> {
    Sentence::plain("gateway.explained.closed.what", "Discord closed the connection for good.")
}

/// A bot is an application on Discord. A shard is a part of its guilds, and the intents are the events it asks for.
#[cfg(feature = "problem")]
pub(crate) const fn explained_closed_todo() -> Sentence<'static> {
    Sentence::plain("gateway.explained.closed.todo", "Check the bot's token, its shard and the intents the application may ask for.")
}

/// Socket Mode is Slack's gateway, and the app the one the session is for.
#[cfg(feature = "problem")]
pub(crate) const fn explained_disabled_what() -> Sentence<'static> {
    Sentence::plain("gateway.explained.disabled.what", "Slack turned Socket Mode off for the app.")
}

/// The app's settings are on Slack's site.
#[cfg(feature = "problem")]
pub(crate) const fn explained_disabled_todo() -> Sentence<'static> {
    Sentence::plain("gateway.explained.disabled.todo", "Turn Socket Mode on in the app's settings, then start the session again.")
}

/// An app-level token is the token Slack gives an app for Socket Mode.
#[cfg(feature = "problem")]
pub(crate) const fn explained_refused_what() -> Sentence<'static> {
    Sentence::plain("gateway.explained.refused.what", "Slack refused the app-level token.")
}

/// connections:write is the name of a scope, and stays as it is.
#[cfg(feature = "problem")]
pub(crate) const fn explained_refused_todo() -> Sentence<'static> {
    Sentence::plain("gateway.explained.refused.todo", "Check that the token is the app's app-level token, with connections:write.")
}

/// The host is where the platform is asked for a connection.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unreachable_what() -> Sentence<'static> {
    Sentence::plain("gateway.explained.unreachable.what", "The request for a connection may not reach its host.")
}

/// The Web API is Slack's, and the egress policy says which hosts a request may reach.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unreachable_todo() -> Sentence<'static> {
    Sentence::plain("gateway.explained.unreachable.todo", "Allow the session's Web API host in the egress policy.")
}

/// The address is where the platform said to connect.
#[cfg(feature = "problem")]
pub(crate) const fn explained_outside_what() -> Sentence<'static> {
    Sentence::plain("gateway.explained.outside.what", "The platform named an address outside the domains the session may reach.")
}

/// The domains are those the session may connect to.
#[cfg(feature = "problem")]
pub(crate) const fn explained_outside_todo() -> Sentence<'static> {
    Sentence::plain("gateway.explained.outside.todo", "Add the address's domain to the session's domains, where it is the platform's.")
}

/// The address is where the session connects.
#[cfg(feature = "problem")]
pub(crate) const fn explained_url_what() -> Sentence<'static> {
    Sentence::plain("gateway.explained.url.what", "The address given for the session is not a WebSocket address.")
}

/// wss is the scheme of an encrypted WebSocket address, and a login a user name and password in a URL.
#[cfg(feature = "problem")]
pub(crate) const fn explained_url_todo() -> Sentence<'static> {
    Sentence::plain("gateway.explained.url.todo", "Give a wss URL with a host and no login.")
}

/// User-Agent is the name of a header, and stays as it is.
#[cfg(feature = "problem")]
pub(crate) const fn explained_agent_what() -> Sentence<'static> {
    Sentence::plain("gateway.explained.agent.what", "The User-Agent given for the session cannot be sent as a header.")
}

/// The session is what keeps the connection to the platform's gateway.
#[cfg(feature = "problem")]
pub(crate) const fn explained_agent_means() -> Sentence<'static> {
    Sentence::plain("gateway.explained.agent.means", "The session is not made, so nothing is sent.")
}

/// User-Agent is the name of a header, and stays as it is.
#[cfg(feature = "problem")]
pub(crate) const fn explained_agent_todo() -> Sentence<'static> {
    Sentence::plain("gateway.explained.agent.todo", "Give a User-Agent of printable ASCII, such as the app's name and version.")
}

/// It is the gateway's connection.
#[cfg(feature = "problem")]
pub(crate) const fn explained_not_ready_what() -> Sentence<'static> {
    Sentence::plain("gateway.explained.not_ready.what", "There is no connection ready to send on.")
}

/// To take a session up is to greet and accept it.
#[cfg(feature = "problem")]
pub(crate) const fn explained_not_ready_todo() -> Sentence<'static> {
    Sentence::plain("gateway.explained.not_ready.todo", "Send once the platform has taken the session up.")
}

/// It is a frame to send on the gateway.
#[cfg(feature = "problem")]
pub(crate) const fn explained_payload_what() -> Sentence<'static> {
    Sentence::plain("gateway.explained.payload.what", "What was to be sent cannot be sent.")
}

/// An opcode is the number that says what kind a frame is.
#[cfg(feature = "problem")]
pub(crate) const fn explained_payload_todo() -> Sentence<'static> {
    Sentence::plain("gateway.explained.payload.todo", "Send a JSON value within the platform's size, of an opcode the session does not send itself.")
}

/// A rate limit is how many frames a platform takes in a while.
#[cfg(feature = "problem")]
pub(crate) const fn explained_limited_what() -> Sentence<'static> {
    Sentence::plain("gateway.explained.limited.what", "Sending more now would pass the platform's rate limit.")
}

/// The error names how long to wait.
#[cfg(feature = "problem")]
pub(crate) const fn explained_limited_todo() -> Sentence<'static> {
    Sentence::plain("gateway.explained.limited.todo", "Send it again once the wait the error names is over.")
}
