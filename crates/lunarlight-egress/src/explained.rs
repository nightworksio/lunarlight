//! What this crate says to a person, each message a function of its arguments.
//!
//! Written from `messages/en.toml` by `lunarlight-check messages --write`, and never by hand: a test
//! fails where the two differ.

#[cfg(feature = "problem")]
use lunarlight_said::{Sentence, Whole};

/// A policy says which addresses the application may reach. The reason is one of the messages under `inward`, about the address.
///
/// `egress.explained.inward.what`
#[cfg(feature = "problem")]
pub(crate) fn explained_inward_what<'m>(reason: &'m Sentence<'m>) -> Sentence<'m> {
    let english = format!("The address may not be reached: {reason}.");
    Sentence::new("egress.explained.inward.what", english)
        .public("reason", reason)
}

/// A policy says which addresses the application may reach. The reason is the words of what looks names up, in English.
///
/// `egress.explained.inward.unresolved_what`
#[cfg(feature = "problem")]
pub(crate) fn explained_inward_unresolved_what(reason: &str) -> Sentence<'_> {
    let english = format!("The address may not be reached: its name could not be looked up: {reason}.");
    Sentence::new("egress.explained.inward.unresolved_what", english)
        .public("reason", reason)
}

/// A policy says which addresses the application may reach.
///
/// `egress.explained.inward.means`
#[cfg(feature = "problem")]
pub(crate) const fn explained_inward_means() -> Sentence<'static> {
    Sentence::plain("egress.explained.inward.means", "Nothing was sent, so nothing was changed there.")
}

/// A policy says which addresses the application may reach.
///
/// `egress.explained.inward.nameless`
#[cfg(feature = "problem")]
pub(crate) const fn explained_inward_nameless() -> Sentence<'static> {
    Sentence::plain("egress.explained.inward.nameless", "Give an address that starts with https:// and names a host.")
}

/// A policy says which addresses the application may reach.
///
/// `egress.explained.inward.addressed`
#[cfg(feature = "problem")]
pub(crate) const fn explained_inward_addressed() -> Sentence<'static> {
    Sentence::plain("egress.explained.inward.addressed", "Take the user out of the address, and send it in a header.")
}

/// A policy says which addresses the application may reach.
///
/// `egress.explained.inward.unresolved`
#[cfg(feature = "problem")]
pub(crate) const fn explained_inward_unresolved() -> Sentence<'static> {
    Sentence::plain("egress.explained.inward.unresolved", "Check the name, and that names can be looked up from here.")
}

/// A policy says which addresses the application may reach.
///
/// `egress.explained.inward.nowhere`
#[cfg(feature = "problem")]
pub(crate) const fn explained_inward_nowhere() -> Sentence<'static> {
    Sentence::plain("egress.explained.inward.nowhere", "Check the name, and where it is meant to lead.")
}

/// A policy says which addresses the application may reach.
///
/// `egress.explained.inward.internal`
#[cfg(feature = "problem")]
pub(crate) const fn explained_inward_internal() -> Sentence<'static> {
    Sentence::plain("egress.explained.inward.internal", "Give an address on the internet, or allow internal ones if this is your own service.")
}

/// A policy says which addresses the application may reach. A special-use name is kept apart by a standard, such as `localhost`.
///
/// `egress.explained.inward.special_use`
#[cfg(feature = "problem")]
pub(crate) const fn explained_inward_special_use() -> Sentence<'static> {
    Sentence::plain("egress.explained.inward.special_use", "Give an address on the internet, or allow internal ones if this name is your own service's.")
}

/// A policy says which addresses the application may reach.
///
/// `egress.explained.inward.one_label`
#[cfg(feature = "problem")]
pub(crate) const fn explained_inward_one_label() -> Sentence<'static> {
    Sentence::plain("egress.explained.inward.one_label", "Give an address on the internet, or name this host in the policy if it is your own service.")
}

/// A policy says which addresses the application may reach.
///
/// `egress.explained.inward.unlisted`
#[cfg(feature = "problem")]
pub(crate) const fn explained_inward_unlisted() -> Sentence<'static> {
    Sentence::plain("egress.explained.inward.unlisted", "Give an address on a host the policy lists, or list the host if it is meant to be reached.")
}

