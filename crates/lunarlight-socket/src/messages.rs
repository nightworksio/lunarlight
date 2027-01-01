//! What this crate says to a person, each message a function of its arguments.
//!
//! Written from `messages/en.toml` by `lunarlight-catalog`, and never by hand: a test fails
//! where the two differ.

#[cfg(feature = "problem")]
use lunarlight_said::Sentence;
use lunarlight_said::{Message, Says};

/// The host and the port are those of a connection the program makes. The reason is a message of its own.
pub(crate) fn dial_host(reason: &dyn Says) -> Message<'_> {
    let english = format!("the host is neither an address nor a host name: {reason}");
    Message::new("socket.dial.host", english).public("reason", reason.said())
}

/// The host and the port are those of a connection the program makes.
pub(crate) const fn dial_port() -> Message<'static> {
    Message::plain(
        "socket.dial.port",
        "port 0 is no port a connection is made to",
    )
}

/// It is said of the address of a WebSocket, a connection that stays open. ws: and wss: are what one begins with, and stay as they are.
pub(crate) const fn url_scheme() -> Message<'static> {
    Message::plain("socket.url.scheme", "it is no ws: or wss: URL")
}

/// It is said of the address of a WebSocket, a connection that stays open. A header is a line at the head of a request.
pub(crate) const fn url_user() -> Message<'static> {
    Message::plain(
        "socket.url.user",
        "it names a user, and a credential goes in a header",
    )
}

/// It is said of the address of a WebSocket, a connection that stays open.
pub(crate) const fn url_host() -> Message<'static> {
    Message::plain("socket.url.host", "its host cannot be read")
}

/// It is said of the address of a WebSocket, a connection that stays open.
pub(crate) const fn url_port() -> Message<'static> {
    Message::plain("socket.url.port", "its port cannot be read")
}

/// It is said of the address of a WebSocket, a connection that stays open. A query is what follows its question mark.
pub(crate) const fn url_target() -> Message<'static> {
    Message::plain(
        "socket.url.target",
        "its path or query cannot be sent as it is written",
    )
}

/// The place is a host and a port, or the address of a WebSocket, a connection that stays open. The reason is the program's own words, in English.
pub(crate) fn connection_unsendable<'m>(place: &'m str, reason: &'m str) -> Message<'m> {
    let english = format!("{place} cannot be opened as it is written: {reason}");
    Message::new("socket.connection.unsendable", english)
        .private("place", place)
        .private("reason", reason)
}

/// The place is a host and a port, or the address of a WebSocket, a connection that stays open. The reason is the program's own words, in English.
pub(crate) fn connection_refused<'m>(place: &'m str, reason: &'m str) -> Message<'m> {
    let english = format!("{place} may not be reached: {reason}");
    Message::new("socket.connection.refused", english)
        .private("place", place)
        .private("reason", reason)
}

/// The place is a host and a port, or the address of a WebSocket, a connection that stays open. The reason is the program's own words, in English.
pub(crate) fn connection_unconnected<'m>(place: &'m str, reason: &'m str) -> Message<'m> {
    let english = format!("{place} could not be reached: {reason}");
    Message::new("socket.connection.unconnected", english)
        .private("place", place)
        .private("reason", reason)
}

/// The place is a host and a port, or the address of a WebSocket, a connection that stays open. The reason is the program's own words, in English.
pub(crate) fn connection_broken<'m>(place: &'m str, reason: &'m str) -> Message<'m> {
    let english = format!("{place} broke off: {reason}");
    Message::new("socket.connection.broken", english)
        .private("place", place)
        .private("reason", reason)
}

/// The place is a host and a port, or the address of a WebSocket, a connection that stays open. The reason is the program's own words, in English.
pub(crate) fn connection_timed_out<'m>(place: &'m str, reason: &'m str) -> Message<'m> {
    let english = format!("{place} did not answer in time: {reason}");
    Message::new("socket.connection.timed_out", english)
        .private("place", place)
        .private("reason", reason)
}

/// A WebSocket is a connection that stays open, and a frame is a piece of what is sent over it. The reason is one of the messages under `broken`.
pub(crate) fn fault_protocol(reason: &dyn Says) -> Message<'_> {
    let english = format!("the other side broke the WebSocket protocol: {reason}");
    Message::new("socket.fault.protocol", english).public("reason", reason.said())
}

/// A WebSocket is a connection that stays open, and a frame is a piece of what is sent over it. UTF-8 is how text is written in bytes.
pub(crate) const fn fault_not_text() -> Message<'static> {
    Message::plain(
        "socket.fault.not_text",
        "the other side sent text that is not UTF-8",
    )
}

/// A WebSocket is a connection that stays open, and a frame is a piece of what is sent over it.
pub(crate) const fn fault_too_long() -> Message<'static> {
    Message::plain(
        "socket.fault.too_long",
        "the other side sent a message longer than is taken",
    )
}

/// A WebSocket is a connection that stays open, and a frame is a piece of what is sent over it. It ends the message `fault.protocol`.
pub(crate) const fn broken_extended() -> Message<'static> {
    Message::plain(
        "socket.broken.extended",
        "a frame has a bit set that no extension agreed on",
    )
}

