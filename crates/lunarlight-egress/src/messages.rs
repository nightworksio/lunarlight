//! What this crate says to a person, each message a function of its arguments.
//!
//! Written from `messages/en.toml` by `lunarlight-check messages --write`, and never by hand: a test
//! fails where the two differ.

use lunarlight_said::{Message, Says, Sentence, Whole};

/// A list names the hosts or the origins a policy allows. An origin is a scheme and a host, such as `https://cdn.example`. The fault is a message of its own that says what is wrong with the name of the host.
///
/// `egress.entry.name`
pub(crate) fn entry_name(fault: &dyn Says) -> Message<'_> {
    let english = format!("{fault}");
    Message::new("egress.entry.name", english)
        .public("fault", fault.said())
}

/// A list names the hosts or the origins a policy allows. An origin is a scheme and a host, such as `https://cdn.example`.
///
/// `egress.entry.address`
pub(crate) const fn entry_address() -> Message<'static> {
    Message::plain("egress.entry.address", "the host is not written as an address is")
}

/// A list names the hosts or the origins a policy allows. An origin is a scheme and a host, such as `https://cdn.example`. An A-label is a part of a domain name that begins with `xn--` and stands for one in another script.
///
/// `egress.entry.unreached`
pub(crate) const fn entry_unreached() -> Message<'static> {
    Message::plain("egress.entry.unreached", "the host has an A-label no client reaches")
}

/// A list names the hosts or the origins a policy allows. An origin is a scheme and a host, such as `https://cdn.example`. A label is a part of a name between two dots.
///
/// `egress.entry.labels`
pub(crate) const fn entry_labels() -> Message<'static> {
    Message::plain("egress.entry.labels", "the host is not a name of one label")
}

/// A list names the hosts or the origins a policy allows. An origin is a scheme and a host, such as `https://cdn.example`.
///
/// `egress.entry.origin`
pub(crate) const fn entry_origin() -> Message<'static> {
    Message::plain("egress.entry.origin", "the entry is not a scheme and a host, with any port, on their own")
}

/// A list names the hosts or the origins a policy allows. An origin is a scheme and a host, such as `https://cdn.example`. The fault is one of the messages under `entry`, and the byte where in the entry it is, counted from 0.
///
/// `egress.entry.at_byte`
pub(crate) fn entry_at_byte(fault: &dyn Says, at: impl Into<Whole>) -> Message<'_> {
    let at: Whole = at.into();
    let english = format!("{fault}, at byte {at}");
    Message::new("egress.entry.at_byte", english)
        .public("fault", fault.said())
        .public("at", at)
}

/// A list names the hosts or the origins a policy allows. An origin is a scheme and a host, such as `https://cdn.example`. The fault is one of the messages under `entry`.
///
/// `egress.listed.labels`
pub(crate) fn listed_labels(place: impl Into<Whole>, fault: &dyn Says) -> Message<'_> {
    let place: Whole = place.into();
    let english = format!("host number {place} on the list: {fault}");
    Message::new("egress.listed.labels", english)
        .public("place", place)
        .public("fault", fault.said())
}

/// A list names the hosts or the origins a policy allows. An origin is a scheme and a host, such as `https://cdn.example`. The fault is one of the messages under `entry`.
///
/// `egress.listed.host`
pub(crate) fn listed_host(place: impl Into<Whole>, fault: &dyn Says) -> Message<'_> {
    let place: Whole = place.into();
    let english = format!("host number {place} on the list is not a name or an address on its own: {fault}");
    Message::new("egress.listed.host", english)
        .public("place", place)
        .public("fault", fault.said())
}

/// A list names the hosts or the origins a policy allows. An origin is a scheme and a host, such as `https://cdn.example`.
///
/// `egress.listed.origin`
pub(crate) fn listed_origin(place: impl Into<Whole>) -> Message<'static> {
    let place: Whole = place.into();
    let english = format!("origin number {place} on the list is not a scheme and a host, with any port, on their own");
    Message::new("egress.listed.origin", english)
        .public("place", place)
}

/// A list names the hosts or the origins a policy allows. An origin is a scheme and a host, such as `https://cdn.example`. The fault is one of the messages under `entry`.
///
/// `egress.listed.origin_host`
pub(crate) fn listed_origin_host(place: impl Into<Whole>, fault: &dyn Says) -> Message<'_> {
    let place: Whole = place.into();
    let english = format!("origin number {place} on the list is not a scheme and a host, with any port, on their own: {fault}");
    Message::new("egress.listed.origin_host", english)
        .public("place", place)
        .public("fault", fault.said())
}

