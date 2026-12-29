//! What this crate says to a person, each message a function of its arguments.
//!
//! Written from `messages/en.toml` by `lunarlight-check messages --write`, and never by hand: a test
//! fails where the two differ.

use lunarlight_said::{Message, Says, Whole};
#[cfg(feature = "problem")]
use lunarlight_said::Sentence;

/// The API is the address of the registry that is asked. HTTPS is the encrypted way to ask it.
pub(crate) const fn kind_bad_url() -> Message<'static> {
    Message::plain("registry.kind.bad_url", "the API is not the URL of a host over HTTPS, on its own")
}

/// The package is one published at the registry.
pub(crate) const fn kind_bad_name() -> Message<'static> {
    Message::plain("registry.kind.bad_name", "the package's name is not written as its registry names one")
}

/// A namespace is one that holds packages at a registry: an npm scope, a Packagist vendor or a Docker Hub namespace.
pub(crate) const fn kind_bad_namespace() -> Message<'static> {
    Message::plain("registry.kind.bad_namespace", "the namespace is not written as its registry names one")
}

/// It may be to list a namespace, to read development versions, or to take a credential.
pub(crate) const fn kind_unsupported() -> Message<'static> {
    Message::plain("registry.kind.unsupported", "the registry cannot do what was asked of it")
}

/// crates.io is a registry, and stays as it is. A request says who sends it by its User-Agent header.
pub(crate) const fn kind_no_agent() -> Message<'static> {
    Message::plain("registry.kind.no_agent", "crates.io refuses a request that does not say who sends it")
}

/// The answer is the registry's, which should be JSON or HTML.
pub(crate) const fn kind_malformed() -> Message<'static> {
    Message::plain("registry.kind.malformed", "the registry's answer is not what it should be")
}

/// The answer is the registry's, read within a limit.
pub(crate) const fn kind_too_long() -> Message<'static> {
    Message::plain("registry.kind.too_long", "the registry's answer is longer than is read")
}

/// A registry lists the versions of a package, or the packages of a namespace, and no more than a limit of them are read.
pub(crate) const fn kind_too_many() -> Message<'static> {
    Message::plain("registry.kind.too_many", "the registry lists more than is read")
}

/// The index is a Python package index, such as PyPI. Its format is a version of its API, or a media type.
pub(crate) const fn kind_unknown_format() -> Message<'static> {
    Message::plain("registry.kind.unknown_format", "the index answers in a format that is not read")
}

/// The listing is the registry's list of the packages of a namespace.
pub(crate) const fn kind_outside() -> Message<'static> {
    Message::plain("registry.kind.outside", "the listing names a package outside the namespace")
}

/// Docker Hub is a registry, and stays as it is. It is asked for a token of its own in return for the account's.
pub(crate) const fn kind_no_token() -> Message<'static> {
    Message::plain("registry.kind.no_token", "Docker Hub answered no token for the account's")
}

/// A credential is what says who asks, such as a token.
pub(crate) const fn kind_unauthorized() -> Message<'static> {
    Message::plain("registry.kind.unauthorized", "the registry asks for a credential that was not given or was refused")
}

/// A credential is what says who asks, such as a token.
pub(crate) const fn kind_forbidden() -> Message<'static> {
    Message::plain("registry.kind.forbidden", "the credential may not read what was asked")
}

/// A rate limit is how many requests a registry takes in a while.
pub(crate) const fn kind_rate_limited() -> Message<'static> {
    Message::plain("registry.kind.rate_limited", "the registry's rate limit was reached")
}

/// A status is the number a registry answers a request with.
pub(crate) const fn kind_answered() -> Message<'static> {
    Message::plain("registry.kind.answered", "the registry answered with a status that is no answer to what was asked")
}

/// It is said where a registry gave no answer, and a message of the client follows it.
pub(crate) const fn kind_unanswered() -> Message<'static> {
    Message::plain("registry.kind.unanswered", "nothing answered")
}

/// What is one of the messages under `kind`, with the status after it. The seconds are how long until the registry's rate limit resets.
pub(crate) fn part_resets(what: &dyn Says, seconds: impl Into<Whole>) -> Message<'_> {
    let seconds: Whole = seconds.into();
    let english = format!("{what}; it resets in {seconds}s");
    Message::new("registry.part.resets", english)
        .public("what", what.said())
        .public("seconds", seconds)
}

/// What is the message `kind.outside`. The name is that of the package the registry's listing gave, as it gave it.
pub(crate) fn part_named<'m>(what: &'m dyn Says, name: &'m str) -> Message<'m> {
    let english = format!("{what}: {name}");
    Message::new("registry.part.named", english)
        .public("what", what.said())
        .private("name", name)
}

/// What is one of the messages under `kind`, or one around it. The words are what the registry said of it, in its own language.
pub(crate) fn part_words<'m>(what: &'m dyn Says, words: &'m str) -> Message<'m> {
    let english = format!("{what}: {words}");
    Message::new("registry.part.words", english)
        .public("what", what.said())
        .private("words", words)
}

