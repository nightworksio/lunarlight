//! What this crate says to a person, each message a function of its arguments.
//!
//! Written from `messages/en.toml` by `lunarlight-check messages --write`, and never by hand: a test
//! fails where the two differ.

use lunarlight_said::{Message, Says, Whole};
#[cfg(feature = "problem")]
use lunarlight_said::Sentence;

/// The API is the address of the translation service. HTTPS is the encrypted way to ask it.
pub(crate) const fn kind_bad_url() -> Message<'static> {
    Message::plain("translate.kind.bad_url", "the API is not the URL of a host over HTTPS, or over HTTP to a host allowed, on its own")
}

/// Google is a translation service, and stays as it is. A project and a location are the names it gives an account's work and where it runs.
pub(crate) const fn kind_bad_project() -> Message<'static> {
    Message::plain("translate.kind.bad_project", "the project or the location is not one Google names")
}

/// Azure is a translation service, and stays as it is. A region is where it runs.
pub(crate) const fn kind_bad_region() -> Message<'static> {
    Message::plain("translate.kind.bad_region", "the region is not one Azure names")
}

/// A glossary is a list of the words a service is to translate one way.
pub(crate) const fn kind_bad_glossary() -> Message<'static> {
    Message::plain("translate.kind.bad_glossary", "the glossary is not one the service takes")
}

/// A tag names a language, such as nl-BE.
pub(crate) const fn kind_bad_language() -> Message<'static> {
    Message::plain("translate.kind.bad_language", "the tag names no language")
}

/// The texts are those a service was asked to translate.
pub(crate) const fn kind_no_texts() -> Message<'static> {
    Message::plain("translate.kind.no_texts", "there is no text to translate")
}

/// It may be a formality the service cannot hold to, or a glossary it reads none of.
pub(crate) const fn kind_unsupported() -> Message<'static> {
    Message::plain("translate.kind.unsupported", "the service takes nothing of the kind asked for")
}

/// The texts are those a service was asked to translate in one request.
pub(crate) const fn kind_too_many() -> Message<'static> {
    Message::plain("translate.kind.too_many", "there are more texts than the service takes at once")
}

/// The texts are those a service was asked to translate in one request.
pub(crate) const fn kind_too_large() -> Message<'static> {
    Message::plain("translate.kind.too_large", "the texts are longer than the service takes at once")
}

/// The key is what says who asks the translation service.
pub(crate) const fn kind_unauthorized() -> Message<'static> {
    Message::plain("translate.kind.unauthorized", "the service refused the key")
}

/// A rate limit is how many requests a service takes in a while.
pub(crate) const fn kind_rate_limited() -> Message<'static> {
    Message::plain("translate.kind.rate_limited", "the service's rate limit was reached")
}

/// The account is the one the translation service charges.
pub(crate) const fn kind_quota() -> Message<'static> {
    Message::plain("translate.kind.quota", "the account has spent what it may")
}

/// The service is the one asked to translate.
pub(crate) const fn kind_overloaded() -> Message<'static> {
    Message::plain("translate.kind.overloaded", "the service cannot answer now")
}

/// The languages are the one a text is in and the one it is to be translated to.
pub(crate) const fn kind_unsupported_language() -> Message<'static> {
    Message::plain("translate.kind.unsupported_language", "the service does not translate between these languages")
}

/// What a request names may be a glossary.
pub(crate) const fn kind_not_found() -> Message<'static> {
    Message::plain("translate.kind.not_found", "what the request names is not there")
}

/// The service is the one asked to translate.
pub(crate) const fn kind_rejected() -> Message<'static> {
    Message::plain("translate.kind.rejected", "the service refused the request as it is written")
}

/// The service is the one asked to translate.
pub(crate) const fn kind_server_error() -> Message<'static> {
    Message::plain("translate.kind.server_error", "the service failed on its side")
}

/// The answer is the service's, read within a limit.
pub(crate) const fn kind_too_long() -> Message<'static> {
    Message::plain("translate.kind.too_long", "the service's answer is longer than is read")
}

/// The answer is the service's, which is JSON read within a limit of how deep it nests.
pub(crate) const fn kind_too_deep() -> Message<'static> {
    Message::plain("translate.kind.too_deep", "the service's answer nests deeper than is read")
}

/// The answer is the service's, which should be JSON as its API writes it.
pub(crate) const fn kind_malformed() -> Message<'static> {
    Message::plain("translate.kind.malformed", "the service's answer is not the JSON its API writes")
}

/// It is said where a service gave no answer, and a message of the client follows it.
pub(crate) const fn kind_unanswered() -> Message<'static> {
    Message::plain("translate.kind.unanswered", "nothing answered")
}