/// It stands within a message, of an address the application was asked to reach.
///
/// `egress.inward.nameless`
pub(crate) const fn inward_nameless() -> Message<'static> {
    Message::plain("egress.inward.nameless", "it is not a web address with a host")
}

/// It stands within a message, of an address the application was asked to reach. A credential is what proves who somebody is.
///
/// `egress.inward.addressed`
pub(crate) const fn inward_addressed() -> Message<'static> {
    Message::plain("egress.inward.addressed", "it names a user, and a credential goes in a header")
}

/// It stands within a message, of an address the application was asked to reach. The reason is the words of what looks names up, in English.
///
/// `egress.inward.unresolved`
pub(crate) fn inward_unresolved(reason: &str) -> Message<'_> {
    let english = format!("its name could not be looked up: {reason}");
    Message::new("egress.inward.unresolved", english)
        .private("reason", reason)
}

/// It stands within a message, of an address the application was asked to reach.
///
/// `egress.inward.nowhere`
pub(crate) const fn inward_nowhere() -> Message<'static> {
    Message::plain("egress.inward.nowhere", "its host stands for no address that may be reached")
}

/// It stands within a message, of an address the application was asked to reach.
///
/// `egress.inward.internal`
pub(crate) const fn inward_internal() -> Message<'static> {
    Message::plain("egress.inward.internal", "its host stands for an address that is not on the internet")
}

/// It stands within a message, of an address the application was asked to reach. A special-use name is kept apart by a standard, such as `localhost`.
///
/// `egress.inward.special_use`
pub(crate) const fn inward_special_use() -> Message<'static> {
    Message::plain("egress.inward.special_use", "its host is a special-use name, which leads nowhere on the internet")
}

/// It stands within a message, of an address the application was asked to reach. A label is a part of a name between two dots.
///
/// `egress.inward.one_label`
pub(crate) const fn inward_one_label() -> Message<'static> {
    Message::plain("egress.inward.one_label", "its host is a name of one label, which no host on the internet has")
}

/// It stands within a message, of an address the application was asked to reach. A policy says which addresses the application may reach.
///
/// `egress.inward.unlisted`
pub(crate) const fn inward_unlisted() -> Message<'static> {
    Message::plain("egress.inward.unlisted", "its host is not one the policy lists")
}

/// It stands within a message, of an address the application was asked to reach. A handshake is what opens a connection.
///
/// `egress.inward.cleartext`
pub(crate) const fn inward_cleartext() -> Message<'static> {
    Message::plain("egress.inward.cleartext", "it is not secured, so no secret is sent in its handshake")
}

/// It stands within a message, of an address the application was asked to reach. The host at the end is where the application runs.
///
/// `egress.inward.own`
pub(crate) const fn inward_own() -> Message<'static> {
    Message::plain("egress.inward.own", "its host stands for an address of this host's own")
}

/// It stands within a message, of an address the application was asked to reach. The refusal is a message of its own, which says where a secret may not go.
///
/// `egress.inward.misdirected`
pub(crate) fn inward_misdirected(refusal: &dyn Says) -> Message<'_> {
    let english = format!("{refusal}");
    Message::new("egress.inward.misdirected", english)
        .public("refusal", refusal.said())
}

/// The host is where the application runs, and the policy what it asks of each connection.
///
/// `egress.unkept.names`
pub(crate) const fn unkept_names() -> Sentence<'static> {
    Sentence::plain("egress.unkept.names", "this host looks names up itself, so a policy has to leave them unchecked or allow internal addresses")
}

/// The host is where the application runs, and the policy what it asks of each connection. A special-use name is kept apart by a standard, such as `localhost`.
///
/// `egress.unkept.special_use`
pub(crate) const fn unkept_special_use() -> Sentence<'static> {
    Sentence::plain("egress.unkept.special_use", "names go unchecked here, so a special-use name cannot be looked up and judged by where it leads")
}

/// The host is where the application runs, and the policy what it asks of each connection. To pin a certificate is to accept no other.
///
/// `egress.unkept.pins`
pub(crate) const fn unkept_pins() -> Sentence<'static> {
    Sentence::plain("egress.unkept.pins", "this host chooses the certificates it accepts, so none can be pinned")
}

