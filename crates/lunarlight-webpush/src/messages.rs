//! What this crate says to a person, each message a function of its arguments.
//!
//! Written from `messages/en.toml` by `lunarlight-catalog`, and never by hand: a test fails
//! where the two differ.

use lunarlight_said::{Message, Says, Whole};
#[cfg(feature = "problem")]
use lunarlight_said::Sentence;

/// The endpoint is the address at a push service a message for one browser is sent to.
pub(crate) fn kind_endpoint(most: impl Into<Whole>) -> Message<'static> {
    let most: Whole = most.into();
    let english = format!("the endpoint is not an https URL with a host, no login and no fragment, of at most {most} bytes");
    Message::new("webpush.kind.endpoint", english)
        .public("most", most)
}

/// The endpoint is the address at a push service a message for one browser is sent to. A browser subscribes through the push service of whoever made it.
pub(crate) const fn kind_service() -> Message<'static> {
    Message::plain("webpush.kind.service", "the endpoint is not at a push service a browser subscribes through")
}

/// A subscription is what a browser gave a site to push to it. `p256dh` and `auth` are names in it and stay as they are.
pub(crate) fn kind_subscription(most: impl Into<Whole>) -> Message<'static> {
    let most: Whole = most.into();
    let english = format!("the subscription is not a JSON object of at most {most} bytes with an endpoint and the keys p256dh and auth as text");
    Message::new("webpush.kind.subscription", english)
        .public("most", most)
}

/// `p256dh` and `auth` are the names of two keys a browser gave a site to push to it, and stay as they are.
pub(crate) const fn kind_keys() -> Message<'static> {
    Message::plain("webpush.kind.keys", "the browser's p256dh or auth cannot be read")
}

/// A topic is a name for a message, so that a newer one of the same name takes its place.
pub(crate) fn kind_topic(most: impl Into<Whole>) -> Message<'static> {
    let most: Whole = most.into();
    let english = format!("a topic is 1 to {most} letters, digits, - and _");
    Message::new("webpush.kind.topic", english)
        .public("most", most)
}

/// A push service keeps a message for a browser that is not there.
pub(crate) fn kind_ttl(most: impl Into<Whole>) -> Message<'static> {
    let most: Whole = most.into();
    let english = format!("a push service keeps a message for at most {most} seconds");
    Message::new("webpush.kind.ttl", english)
        .public("most", most)
}

/// The payload is what a message says, and its padding what is added to hide how long that is.
pub(crate) fn kind_too_long(most: impl Into<Whole>) -> Message<'static> {
    let most: Whole = most.into();
    let english = format!("the payload and its padding are longer than the {most} bytes a push message holds");
    Message::new("webpush.kind.too_long", english)
        .public("most", most)
}

/// VAPID is the way a site says to a push service who it is, by a token it signs.
pub(crate) const fn kind_lifetime() -> Message<'static> {
    Message::plain("webpush.kind.lifetime", "a VAPID token is good for at least a second and at most 24 hours")
}

/// The payload is what a message says. To seal it is to encrypt it, so that the browser alone reads it.
pub(crate) const fn kind_sealing() -> Message<'static> {
    Message::plain("webpush.kind.sealing", "the payload could not be sealed for the browser")
}

/// VAPID is the way a site says to a push service who it is, by a token it signs.
pub(crate) const fn kind_signing() -> Message<'static> {
    Message::plain("webpush.kind.signing", "the VAPID token could not be signed with the key")
}

/// What is one of the messages under `kind`. The reason is a message of its own, which says why a key was refused.
pub(crate) fn because<'m>(what: &'m dyn Says, reason: &'m dyn Says) -> Message<'m> {
    let english = format!("{what}: {reason}");
    Message::new("webpush.because", english)
        .public("what", what.said())
        .public("reason", reason.said())
}

/// A push service sends a site's messages on to a browser.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unsent() -> Sentence<'static> {
    Sentence::plain("webpush.explained.unsent", "Nothing was sent to the push service.")
}

/// The endpoint is the address at a push service a message for one browser is sent to.
#[cfg(feature = "problem")]
pub(crate) const fn explained_endpoint_what() -> Sentence<'static> {
    Sentence::plain("webpush.explained.endpoint.what", "The subscription's endpoint is not a push service's URL.")
}

/// A subscription is what a browser gave a site to push to it, and the endpoint the address in it.
#[cfg(feature = "problem")]
pub(crate) const fn explained_endpoint_todo() -> Sentence<'static> {
    Sentence::plain("webpush.explained.endpoint.todo", "Drop the subscription, and ask the browser to subscribe again: a push service's endpoint is an https URL with a host and no login.")
}

/// The endpoint is the address at a push service a message for one browser is sent to.
#[cfg(feature = "problem")]
pub(crate) const fn explained_service_what() -> Sentence<'static> {
    Sentence::plain("webpush.explained.service.what", "The subscription's endpoint is not at a push service that is known.")
}

/// A subscription is what a browser gave a site to push to it. Google, Mozilla, Microsoft and Apple make browsers, and each runs a push service.
#[cfg(feature = "problem")]
pub(crate) const fn explained_service_todo() -> Sentence<'static> {
    Sentence::plain("webpush.explained.service.todo", "Drop the subscription: a browser subscribes through Google's, Mozilla's, Microsoft's or Apple's push service, and an endpoint elsewhere was not written by one.")
}

