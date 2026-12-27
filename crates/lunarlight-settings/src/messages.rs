//! What this crate says to a person, each message a function of its arguments.
//!
//! Written from `messages/en.toml` by `lunarlight-check messages --write`, and never by hand: a test
//! fails where the two differ.

use lunarlight_said::{Message, Says, Whole};
#[cfg(feature = "problem")]
use lunarlight_said::Sentence;

/// A setting is a value an application reads when it starts, by a name.
pub(crate) fn fault_missing(name: &str) -> Message<'_> {
    let english = format!("{name} is missing");
    Message::new("settings.fault.missing", english)
        .public("name", name)
}

/// A setting is a value an application reads when it starts, by a name. The second name is the one that was most likely meant.
pub(crate) fn fault_missing_near<'m>(name: &'m str, near: &'m str) -> Message<'m> {
    let english = format!("{name} is missing, though {near} is set");
    Message::new("settings.fault.missing_near", english)
        .public("name", name)
        .public("near", near)
}

/// A setting is a value an application reads when it starts, by a name. What it expects is one of the messages under `expects`, or one of the application's own.
pub(crate) fn fault_wrong<'m>(name: &'m str, expects: &'m dyn Says) -> Message<'m> {
    let english = format!("{name} is not {expects}");
    Message::new("settings.fault.wrong", english)
        .public("name", name)
        .public("expects", expects.said())
}

/// A setting is a value an application reads when it starts, by a name. The reason is a message of its own, which names the setting.
pub(crate) fn fault_unread(reason: &dyn Says) -> Message<'_> {
    let english = format!("{reason}");
    Message::new("settings.fault.unread", english)
        .public("reason", reason.said())
}

/// It ends a message that says a setting "is not" this.
pub(crate) const fn expects_secret() -> Message<'static> {
    Message::plain("settings.expects.secret", "a secret")
}

/// It ends a message that says a setting "is not" this.
pub(crate) const fn expects_text() -> Message<'static> {
    Message::plain("settings.expects.text", "a text")
}

/// It ends a message that says a setting "is not" this.
pub(crate) const fn expects_path() -> Message<'static> {
    Message::plain("settings.expects.path", "a path")
}

/// It ends a message that says a setting "is not" this. The two words are what is written.
pub(crate) const fn expects_truth() -> Message<'static> {
    Message::plain("settings.expects.truth", "true or false")
}

/// It ends a message that says a setting "is not" this.
pub(crate) fn expects_within(least: impl Into<Whole>, most: impl Into<Whole>) -> Message<'static> {
    let least: Whole = least.into();
    let most: Whole = most.into();
    let english = format!("a whole number from {least} to {most}");
    Message::new("settings.expects.within", english)
        .public("least", least)
        .public("most", most)
}

/// It ends a message that says a setting "is not" this.
pub(crate) const fn expects_positive() -> Message<'static> {
    Message::plain("settings.expects.positive", "a whole number that is not negative")
}

/// It ends a message that says a setting "is not" this.
pub(crate) const fn expects_ip() -> Message<'static> {
    Message::plain("settings.expects.ip", "an IP address")
}

/// It ends a message that says a setting "is not" this.
pub(crate) const fn expects_ipv4() -> Message<'static> {
    Message::plain("settings.expects.ipv4", "an IPv4 address")
}

/// It ends a message that says a setting "is not" this.
pub(crate) const fn expects_ipv6() -> Message<'static> {
    Message::plain("settings.expects.ipv6", "an IPv6 address")
}

/// It ends a message that says a setting "is not" this.
pub(crate) const fn expects_address() -> Message<'static> {
    Message::plain("settings.expects.address", "an address and a port, such as 127.0.0.1:8080")
}

/// A setting is a value an application reads when it starts, by a name.
pub(crate) fn unusable(count: impl Into<Whole>) -> Message<'static> {
    let count: Whole = count.into();
    let english = if count.get() == 1 {
        format!("{count} setting cannot be used")
    } else {
        format!("{count} settings cannot be used")
    };
    Message::new("settings.unusable", english)
        .public("count", count)
}

/// The first part says how many settings cannot be used, and the fault what is wrong with the first.
pub(crate) fn first<'m>(said: &'m dyn Says, fault: &'m dyn Says) -> Message<'m> {
    let english = format!("{said}: {fault}");
    Message::new("settings.first", english)
        .public("said", said.said())
        .public("fault", fault.said())
}

/// The first part says what is wrong with the settings before this one, and the fault what is wrong with it.
pub(crate) fn next<'m>(said: &'m dyn Says, fault: &'m dyn Says) -> Message<'m> {
    let english = format!("{said}; {fault}");
    Message::new("settings.next", english)
        .public("said", said.said())
        .public("fault", fault.said())
}

/// A setting is a value an application reads when it starts, by a name.
#[cfg(feature = "problem")]
pub(crate) const fn explained_what() -> Sentence<'static> {
    Sentence::plain("settings.explained.what", "The application's settings cannot be used.")
}

/// A setting is a value an application reads when it starts, by a name.
#[cfg(feature = "problem")]
pub(crate) const fn explained_means() -> Sentence<'static> {
    Sentence::plain("settings.explained.means", "It did not start, so nothing was done with the settings that are good.")
}

/// A setting is a value an application reads when it starts, by a name.
#[cfg(feature = "problem")]
pub(crate) const fn explained_todo() -> Sentence<'static> {
    Sentence::plain("settings.explained.todo", "Set each setting that is named as it says, and start the application again.")
}