/// A policy says which addresses the application may reach.
///
/// `egress.explained.inward.cleartext`
#[cfg(feature = "problem")]
pub(crate) const fn explained_inward_cleartext() -> Sentence<'static> {
    Sentence::plain("egress.explained.inward.cleartext", "Give a wss:// address, or allow cleartext if nobody else is on the network.")
}

/// A policy says which addresses the application may reach.
///
/// `egress.explained.inward.own`
#[cfg(feature = "problem")]
pub(crate) const fn explained_inward_own() -> Sentence<'static> {
    Sentence::plain("egress.explained.inward.own", "Give the address of another host: what is sent to this one's own comes back to it.")
}

/// The host is where the application runs, and the policy what it asks of each connection. The reason is one of the messages under `unkept`.
///
/// `egress.explained.unkept.what`
#[cfg(feature = "problem")]
pub(crate) fn explained_unkept_what<'m>(reason: &'m Sentence<'m>) -> Sentence<'m> {
    let english = format!("The policy cannot be kept: {reason}.");
    Sentence::new("egress.explained.unkept.what", english)
        .public("reason", reason)
}

/// The host is where the application runs, and the policy what it asks of each connection.
///
/// `egress.explained.unkept.means`
#[cfg(feature = "problem")]
pub(crate) const fn explained_unkept_means() -> Sentence<'static> {
    Sentence::plain("egress.explained.unkept.means", "Nothing can be sent until the policy is changed.")
}

/// The host is where the application runs, and the policy what it asks of each connection.
///
/// `egress.explained.unkept.names`
#[cfg(feature = "problem")]
pub(crate) const fn explained_unkept_names() -> Sentence<'static> {
    Sentence::plain("egress.explained.unkept.names", "Leave names unchecked if the network itself refuses internal addresses, or allow them if this calls only your own services.")
}

/// The host is where the application runs, and the policy what it asks of each connection. A special-use name is kept apart by a standard, such as `localhost`.
///
/// `egress.explained.unkept.special_use`
#[cfg(feature = "problem")]
pub(crate) const fn explained_unkept_special_use() -> Sentence<'static> {
    Sentence::plain("egress.explained.unkept.special_use", "Have special-use names refused, or allow internal addresses if this calls only your own services.")
}

/// The host is where the application runs, and the policy what it asks of each connection. A pin is the hash of a certificate a service may show.
///
/// `egress.explained.unkept.pins`
#[cfg(feature = "problem")]
pub(crate) const fn explained_unkept_pins() -> Sentence<'static> {
    Sentence::plain("egress.explained.unkept.pins", "Take the pins out, or send this from a host that can keep them.")
}

/// The host is where the application runs, and the policy what it asks of each connection. An authority is one that issues certificates.
///
/// `egress.explained.unkept.roots`
#[cfg(feature = "problem")]
pub(crate) const fn explained_unkept_roots() -> Sentence<'static> {
    Sentence::plain("egress.explained.unkept.roots", "Take the authorities out, or send this from a host that can add them.")
}

/// The host is where the application runs, and the policy what it asks of each connection.
///
/// `egress.explained.unkept.identity`
#[cfg(feature = "problem")]
pub(crate) const fn explained_unkept_identity() -> Sentence<'static> {
    Sentence::plain("egress.explained.unkept.identity", "Take the client's certificate out, or send this from a host that can show it.")
}

/// The host is where the application runs, and the policy what it asks of each connection.
///
/// `egress.explained.unkept.proxy`
#[cfg(feature = "problem")]
pub(crate) const fn explained_unkept_proxy() -> Sentence<'static> {
    Sentence::plain("egress.explained.unkept.proxy", "Take the proxy out, or send this from a host that can use one.")
}

/// The host is where the application runs, and the policy what it asks of each connection.
///
/// `egress.explained.unkept.deadline`
#[cfg(feature = "problem")]
pub(crate) const fn explained_unkept_deadline() -> Sentence<'static> {
    Sentence::plain("egress.explained.unkept.deadline", "Take the deadline out and keep a total for each request, or send this from a host that has a timer.")
}

/// A policy says which addresses the application may reach.
///
/// `egress.explained.unresolved.what`
#[cfg(feature = "problem")]
pub(crate) const fn explained_unresolved_what() -> Sentence<'static> {
    Sentence::plain("egress.explained.unresolved.what", "The name of the host could not be looked up.")
}

/// A policy says which addresses the application may reach.
///
/// `egress.explained.unresolved.todo`
#[cfg(feature = "problem")]
pub(crate) const fn explained_unresolved_todo() -> Sentence<'static> {
    Sentence::plain("egress.explained.unresolved.todo", "Check the name, and that names can be looked up from here, then try again.")
}

