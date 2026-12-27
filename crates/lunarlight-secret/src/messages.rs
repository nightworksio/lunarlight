//! What this crate says to a person, each message a function of its arguments.
//!
//! Written from `messages/en.toml` by `lunarlight-check messages --write`, and never by hand: a test
//! fails where the two differ.

use lunarlight_said::{Message, Says, Whole};

/// The name is that of a secret, such as `SMTP_LOGIN`; the platform is where the program runs.
///
/// `secret.unread.missing`
pub(crate) fn unread_missing(name: &str) -> Message<'_> {
    let english = format!("no secret is named {name}; set it where this platform keeps secrets");
    Message::new("secret.unread.missing", english)
        .public("name", name)
}

/// The secret was found in more than one of the four places named: two environment variables, a file and a store.
///
/// `secret.unread.clashing`
pub(crate) fn unread_clashing(name: &str) -> Message<'_> {
    let english = format!("{name} is given more than one way, among {name}, {name}_FILE, the secrets directory and the secret store; keep one");
    Message::new("secret.unread.clashing", english)
        .public("name", name)
}

/// The path is of the file that holds the secret, and the reason is the words of the operating system.
///
/// `secret.unread.unreadable`
pub(crate) fn unread_unreadable<'m>(name: &'m str, path: &'m str, reason: &'m str) -> Message<'m> {
    let english = format!("{name} is named in {path}, which could not be read: {reason}");
    Message::new("secret.unread.unreadable", english)
        .public("name", name)
        .private("path", path)
        .private("reason", reason)
}

/// The reason is the words of the service that keeps the secrets.
///
/// `secret.unread.unavailable`
pub(crate) fn unread_unavailable<'m>(name: &'m str, reason: &'m str) -> Message<'m> {
    let english = format!("{name} could not be read where this platform keeps secrets: {reason}");
    Message::new("secret.unread.unavailable", english)
        .public("name", name)
        .private("reason", reason)
}

/// The fault is a whole sentence in English about the name of a host, such as 'the host name is empty'.
///
/// `secret.host.name`
pub(crate) fn host_name(fault: &str) -> Message<'_> {
    let english = String::from(fault);
    Message::new("secret.host.name", english)
        .public("fault", fault)
}

/// The host was written as an IP address, and wrong.
///
/// `secret.host.address`
pub(crate) const fn host_address() -> Message<'static> {
    Message::plain("secret.host.address", "the host is not written as an address is")
}

/// An A-label is a part of a domain name that begins with `xn--` and stands for one in another script.
///
/// `secret.host.unreached`
pub(crate) const fn host_unreached() -> Message<'static> {
    Message::plain("secret.host.unreached", "the host has an A-label no client reaches")
}

/// A list of hosts was given for a secret. The number is the place of the wrong one in the list, and the byte where in it the fault is.
///
/// `secret.bound.not_a_host`
pub(crate) fn bound_not_a_host(place: impl Into<Whole>, fault: &dyn Says, at: impl Into<Whole>) -> Message<'_> {
    let place: Whole = place.into();
    let at: Whole = at.into();
    let english = format!("host number {place} a secret is bound to is not a name or an address on its own: {fault}, at byte {at}");
    Message::new("secret.bound.not_a_host", english)
        .public("place", place)
        .public("fault", fault.said())
        .public("at", at)
}

/// A secret can be bound to hosts, the only ones it may be sent to.
///
/// `secret.misdirected.hostless`
pub(crate) const fn misdirected_hostless() -> Message<'static> {
    Message::plain("secret.misdirected.hostless", "a secret bound to hosts goes to no URL without a host that is a name or an address every reader finds")
}

/// The host is where the request was to go.
///
/// `secret.misdirected.unlisted`
pub(crate) fn misdirected_unlisted(host: &str) -> Message<'_> {
    let english = format!("a secret bound to hosts goes to no other, and {host} is not one of them");
    Message::new("secret.misdirected.unlisted", english)
        .public("host", host)
}

/// The host is where the request was to go, unencrypted.
///
/// `secret.misdirected.plain`
pub(crate) fn misdirected_plain(host: &str) -> Message<'_> {
    let english = format!("a secret bound to hosts goes over https alone, and the request to {host} is plain http");
    Message::new("secret.misdirected.plain", english)
        .public("host", host)
}

/// The refusal is one of the messages above, for a secret that has a name.
///
/// `secret.misdirected.named`
pub(crate) fn misdirected_named<'m>(refusal: &'m dyn Says, name: &'m str) -> Message<'m> {
    let english = format!("{refusal}, in the secret {name}");
    Message::new("secret.misdirected.named", english)
        .public("refusal", refusal.said())
        .public("name", name)
}