/// A WebSocket is a connection that stays open, and a frame is a piece of what is sent over it. It ends the message `fault.protocol`.
pub(crate) const fn broken_unmasked() -> Message<'static> {
    Message::plain(
        "socket.broken.unmasked",
        "a frame from the client is not masked",
    )
}

/// A WebSocket is a connection that stays open, and a frame is a piece of what is sent over it. It ends the message `fault.protocol`.
pub(crate) const fn broken_masked() -> Message<'static> {
    Message::plain("socket.broken.masked", "a frame from the server is masked")
}

/// A WebSocket is a connection that stays open, and a frame is a piece of what is sent over it. It ends the message `fault.protocol`.
pub(crate) const fn broken_unbegun() -> Message<'static> {
    Message::plain(
        "socket.broken.unbegun",
        "a frame goes on with a message that was never begun",
    )
}

/// A WebSocket is a connection that stays open, and a frame is a piece of what is sent over it. It ends the message `fault.protocol`.
pub(crate) const fn broken_opcode() -> Message<'static> {
    Message::plain(
        "socket.broken.opcode",
        "a frame's opcode is one kept for later",
    )
}

/// A WebSocket is a connection that stays open, and a frame is a piece of what is sent over it. It ends the message `fault.protocol`.
pub(crate) const fn broken_fragmented() -> Message<'static> {
    Message::plain(
        "socket.broken.fragmented",
        "a control frame is cut into fragments",
    )
}

/// A WebSocket is a connection that stays open, and a frame is a piece of what is sent over it. It ends the message `fault.protocol`.
pub(crate) const fn broken_long_control() -> Message<'static> {
    Message::plain(
        "socket.broken.long_control",
        "a control frame is longer than 125 bytes",
    )
}

/// A WebSocket is a connection that stays open, and a frame is a piece of what is sent over it. It ends the message `fault.protocol`.
pub(crate) const fn broken_unfinished() -> Message<'static> {
    Message::plain(
        "socket.broken.unfinished",
        "a message is begun before the one going on has ended",
    )
}

/// A WebSocket is a connection that stays open, and a frame is a piece of what is sent over it. It ends the message `fault.protocol`.
pub(crate) const fn broken_long_length() -> Message<'static> {
    Message::plain(
        "socket.broken.long_length",
        "a frame's length is written longer than it needs",
    )
}

/// A WebSocket is a connection that stays open, and a frame is a piece of what is sent over it. It ends the message `fault.protocol`.
pub(crate) const fn broken_high_bit() -> Message<'static> {
    Message::plain(
        "socket.broken.high_bit",
        "a frame's length has its highest bit set",
    )
}

/// A WebSocket is a connection that stays open, and a frame is a piece of what is sent over it. It ends the message `fault.protocol`.
pub(crate) const fn broken_cut_code() -> Message<'static> {
    Message::plain("socket.broken.cut_code", "a close's code is cut short")
}

/// A WebSocket is a connection that stays open, and a frame is a piece of what is sent over it. It ends the message `fault.protocol`.
pub(crate) const fn broken_unsent_code() -> Message<'static> {
    Message::plain(
        "socket.broken.unsent_code",
        "a close carries a code that is never sent",
    )
}

/// It is said where a connection could not be made.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unconnected() -> Sentence<'static> {
    Sentence::plain(
        "socket.explained.unconnected",
        "No connection was made, so nothing was sent.",
    )
}

/// The host and the port are those of a connection the program makes.
#[cfg(feature = "problem")]
pub(crate) const fn explained_dial_host_what() -> Sentence<'static> {
    Sentence::plain(
        "socket.explained.dial.host.what",
        "The host to connect to is neither an address nor a host name.",
    )
}

/// The host and the port are those of a connection the program makes. A-labels are how a name in another script than the Latin one is written, such as xn--bcher-kva.
#[cfg(feature = "problem")]
pub(crate) const fn explained_dial_host_todo() -> Sentence<'static> {
    Sentence::plain(
        "socket.explained.dial.host.todo",
        "Check the host in the settings: a name in another script is written as its A-labels.",
    )
}

/// The host and the port are those of a connection the program makes.
#[cfg(feature = "problem")]
pub(crate) const fn explained_dial_port_what() -> Sentence<'static> {
    Sentence::plain(
        "socket.explained.dial.port.what",
        "The port to connect to is 0.",
    )
}

/// The host and the port are those of a connection the program makes.
#[cfg(feature = "problem")]
pub(crate) const fn explained_dial_port_todo() -> Sentence<'static> {
    Sentence::plain(
        "socket.explained.dial.port.todo",
        "Check the port in the settings.",
    )
}

/// It is said of the address of a WebSocket, a connection that stays open. ws: and wss: are what one begins with, and stay as they are.
#[cfg(feature = "problem")]
pub(crate) const fn explained_url_scheme_what() -> Sentence<'static> {
    Sentence::plain(
        "socket.explained.url.scheme.what",
        "The address of the WebSocket is no ws: or wss: URL.",
    )
}