/// A list names the hosts or the origins a policy allows. An origin is a scheme and a host, such as `https://cdn.example`. A label is a part of a name between two dots.
///
/// `egress.explained.listed.labels_what`
#[cfg(feature = "problem")]
pub(crate) fn explained_listed_labels_what(place: impl Into<Whole>) -> Sentence<'static> {
    let place: Whole = place.into();
    let english = format!("Host number {place} on the list is not a name of one label.");
    Sentence::new("egress.explained.listed.labels_what", english)
        .public("place", place)
}

/// A list names the hosts or the origins a policy allows. An origin is a scheme and a host, such as `https://cdn.example`. A label is a part of a name between two dots.
///
/// `egress.explained.listed.labels_todo`
#[cfg(feature = "problem")]
pub(crate) const fn explained_listed_labels_todo() -> Sentence<'static> {
    Sentence::plain("egress.explained.listed.labels_todo", "Write it as one label, such as db, and leave out a longer name or an address, which is judged by where it leads.")
}

/// A list names the hosts or the origins a policy allows. An origin is a scheme and a host, such as `https://cdn.example`.
///
/// `egress.explained.listed.host_what`
#[cfg(feature = "problem")]
pub(crate) fn explained_listed_host_what(place: impl Into<Whole>) -> Sentence<'static> {
    let place: Whole = place.into();
    let english = format!("Host number {place} on the list is not a name or an address on its own.");
    Sentence::new("egress.explained.listed.host_what", english)
        .public("place", place)
}

/// A list names the hosts or the origins a policy allows. An origin is a scheme and a host, such as `https://cdn.example`. A wildcard is a sign that stands for any name.
///
/// `egress.explained.listed.host_todo`
#[cfg(feature = "problem")]
pub(crate) const fn explained_listed_host_todo() -> Sentence<'static> {
    Sentence::plain("egress.explained.listed.host_todo", "Write it as a host name of letters, digits and hyphens, such as api.example, or as an address, without a scheme, a port, a path or a wildcard; a name in another script in its ASCII form (xn--).")
}

/// A list names the hosts or the origins a policy allows. An origin is a scheme and a host, such as `https://cdn.example`.
///
/// `egress.explained.listed.origin_what`
#[cfg(feature = "problem")]
pub(crate) fn explained_listed_origin_what(place: impl Into<Whole>) -> Sentence<'static> {
    let place: Whole = place.into();
    let english = format!("Origin number {place} on the list is not a scheme and a host on their own.");
    Sentence::new("egress.explained.listed.origin_what", english)
        .public("place", place)
}

/// A list names the hosts or the origins a policy allows. An origin is a scheme and a host, such as `https://cdn.example`. A wildcard is a sign that stands for any name.
///
/// `egress.explained.listed.origin_todo`
#[cfg(feature = "problem")]
pub(crate) const fn explained_listed_origin_todo() -> Sentence<'static> {
    Sentence::plain("egress.explained.listed.origin_todo", "Write it as a URL begins, such as https://cdn.example or https://cdn.example:8443, without a user, a path or a wildcard; a name in another script in its ASCII form (xn--).")
}

/// A list names the hosts or the origins a policy allows. An origin is a scheme and a host, such as `https://cdn.example`.
///
/// `egress.explained.listed.means`
#[cfg(feature = "problem")]
pub(crate) const fn explained_listed_means() -> Sentence<'static> {
    Sentence::plain("egress.explained.listed.means", "The list was not taken, so nothing is allowed by it.")
}

/// A proxy is a server requests go through. The reason is one of the messages under `proxy`.
///
/// `egress.explained.proxy.what`
#[cfg(feature = "problem")]
pub(crate) fn explained_proxy_what<'m>(reason: &'m Sentence<'m>) -> Sentence<'m> {
    let english = format!("The proxy is not reached: {reason}.");
    Sentence::new("egress.explained.proxy.what", english)
        .public("reason", reason)
}

/// A proxy is a server requests go through.
///
/// `egress.explained.proxy.means`
#[cfg(feature = "problem")]
pub(crate) const fn explained_proxy_means() -> Sentence<'static> {
    Sentence::plain("egress.explained.proxy.means", "No connection goes through the proxy, so nothing was sent through it or told to it.")
}