/// What is one of the messages under `kind`, with the status after it. The number is the place of the text it is about among those sent, counted from 0.
pub(crate) fn part_text(what: &dyn Says, index: impl Into<Whole>) -> Message<'_> {
    let index: Whole = index.into();
    let english = format!("{what}, text {index}");
    Message::new("translate.part.text", english)
        .public("what", what.said())
        .public("index", index)
}

/// What is one of the messages under `kind`, or one around it. The seconds are how long the service asked to be left alone.
pub(crate) fn part_wait(what: &dyn Says, seconds: impl Into<Whole>) -> Message<'_> {
    let seconds: Whole = seconds.into();
    let english = format!("{what}; wait {seconds}s");
    Message::new("translate.part.wait", english)
        .public("what", what.said())
        .public("seconds", seconds)
}

/// What is one of the messages under `kind`, or one around it. The words are what the service said of it, in its own language.
pub(crate) fn part_words<'m>(what: &'m dyn Says, words: &'m str) -> Message<'m> {
    let english = format!("{what}: {words}");
    Message::new("translate.part.words", english)
        .public("what", what.said())
        .private("words", words)
}

/// A part that is kept is one of a text that a service is told to leave as it is.
pub(crate) const fn lost_dropped() -> Message<'static> {
    Message::plain("translate.lost.dropped", "the service left out a part that is kept")
}

/// A part that is kept is one of a text that a service is told to leave as it is.
pub(crate) const fn lost_repeated() -> Message<'static> {
    Message::plain("translate.lost.repeated", "the service wrote a part that is kept more than once")
}

/// Markup is the tags a part that is kept is sent in, such as an HTML span the service is told not to translate.
pub(crate) const fn lost_markup() -> Message<'static> {
    Message::plain("translate.lost.markup", "the service wrote markup that was not sent")
}

/// A translation service is asked to translate texts.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unasked() -> Sentence<'static> {
    Sentence::plain("translate.explained.unasked", "Nothing was asked of the service.")
}

/// A translation service is asked to translate texts.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unused() -> Sentence<'static> {
    Sentence::plain("translate.explained.unused", "Nothing the service answered was used.")
}

/// The service is the one asked to translate. A language is asked for by its tag.
#[cfg(feature = "problem")]
pub(crate) const fn explained_written_what() -> Sentence<'static> {
    Sentence::plain("translate.explained.written.what", "The service, or the language asked for, is not written as the service reads it.")
}

/// Google and Azure are translation services, and stay as they are. A project, a location and a region are the names they give an account's work and where it runs.
#[cfg(feature = "problem")]
pub(crate) const fn explained_written_todo() -> Sentence<'static> {
    Sentence::plain("translate.explained.written.todo", "Name the API by its HTTPS URL, Google's project and location and Azure's region as each names them, and each language by a tag that names one.")
}

/// A glossary is a list of the words a service is to translate one way.
#[cfg(feature = "problem")]
pub(crate) const fn explained_glossary_what() -> Sentence<'static> {
    Sentence::plain("translate.explained.glossary.what", "The glossary is not one the service takes.")
}

/// A glossary is a list of terms. A dictionary holds the terms of one pair of languages.
#[cfg(feature = "problem")]
pub(crate) const fn explained_glossary_todo() -> Sentence<'static> {
    Sentence::plain("translate.explained.glossary.todo", "Name a glossary by its id, and give one to create a name, at least one dictionary of each pair of languages once, and terms without control characters or spaces at their ends.")
}

/// The texts are those a service is asked to translate.
#[cfg(feature = "problem")]
pub(crate) const fn explained_no_texts_what() -> Sentence<'static> {
    Sentence::plain("translate.explained.no_texts.what", "There is no text to translate.")
}

/// The texts are those a service is asked to translate.
#[cfg(feature = "problem")]
pub(crate) const fn explained_no_texts_todo() -> Sentence<'static> {
    Sentence::plain("translate.explained.no_texts.todo", "Give at least one text.")
}

/// It may be a formality the service cannot hold to, or a glossary it reads none of.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unsupported_what() -> Sentence<'static> {
    Sentence::plain("translate.explained.unsupported.what", "The service takes nothing of the kind asked for.")
}

/// A formality is how polite a translation is. A glossary is a list of the words a service is to translate one way.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unsupported_todo() -> Sentence<'static> {
    Sentence::plain("translate.explained.unsupported.todo", "Leave it out for this service, such as a formality it cannot hold to or a glossary it reads none of, or ask a service that takes it.")
}

/// The texts are those a service is asked to translate in one request.
#[cfg(feature = "problem")]
pub(crate) const fn explained_too_much_what() -> Sentence<'static> {
    Sentence::plain("translate.explained.too_much.what", "The texts are more, or longer, than the service takes in one request.")
}

/// A batch is the texts sent in one request. The bounds are how many texts and how long a service takes in one.
#[cfg(feature = "problem")]
pub(crate) const fn explained_too_much_todo() -> Sentence<'static> {
    Sentence::plain("translate.explained.too_much.todo", "Split them into batches as the service's bounds allow, and a text that is too long on its own into parts.")
}