/// The host is where the application runs, and the policy what it asks of each connection. An authority is one that issues certificates.
///
/// `egress.unkept.roots`
pub(crate) const fn unkept_roots() -> Sentence<'static> {
    Sentence::plain("egress.unkept.roots", "this host chooses the authorities it trusts, so none can be added")
}

/// The host is where the application runs, and the policy what it asks of each connection.
///
/// `egress.unkept.identity`
pub(crate) const fn unkept_identity() -> Sentence<'static> {
    Sentence::plain("egress.unkept.identity", "this host makes the connection itself, so it shows no certificate of the client's")
}

/// The host is where the application runs, and the policy what it asks of each connection. A proxy is a server requests go through.
///
/// `egress.unkept.proxy`
pub(crate) const fn unkept_proxy() -> Sentence<'static> {
    Sentence::plain("egress.unkept.proxy", "this host connects by itself, so it goes through no proxy")
}

/// The host is where the application runs, and the policy what it asks of each connection.
///
/// `egress.unkept.deadline`
pub(crate) const fn unkept_deadline() -> Sentence<'static> {
    Sentence::plain("egress.unkept.deadline", "this host gives no way to give a request up, so none can be held to a deadline")
}

/// A proxy is a server requests go through. It stands within a message.
///
/// `egress.proxy.unreadable`
pub(crate) const fn proxy_unreadable() -> Sentence<'static> {
    Sentence::plain("egress.proxy.unreadable", "its URL cannot be read")
}

/// A proxy is a server requests go through. It stands within a message. A tunnel is a connection a proxy opens for whoever asks.
///
/// `egress.proxy.scheme`
pub(crate) const fn proxy_scheme() -> Sentence<'static> {
    Sentence::plain("egress.proxy.scheme", "a tunnel is asked of an http or https proxy alone")
}

/// A proxy is a server requests go through. It stands within a message. The user is who logs in to it.
///
/// `egress.proxy.in_the_clear`
pub(crate) const fn proxy_in_the_clear() -> Sentence<'static> {
    Sentence::plain("egress.proxy.in_the_clear", "its user would be sent in the clear, so it is reached over https or told no user")
}

/// A proxy is a server requests go through. It stands within a message. The user is who logs in to it.
///
/// `egress.proxy.user`
pub(crate) const fn proxy_user() -> Sentence<'static> {
    Sentence::plain("egress.proxy.user", "its user cannot be sent")
}

/// A pin is the hash of a certificate a service may show.
///
/// `egress.pins.too_large`
pub(crate) fn pins_too_large(limit: impl Into<Whole>) -> Sentence<'static> {
    let limit: Whole = limit.into();
    let english = format!("the list of pins is longer than {limit} bytes");
    Sentence::new("egress.pins.too_large", english)
        .public("limit", limit)
}

/// A pin is the hash of a certificate a service may show.
///
/// `egress.pins.not_a_pin`
pub(crate) const fn pins_not_a_pin() -> Sentence<'static> {
    Sentence::plain("egress.pins.not_a_pin", "the line is not 64 lower-case hexadecimal digits")
}

/// A pin is the hash of a certificate a service may show.
///
/// `egress.pins.duplicate`
pub(crate) const fn pins_duplicate() -> Sentence<'static> {
    Sentence::plain("egress.pins.duplicate", "the pin is listed on an earlier line already")
}

/// A pin is the hash of a certificate a service may show.
///
/// `egress.pins.too_many`
pub(crate) fn pins_too_many(limit: impl Into<Whole>) -> Sentence<'static> {
    let limit: Whole = limit.into();
    let english = format!("the list holds more than {limit} pins");
    Sentence::new("egress.pins.too_many", english)
        .public("limit", limit)
}

/// A pin is the hash of a certificate a service may show.
///
/// `egress.pins.empty`
pub(crate) const fn pins_empty() -> Sentence<'static> {
    Sentence::plain("egress.pins.empty", "the list holds no pin")
}

/// A tunnel is a connection a proxy opens for a client that asks with `CONNECT`. The head is the first lines of a request.
///
/// `egress.tunnel.head`
pub(crate) const fn tunnel_head() -> Message<'static> {
    Message::plain("egress.tunnel.head", "the request's head is not one of HTTP/1")
}

/// A tunnel is a connection a proxy opens for a client that asks with `CONNECT`. The head is the first lines of a request.
///
/// `egress.tunnel.cut`
pub(crate) const fn tunnel_cut() -> Message<'static> {
    Message::plain("egress.tunnel.cut", "the connection ended before the request's head did")
}