/// A subscription is what a browser gave a site to push to it.
#[cfg(feature = "problem")]
pub(crate) const fn explained_subscription_what() -> Sentence<'static> {
    Sentence::plain("webpush.explained.subscription.what", "The subscription is not one a browser writes.")
}

/// `PushSubscription.toJSON()` is what a page calls for the subscription of a browser. That and `p256dh` and `auth` stay as they are.
#[cfg(feature = "problem")]
pub(crate) const fn explained_subscription_todo() -> Sentence<'static> {
    Sentence::plain("webpush.explained.subscription.todo", "Store what the browser's PushSubscription.toJSON() wrote, whole: its endpoint and its keys p256dh and auth.")
}

/// A subscription is what a browser gave a site to push to it.
#[cfg(feature = "problem")]
pub(crate) const fn explained_keys_what() -> Sentence<'static> {
    Sentence::plain("webpush.explained.keys.what", "The subscription's keys cannot be read.")
}

/// A subscription is what a browser gave a site to push to it. `p256dh` and `auth` are names in it, and base64url a way to write bytes as text.
#[cfg(feature = "problem")]
pub(crate) const fn explained_keys_todo() -> Sentence<'static> {
    Sentence::plain("webpush.explained.keys.todo", "Drop the subscription, and ask the browser to subscribe again; store its keys p256dh and auth as it wrote them, in base64url.")
}

/// A topic is a name for a message, so that a newer one of the same name takes its place.
#[cfg(feature = "problem")]
pub(crate) const fn explained_topic_what() -> Sentence<'static> {
    Sentence::plain("webpush.explained.topic.what", "The topic is not one a push service takes.")
}

/// A topic is a name for a message, so that a newer one of the same name takes its place.
#[cfg(feature = "problem")]
pub(crate) const fn explained_topic_todo() -> Sentence<'static> {
    Sentence::plain("webpush.explained.topic.todo", "Name the topic with 1 to 32 letters, digits, - and _.")
}

/// A push service keeps a message for a browser that is not there.
#[cfg(feature = "problem")]
pub(crate) const fn explained_ttl_what() -> Sentence<'static> {
    Sentence::plain("webpush.explained.ttl.what", "The message is asked to be kept longer than a push service reads.")
}

/// TTL is the name of the header that says how long a message is kept, and stays as it is.
#[cfg(feature = "problem")]
pub(crate) const fn explained_ttl_todo() -> Sentence<'static> {
    Sentence::plain("webpush.explained.ttl.todo", "Ask for a TTL of at most 2147483648 seconds; a push service keeps a message for weeks at most whatever it is asked.")
}

/// A push is a message sent to a browser.
#[cfg(feature = "problem")]
pub(crate) const fn explained_too_long_what() -> Sentence<'static> {
    Sentence::plain("webpush.explained.too_long.what", "The message is too long for one push.")
}

/// Padding is what is added to a message to hide how long it is. A service worker is the part of a site a browser runs when a message arrives.
#[cfg(feature = "problem")]
pub(crate) const fn explained_too_long_todo() -> Sentence<'static> {
    Sentence::plain("webpush.explained.too_long.todo", "Send less in the message, or less padding, and have the service worker fetch the rest when it arrives.")
}

/// VAPID is the way a site says to a push service who it is, by a token it signs.
#[cfg(feature = "problem")]
pub(crate) const fn explained_lifetime_what() -> Sentence<'static> {
    Sentence::plain("webpush.explained.lifetime.what", "The VAPID token would not last as long as a push service allows.")
}

/// It is said of the tokens a site says to a push service by who it is.
#[cfg(feature = "problem")]
pub(crate) const fn explained_lifetime_todo() -> Sentence<'static> {
    Sentence::plain("webpush.explained.lifetime.todo", "Have each token last at least a second and at most 24 hours; 12 hours is usual.")
}

/// To seal a message is to encrypt it, so that the browser alone reads it.
#[cfg(feature = "problem")]
pub(crate) const fn explained_sealing_what() -> Sentence<'static> {
    Sentence::plain("webpush.explained.sealing.what", "The message could not be sealed for the browser.")
}

/// A subscription is what a browser gave a site to push to it, and a host the machine or the platform the program runs on.
#[cfg(feature = "problem")]
pub(crate) const fn explained_sealing_todo() -> Sentence<'static> {
    Sentence::plain("webpush.explained.sealing.todo", "Drop the subscription if its key is refused, and ask the browser to subscribe again; otherwise send from a host that has a source of random bytes.")
}

/// VAPID is the way a site says to a push service who it is, by a token it signs. The application server is the site's.
#[cfg(feature = "problem")]
pub(crate) const fn explained_signing_what() -> Sentence<'static> {
    Sentence::plain("webpush.explained.signing.what", "The VAPID token could not be signed with the application server's key.")
}

/// A key is a pair of a private and a public half, and Web Push the name of the standard.
#[cfg(feature = "problem")]
pub(crate) const fn explained_signing_todo() -> Sentence<'static> {
    Sentence::plain("webpush.explained.signing.todo", "Give the key with its own public half, as the Web Push library that made it wrote the pair.")
}