/// A registry is where packages are published.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unasked() -> Sentence<'static> {
    Sentence::plain("registry.explained.unasked", "Nothing was asked of the registry.")
}

/// A registry is where packages are published.
#[cfg(feature = "problem")]
pub(crate) const fn explained_refused() -> Sentence<'static> {
    Sentence::plain("registry.explained.refused", "Nothing the registry answered was used.")
}

/// A registry is where packages are published, and a namespace holds packages there.
#[cfg(feature = "problem")]
pub(crate) const fn explained_written_what() -> Sentence<'static> {
    Sentence::plain("registry.explained.written.what", "The registry, the package or the namespace is not written as the registry reads it.")
}

/// The API is the address of the registry. `vendor/name` and `@scope` are examples, and stay as they are, as do Packagist and npm.
#[cfg(feature = "problem")]
pub(crate) const fn explained_written_todo() -> Sentence<'static> {
    Sentence::plain("registry.explained.written.todo", "Name the API by its HTTPS URL, and the package or the namespace as the registry writes it, such as `vendor/name` on Packagist or `@scope` on npm.")
}

/// A registry is where packages are published.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unsupported_what() -> Sentence<'static> {
    Sentence::plain("registry.explained.unsupported.what", "The registry cannot do what was asked of it.")
}

/// A token says who asks. Packagist is a registry, and stays as it is.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unsupported_todo() -> Sentence<'static> {
    Sentence::plain("registry.explained.unsupported.todo", "Ask it another way it takes: a token where it takes one and with the account where it wants one, a namespace where it lists one, and development versions of Packagist alone.")
}

/// crates.io is a registry, and stays as it is.
#[cfg(feature = "problem")]
pub(crate) const fn explained_no_agent_what() -> Sentence<'static> {
    Sentence::plain("registry.explained.no_agent.what", "crates.io refuses a request that does not say who sends it.")
}

/// `my-bot (help@my-bot.example)` is an example of who sends a request, and stays as it is.
#[cfg(feature = "problem")]
pub(crate) const fn explained_no_agent_todo() -> Sentence<'static> {
    Sentence::plain("registry.explained.no_agent.todo", "Name the program and how to reach whoever runs it, such as `my-bot (help@my-bot.example)`.")
}

/// A credential is what says who asks, such as a token.
#[cfg(feature = "problem")]
pub(crate) const fn explained_credential_what() -> Sentence<'static> {
    Sentence::plain("registry.explained.credential.what", "The registry refuses the credential, or what it may read.")
}

/// A token says who asks. Some registries want the account it is of beside it.
#[cfg(feature = "problem")]
pub(crate) const fn explained_credential_todo() -> Sentence<'static> {
    Sentence::plain("registry.explained.credential.todo", "Give a token, and its account where the registry wants one, that may read the package.")
}

/// A rate limit is how many requests a registry takes in a while.
#[cfg(feature = "problem")]
pub(crate) const fn explained_rate_limited_what() -> Sentence<'static> {
    Sentence::plain("registry.explained.rate_limited.what", "The registry's rate limit was reached.")
}

/// It is the registry's rate limit.
#[cfg(feature = "problem")]
pub(crate) const fn explained_rate_limited_todo() -> Sentence<'static> {
    Sentence::plain("registry.explained.rate_limited.todo", "Wait until it resets, then ask again.")
}

/// A registry's answer is read within limits.
#[cfg(feature = "problem")]
pub(crate) const fn explained_too_much_what() -> Sentence<'static> {
    Sentence::plain("registry.explained.too_much.what", "The registry answered more than is read.")
}

/// The limits are those an answer is read within.
#[cfg(feature = "problem")]
pub(crate) const fn explained_too_much_todo() -> Sentence<'static> {
    Sentence::plain("registry.explained.too_much.todo", "Raise the limits, if a package or a namespace that large is expected.")
}

/// A registry is where packages are published.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unanswered_what() -> Sentence<'static> {
    Sentence::plain("registry.explained.unanswered.what", "The registry did not answer.")
}

/// The request is the one sent to the registry.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unanswered_means() -> Sentence<'static> {
    Sentence::plain("registry.explained.unanswered.means", "The request may or may not have reached it.")
}

/// A registry is where packages are published.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unanswered_todo() -> Sentence<'static> {
    Sentence::plain("registry.explained.unanswered.todo", "Check that the registry can be reached from here, then try again.")
}

/// The answer is the registry's.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unread_what() -> Sentence<'static> {
    Sentence::plain("registry.explained.unread.what", "The registry's answer cannot be read.")
}

/// The API is the address of the registry that is asked.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unread_todo() -> Sentence<'static> {
    Sentence::plain("registry.explained.unread.todo", "Check that the API is the registry's, then try again later.")
}