/// A tunnel is a connection a proxy opens for a client that asks with `CONNECT`. The head is the first lines of a request.
///
/// `egress.tunnel.late`
pub(crate) const fn tunnel_late() -> Message<'static> {
    Message::plain("egress.tunnel.late", "the request's head did not arrive in time")
}

/// A tunnel is a connection a proxy opens for a client that asks with `CONNECT`. The head is the first lines of a request.
///
/// `egress.tunnel.too_long`
pub(crate) const fn tunnel_too_long() -> Message<'static> {
    Message::plain("egress.tunnel.too_long", "the request's head is too long")
}

/// A tunnel is a connection a proxy opens for a client that asks with `CONNECT`.
///
/// `egress.tunnel.version`
pub(crate) const fn tunnel_version() -> Message<'static> {
    Message::plain("egress.tunnel.version", "only HTTP/1 asks for a tunnel here")
}

/// A tunnel is a connection a proxy opens for a client that asks with `CONNECT`.
///
/// `egress.tunnel.method`
pub(crate) const fn tunnel_method() -> Message<'static> {
    Message::plain("egress.tunnel.method", "only CONNECT is answered here")
}

/// A tunnel is a connection a proxy opens for a client that asks with `CONNECT`. The target is where it is to go.
///
/// `egress.tunnel.target`
pub(crate) const fn tunnel_target() -> Message<'static> {
    Message::plain("egress.tunnel.target", "the target is not a host and a port alone")
}

/// A tunnel is a connection a proxy opens for a client that asks with `CONNECT`. The target is where it is to go.
///
/// `egress.tunnel.port`
pub(crate) const fn tunnel_port() -> Message<'static> {
    Message::plain("egress.tunnel.port", "the target names no port a connection is made to")
}

/// A tunnel is a connection a proxy opens for a client that asks with `CONNECT`. The target is where it is to go. The fault is a message of its own that says what is wrong with the name.
///
/// `egress.tunnel.host`
pub(crate) fn tunnel_host(fault: &dyn Says) -> Message<'_> {
    let english = format!("the target's host is neither an address nor a host name: {fault}");
    Message::new("egress.tunnel.host", english)
        .public("fault", fault.said())
}

/// A tunnel is a connection a proxy opens for a client that asks with `CONNECT`. `Host` is a field of the request.
///
/// `egress.tunnel.host_header`
pub(crate) const fn tunnel_host_header() -> Message<'static> {
    Message::plain("egress.tunnel.host_header", "the request has no one Host that names a host")
}

/// A tunnel is a connection a proxy opens for a client that asks with `CONNECT`.
///
/// `egress.tunnel.content`
pub(crate) const fn tunnel_content() -> Message<'static> {
    Message::plain("egress.tunnel.content", "a CONNECT carries no content")
}

/// A tunnel is a connection a proxy opens for a client that asks with `CONNECT`.
///
/// `egress.tunnel.unlisted_port`
pub(crate) const fn tunnel_unlisted_port() -> Message<'static> {
    Message::plain("egress.tunnel.unlisted_port", "no tunnel is opened to that port")
}

/// A tunnel is a connection a proxy opens for a client that asks with `CONNECT`.
///
/// `egress.tunnel.unresolved`
pub(crate) const fn tunnel_unresolved() -> Sentence<'static> {
    Sentence::plain("egress.tunnel.unresolved", "the tunnel's host could not be looked up")
}

/// A tunnel is a connection a proxy opens for a client that asks with `CONNECT`. The reason is one of the messages under `inward`, about the address.
///
/// `egress.tunnel.inward`
pub(crate) fn tunnel_inward(reason: &dyn Says) -> Message<'_> {
    let english = format!("the tunnel may not be opened: {reason}");
    Message::new("egress.tunnel.inward", english)
        .public("reason", reason.said())
}

/// A tunnel is a connection a proxy opens for a client that asks with `CONNECT`.
///
/// `egress.tunnel.unreached`
pub(crate) const fn tunnel_unreached() -> Message<'static> {
    Message::plain("egress.tunnel.unreached", "the tunnel's host could not be reached")
}

/// A tunnel is a connection a proxy opens for a client that asks with `CONNECT`.
///
/// `egress.tunnel.timed_out`
pub(crate) const fn tunnel_timed_out() -> Message<'static> {
    Message::plain("egress.tunnel.timed_out", "the tunnel's host did not answer in time")
}