/// A proxy is a server requests go through.
///
/// `egress.explained.proxy.unreadable`
#[cfg(feature = "problem")]
pub(crate) const fn explained_proxy_unreadable() -> Sentence<'static> {
    Sentence::plain("egress.explained.proxy.unreadable", "Write the proxy as a URL, such as https://proxy.example:3128.")
}

/// A proxy is a server requests go through.
///
/// `egress.explained.proxy.scheme`
#[cfg(feature = "problem")]
pub(crate) const fn explained_proxy_scheme() -> Sentence<'static> {
    Sentence::plain("egress.explained.proxy.scheme", "Give a proxy at an http or an https URL.")
}

/// A proxy is a server requests go through. The user is who logs in to it.
///
/// `egress.explained.proxy.in_the_clear`
#[cfg(feature = "problem")]
pub(crate) const fn explained_proxy_in_the_clear() -> Sentence<'static> {
    Sentence::plain("egress.explained.proxy.in_the_clear", "Reach the proxy at an https URL, take the user out of its URL, or let the policy send it in the clear if whoever reads the network to the proxy may read it.")
}

/// A proxy is a server requests go through. The user is who logs in to it.
///
/// `egress.explained.proxy.user`
#[cfg(feature = "problem")]
pub(crate) const fn explained_proxy_user() -> Sentence<'static> {
    Sentence::plain("egress.explained.proxy.user", "Write the user without a colon, and the user and the password without control characters.")
}

/// A pin is the hash of a certificate a service may show. The reason is one of the messages under `pins`.
///
/// `egress.explained.pins.what`
#[cfg(feature = "problem")]
pub(crate) fn explained_pins_what<'m>(reason: &'m Sentence<'m>) -> Sentence<'m> {
    let english = format!("The pins are not read: {reason}.");
    Sentence::new("egress.explained.pins.what", english)
        .public("reason", reason)
}

/// A pin is the hash of a certificate a service may show.
///
/// `egress.explained.pins.means`
#[cfg(feature = "problem")]
pub(crate) const fn explained_pins_means() -> Sentence<'static> {
    Sentence::plain("egress.explained.pins.means", "No pin of the list is taken, so nothing is sent until it is read.")
}

/// A pin is the hash of a certificate a service may show.
///
/// `egress.explained.pins.larger`
#[cfg(feature = "problem")]
pub(crate) const fn explained_pins_larger() -> Sentence<'static> {
    Sentence::plain("egress.explained.pins.larger", "List the pins in use and the next, and take out those of certificates no service shows any more.")
}

/// A pin is the hash of a certificate a service may show. SHA-256 is a way to make a hash, and DER the form of a certificate.
///
/// `egress.explained.pins.not_a_pin`
#[cfg(feature = "problem")]
pub(crate) const fn explained_pins_not_a_pin() -> Sentence<'static> {
    Sentence::plain("egress.explained.pins.not_a_pin", "Write each pin as the SHA-256 of a certificate's DER in 64 lower-case hexadecimal digits, one on each line, and start a comment with #.")
}

/// A pin is the hash of a certificate a service may show.
///
/// `egress.explained.pins.duplicate`
#[cfg(feature = "problem")]
pub(crate) const fn explained_pins_duplicate() -> Sentence<'static> {
    Sentence::plain("egress.explained.pins.duplicate", "Take out the pin listed twice, or write the one it was meant to be.")
}

/// A pin is the hash of a certificate a service may show. An authority is one that issues certificates.
///
/// `egress.explained.pins.empty`
#[cfg(feature = "problem")]
pub(crate) const fn explained_pins_empty() -> Sentence<'static> {
    Sentence::plain("egress.explained.pins.empty", "List the pin of the certificate the service shows, or take the pins out of the policy to trust the authorities.")
}

/// A tunnel is a connection a proxy opens for a client that asks with `CONNECT`. The reason is one of the messages under `tunnel`.
///
/// `egress.explained.tunnel.what`
#[cfg(feature = "problem")]
pub(crate) fn explained_tunnel_what<'m>(reason: &'m Sentence<'m>) -> Sentence<'m> {
    let english = format!("The tunnel was not opened: {reason}.");
    Sentence::new("egress.explained.tunnel.what", english)
        .public("reason", reason)
}