/// The key is what says who asks the translation service.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unauthorized_what() -> Sentence<'static> {
    Sentence::plain("translate.explained.unauthorized.what", "The service refused the key.")
}

/// The key or the token is what says who asks the translation service.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unauthorized_todo() -> Sentence<'static> {
    Sentence::plain("translate.explained.unauthorized.todo", "Give a key or a token the service issued, with access to translation.")
}

/// The service is the one asked to translate.
#[cfg(feature = "problem")]
pub(crate) const fn explained_wait_what() -> Sentence<'static> {
    Sentence::plain("translate.explained.wait.what", "The service asks to be left alone for a while.")
}

/// It is the service that asked to be left alone.
#[cfg(feature = "problem")]
pub(crate) const fn explained_wait_todo() -> Sentence<'static> {
    Sentence::plain("translate.explained.wait.todo", "Wait as long as it asked, then ask again.")
}

/// The account is the one the translation service charges.
#[cfg(feature = "problem")]
pub(crate) const fn explained_quota_what() -> Sentence<'static> {
    Sentence::plain("translate.explained.quota.what", "The account has spent what it may.")
}

/// The account is the one the translation service charges, and its billing how it pays.
#[cfg(feature = "problem")]
pub(crate) const fn explained_quota_todo() -> Sentence<'static> {
    Sentence::plain("translate.explained.quota.todo", "Raise the account's limit, add credit or turn its billing on; waiting does not help.")
}

/// The languages are the one a text is in and the one it is to be translated to.
#[cfg(feature = "problem")]
pub(crate) const fn explained_language_what() -> Sentence<'static> {
    Sentence::plain("translate.explained.language.what", "The service does not translate between these languages.")
}

/// A language both are translated to and from is one in between, such as English.
#[cfg(feature = "problem")]
pub(crate) const fn explained_language_todo() -> Sentence<'static> {
    Sentence::plain("translate.explained.language.todo", "Ask another service, or translate through a language both are translated to and from.")
}

/// What a request names may be a glossary.
#[cfg(feature = "problem")]
pub(crate) const fn explained_not_found_what() -> Sentence<'static> {
    Sentence::plain("translate.explained.not_found.what", "What the request names is not there.")
}

/// A glossary is a list of the words a service is to translate one way.
#[cfg(feature = "problem")]
pub(crate) const fn explained_not_found_todo() -> Sentence<'static> {
    Sentence::plain("translate.explained.not_found.todo", "Name a glossary the service holds.")
}

/// The service is the one asked to translate.
#[cfg(feature = "problem")]
pub(crate) const fn explained_rejected_what() -> Sentence<'static> {
    Sentence::plain("translate.explained.rejected.what", "The service refused the request as it is written.")
}

/// What the service said follows, in its own words.
#[cfg(feature = "problem")]
pub(crate) const fn explained_rejected_todo() -> Sentence<'static> {
    Sentence::plain("translate.explained.rejected.todo", "Read what the service said and change the request.")
}

/// The service is the one asked to translate.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unanswered_what() -> Sentence<'static> {
    Sentence::plain("translate.explained.unanswered.what", "The service did not answer.")
}

/// The request is the one sent to the service.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unanswered_means() -> Sentence<'static> {
    Sentence::plain("translate.explained.unanswered.means", "The request may or may not have reached it.")
}

/// The service is the one asked to translate.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unanswered_todo() -> Sentence<'static> {
    Sentence::plain("translate.explained.unanswered.todo", "Check that the service can be reached from here, then try again.")
}

/// The answer is the service's.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unread_what() -> Sentence<'static> {
    Sentence::plain("translate.explained.unread.what", "The service's answer cannot be read.")
}

/// The service is the one asked to translate.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unread_todo() -> Sentence<'static> {
    Sentence::plain("translate.explained.unread.todo", "Try again later, and report the service if it answers the same.")
}

/// The parts that are kept are those of a text a service is told to leave as they were sent, such as a name or a placeholder.
#[cfg(feature = "problem")]
pub(crate) const fn explained_lost_what() -> Sentence<'static> {
    Sentence::plain("translate.explained.lost.what", "The service's translation does not hold the parts that are kept as they were sent.")
}

/// The other texts are those sent in the same request.
#[cfg(feature = "problem")]
pub(crate) const fn explained_lost_means() -> Sentence<'static> {
    Sentence::plain("translate.explained.lost.means", "The translation of this text was not used; the others of its request were.")
}

/// The parts that are kept are those of a text a service is told to leave as they were sent.
#[cfg(feature = "problem")]
pub(crate) const fn explained_lost_todo() -> Sentence<'static> {
    Sentence::plain("translate.explained.lost.todo", "Ask again, or send the text with fewer parts kept, and report the service if it answers the same.")
}