/// It is said of the address of a WebSocket, a connection that stays open. wss:// and ws:// are what one begins with, and stay as they are.
#[cfg(feature = "problem")]
pub(crate) const fn explained_url_scheme_todo() -> Sentence<'static> {
    Sentence::plain(
        "socket.explained.url.scheme.todo",
        "Check the address in the settings: it begins with wss:// or ws://.",
    )
}

/// It is said of the address of a WebSocket, a connection that stays open.
#[cfg(feature = "problem")]
pub(crate) const fn explained_url_user_what() -> Sentence<'static> {
    Sentence::plain(
        "socket.explained.url.user.what",
        "The address of the WebSocket names a user.",
    )
}

/// It is said of the address of a WebSocket, a connection that stays open. A credential is a text the program proves itself by, and a header a line at the head of a request.
#[cfg(feature = "problem")]
pub(crate) const fn explained_url_user_todo() -> Sentence<'static> {
    Sentence::plain(
        "socket.explained.url.user.todo",
        "Take the user out of the address, and send the credential in a header.",
    )
}

/// It is said of the address of a WebSocket, a connection that stays open.
#[cfg(feature = "problem")]
pub(crate) const fn explained_url_host_what() -> Sentence<'static> {
    Sentence::plain(
        "socket.explained.url.host.what",
        "The address of the WebSocket names no host that can be read.",
    )
}

/// It is said of the address of a WebSocket, a connection that stays open.
#[cfg(feature = "problem")]
pub(crate) const fn explained_url_host_todo() -> Sentence<'static> {
    Sentence::plain(
        "socket.explained.url.host.todo",
        "Check the host in the address: an IPv6 address is written in brackets.",
    )
}

/// It is said of the address of a WebSocket, a connection that stays open.
#[cfg(feature = "problem")]
pub(crate) const fn explained_url_port_what() -> Sentence<'static> {
    Sentence::plain(
        "socket.explained.url.port.what",
        "The port in the address of the WebSocket cannot be read.",
    )
}

/// It is said of the address of a WebSocket, a connection that stays open.
#[cfg(feature = "problem")]
pub(crate) const fn explained_url_port_todo() -> Sentence<'static> {
    Sentence::plain(
        "socket.explained.url.port.todo",
        "Check the port in the address: it is a number no larger than 65535.",
    )
}

/// It is said of the address of a WebSocket, a connection that stays open. A query is what follows its question mark.
#[cfg(feature = "problem")]
pub(crate) const fn explained_url_target_what() -> Sentence<'static> {
    Sentence::plain(
        "socket.explained.url.target.what",
        "The path or query of the WebSocket's address cannot be sent as it is written.",
    )
}

/// It is said of the address of a WebSocket, a connection that stays open. To percent-encode is to write a character as %20, and ASCII the set of plain Latin letters.
#[cfg(feature = "problem")]
pub(crate) const fn explained_url_target_todo() -> Sentence<'static> {
    Sentence::plain(
        "socket.explained.url.target.todo",
        "Percent-encode spaces and characters that are not ASCII in the address.",
    )
}

/// A WebSocket is a connection that stays open, and a frame is a piece of what is sent over it.
#[cfg(feature = "problem")]
pub(crate) const fn explained_fault_protocol_what() -> Sentence<'static> {
    Sentence::plain(
        "socket.explained.fault.protocol.what",
        "The service sent a WebSocket frame the protocol does not allow.",
    )
}

/// A WebSocket is a connection that stays open, and a frame is a piece of what is sent over it. UTF-8 is how text is written in bytes.
#[cfg(feature = "problem")]
pub(crate) const fn explained_fault_not_text_what() -> Sentence<'static> {
    Sentence::plain(
        "socket.explained.fault.not_text.what",
        "The service sent text that is not UTF-8 over a WebSocket.",
    )
}

/// A WebSocket is a connection that stays open, and a frame is a piece of what is sent over it.
#[cfg(feature = "problem")]
pub(crate) const fn explained_fault_too_long_what() -> Sentence<'static> {
    Sentence::plain(
        "socket.explained.fault.too_long.what",
        "The service sent a WebSocket message longer than is taken.",
    )
}

/// The handshake is how a WebSocket is opened, and says how long a message may be.
#[cfg(feature = "problem")]
pub(crate) const fn explained_fault_too_long_todo() -> Sentence<'static> {
    Sentence::plain(
        "socket.explained.fault.too_long.todo",
        "Allow longer messages in the handshake if the service sends them, or ask it for less.",
    )
}

/// It is said of the address of a WebSocket, a connection that stays open.
#[cfg(feature = "problem")]
pub(crate) const fn explained_fault_todo() -> Sentence<'static> {
    Sentence::plain(
        "socket.explained.fault.todo",
        "Check that the address is the service's WebSocket, and tell its owner if it is.",
    )
}

/// A WebSocket is a connection that stays open, and a frame is a piece of what is sent over it.
#[cfg(feature = "problem")]
pub(crate) const fn explained_fault_means() -> Sentence<'static> {
    Sentence::plain(
        "socket.explained.fault.means",
        "The socket was closed, and what it was sending was lost.",
    )
}