/// A tunnel is a connection a proxy opens for a client that asks with `CONNECT`.
///
/// `egress.explained.tunnel.means`
#[cfg(feature = "problem")]
pub(crate) const fn explained_tunnel_means() -> Sentence<'static> {
    Sentence::plain("egress.explained.tunnel.means", "No tunnel was opened, so nothing passed through it.")
}

/// A tunnel is a connection a proxy opens for a client that asks with `CONNECT`. The target is where it is to go.
///
/// `egress.explained.tunnel.ask`
#[cfg(feature = "problem")]
pub(crate) const fn explained_tunnel_ask() -> Sentence<'static> {
    Sentence::plain("egress.explained.tunnel.ask", "Ask with a CONNECT request of HTTP/1 whose target is a host and a port alone, such as api.example:443.")
}

/// A tunnel is a connection a proxy opens for a client that asks with `CONNECT`. The head is the first lines of a request.
///
/// `egress.explained.tunnel.cut`
#[cfg(feature = "problem")]
pub(crate) const fn explained_tunnel_cut() -> Sentence<'static> {
    Sentence::plain("egress.explained.tunnel.cut", "Send the whole head of the request before closing the connection.")
}

/// A tunnel is a connection a proxy opens for a client that asks with `CONNECT`. The head is the first lines of a request.
///
/// `egress.explained.tunnel.late`
#[cfg(feature = "problem")]
pub(crate) const fn explained_tunnel_late() -> Sentence<'static> {
    Sentence::plain("egress.explained.tunnel.late", "Send the head of the request as soon as the connection is made.")
}

/// A tunnel is a connection a proxy opens for a client that asks with `CONNECT`. The head is the first lines of a request, and a field one of them.
///
/// `egress.explained.tunnel.too_long`
#[cfg(feature = "problem")]
pub(crate) const fn explained_tunnel_too_long() -> Sentence<'static> {
    Sentence::plain("egress.explained.tunnel.too_long", "Send a shorter head, with fewer or shorter fields.")
}

/// A tunnel is a connection a proxy opens for a client that asks with `CONNECT`. `Host` is a field of the request.
///
/// `egress.explained.tunnel.host_header`
#[cfg(feature = "problem")]
pub(crate) const fn explained_tunnel_host_header() -> Sentence<'static> {
    Sentence::plain("egress.explained.tunnel.host_header", "Send one Host field, which names the host the tunnel goes to.")
}

/// A tunnel is a connection a proxy opens for a client that asks with `CONNECT`. `Content-Length` and `Transfer-Encoding` are fields of a request.
///
/// `egress.explained.tunnel.content`
#[cfg(feature = "problem")]
pub(crate) const fn explained_tunnel_content() -> Sentence<'static> {
    Sentence::plain("egress.explained.tunnel.content", "Send the CONNECT without content, and without a Content-Length or a Transfer-Encoding.")
}

/// A tunnel is a connection a proxy opens for a client that asks with `CONNECT`.
///
/// `egress.explained.tunnel.unlisted_port`
#[cfg(feature = "problem")]
pub(crate) const fn explained_tunnel_unlisted_port() -> Sentence<'static> {
    Sentence::plain("egress.explained.tunnel.unlisted_port", "Ask for a port the policy lists, or list the port if it is meant to be reached.")
}

/// A tunnel is a connection a proxy opens for a client that asks with `CONNECT`. The code is the program's own, which says where a secret may go.
///
/// `egress.explained.tunnel.misdirected`
#[cfg(feature = "problem")]
pub(crate) const fn explained_tunnel_misdirected() -> Sentence<'static> {
    Sentence::plain("egress.explained.tunnel.misdirected", "Check the URL the request was made for: a secret goes only to the hosts the code that reads it binds it to, over HTTPS unless that code takes plain HTTP.")
}

/// A tunnel is a connection a proxy opens for a client that asks with `CONNECT`.
///
/// `egress.explained.tunnel.unreached`
#[cfg(feature = "problem")]
pub(crate) const fn explained_tunnel_unreached() -> Sentence<'static> {
    Sentence::plain("egress.explained.tunnel.unreached", "Check that the host is up and takes connections on that port, then try again.")
}

/// A tunnel is a connection a proxy opens for a client that asks with `CONNECT`.
///
/// `egress.explained.tunnel.timed_out`
#[cfg(feature = "problem")]
pub(crate) const fn explained_tunnel_timed_out() -> Sentence<'static> {
    Sentence::plain("egress.explained.tunnel.timed_out", "Try again later, and check that the host is up.")
}
