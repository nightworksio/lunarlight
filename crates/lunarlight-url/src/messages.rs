//! What this crate says to a person, each message a function of its arguments.
//!
//! Written from `messages/en.toml` by `lunarlight-catalog`, and never by hand: a test fails
//! where the two differ.

use lunarlight_said::{Message, Says};
#[cfg(feature = "problem")]
use lunarlight_said::Sentence;

/// The scheme is what a URL begins with, such as https.
pub(crate) const fn kind_no_base() -> Message<'static> {
    Message::plain("url.kind.no_base", "the text has no scheme and nothing to resolve it against")
}

/// The host is the name of the machine a URL leads to.
pub(crate) const fn kind_host_missing() -> Message<'static> {
    Message::plain("url.kind.host_missing", "the URL has no host where it needs one")
}

/// The host is the name of the machine a URL leads to.
pub(crate) const fn kind_empty_host() -> Message<'static> {
    Message::plain("url.kind.empty_host", "the host is empty")
}

/// The host is the name of the machine a URL leads to.
pub(crate) const fn kind_forbidden_code_point() -> Message<'static> {
    Message::plain("url.kind.forbidden_code_point", "the host holds a character no host may hold")
}

/// The host is the name of the machine a URL leads to. An IPv4 address is four numbers, such as 192.0.2.1.
pub(crate) const fn kind_ipv4() -> Message<'static> {
    Message::plain("url.kind.ipv4", "the host ends in a number and is no IPv4 address")
}

/// The host is the name of the machine a URL leads to. An IPv6 address is written in brackets there.
pub(crate) const fn kind_ipv6() -> Message<'static> {
    Message::plain("url.kind.ipv6", "the host in brackets is no IPv6 address")
}

/// The host is the name of the machine a URL leads to. The fault is a message of its own that says what is wrong with the name.
pub(crate) fn kind_domain(fault: &dyn Says) -> Message<'_> {
    let english = format!("the host is no domain: {fault}");
    Message::new("url.kind.domain", english)
        .public("fault", fault.said())
}

/// The port is the number after the host.
pub(crate) const fn kind_port() -> Message<'static> {
    Message::plain("url.kind.port", "the port is not a number from 0 to 65535")
}

/// A URL is the address of a page or a service.
pub(crate) const fn kind_too_long() -> Message<'static> {
    Message::plain("url.kind.too_long", "the text is too long to be read as a URL")
}

/// A URL is the address of a page or a service.
#[cfg(feature = "problem")]
pub(crate) const fn explained_what() -> Sentence<'static> {
    Sentence::plain("url.explained.what", "A URL could not be read.")
}

/// The request that was to go to the URL is not made.
#[cfg(feature = "problem")]
pub(crate) const fn explained_means() -> Sentence<'static> {
    Sentence::plain("url.explained.means", "Nothing is sent to it.")
}

/// What is in backquotes is an example and stays as it is.
#[cfg(feature = "problem")]
pub(crate) const fn explained_todo_no_base() -> Sentence<'static> {
    Sentence::plain("url.explained.todo.no_base", "Write the URL whole, its scheme first, as `https://example.com/`.")
}

/// The port is the number after the host.
#[cfg(feature = "problem")]
pub(crate) const fn explained_todo_port() -> Sentence<'static> {
    Sentence::plain("url.explained.todo.port", "Write the port as a whole number from 0 to 65535, or leave it out.")
}

/// What is in backquotes is written so in an address and stays as it is.
#[cfg(feature = "problem")]
pub(crate) const fn explained_todo_ipv6() -> Sentence<'static> {
    Sentence::plain("url.explained.todo.ipv6", "Write the IPv6 address in brackets as eight groups of hex digits, a run of zeros as `::`.")
}

/// The host is the name of the machine a URL leads to.
#[cfg(feature = "problem")]
pub(crate) const fn explained_todo_host() -> Sentence<'static> {
    Sentence::plain("url.explained.todo.host", "Write the host as a domain name or an IP address.")
}

/// The body of a request is what it carries besides its URL.
#[cfg(feature = "problem")]
pub(crate) const fn explained_todo_too_long() -> Sentence<'static> {
    Sentence::plain("url.explained.todo.too_long", "Shorten the URL: a long text belongs in the body of a request, not in its URL.")
}
