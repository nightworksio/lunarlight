//! What this crate says to a person, each message a function of its arguments.
//!
//! Written from `messages/en.toml` by `lunarlight-check messages --write`, and never by hand: a test
//! fails where the two differ.

use lunarlight_said::{Message, Says, Whole};
#[cfg(feature = "problem")]
use lunarlight_said::Sentence;

/// The API is the address of the provider of a model. HTTPS is the encrypted way to ask it.
pub(crate) const fn kind_bad_url() -> Message<'static> {
    Message::plain("llm.kind.bad_url", "the API is not the URL of a host over HTTPS, or over HTTP to a host allowed, on its own")
}

/// A provider is a company that runs language models, such as Anthropic or OpenAI. A model's id names one of them.
pub(crate) const fn kind_bad_model() -> Message<'static> {
    Message::plain("llm.kind.bad_model", "the model's id is not one a provider names a model by")
}

/// The schema is the shape an answer is to have. Its name is given to the provider. The marks in backticks stay as they are.
pub(crate) const fn kind_bad_name() -> Message<'static> {
    Message::plain("llm.kind.bad_name", "the schema's name is not 1 to 64 letters, digits, `_` and `-`")
}

/// The schema is the shape an answer is to have. A provider holds an answer to some of what a schema can say, and the subset is what all of them hold to.
pub(crate) const fn kind_bad_schema() -> Message<'static> {
    Message::plain("llm.kind.bad_schema", "the schema is outside the subset every provider holds an answer to")
}

/// The messages are the conversation sent to a model: the user's turns and the model's in between.
pub(crate) const fn kind_bad_messages() -> Message<'static> {
    Message::plain("llm.kind.bad_messages", "the messages do not take turns from the user's to the user's, each with something in it")
}

/// The most tokens is how long an answer may be. The temperature is how freely a model writes.
pub(crate) const fn kind_bad_setting() -> Message<'static> {
    Message::plain("llm.kind.bad_setting", "the most tokens or the temperature is out of its range")
}

/// The questions are those a model is asked about a text or an image.
pub(crate) const fn kind_bad_questions() -> Message<'static> {
    Message::plain("llm.kind.bad_questions", "the questions are not what the provider takes")
}

/// It may be a setting the provider takes none of, such as the temperature.
pub(crate) const fn kind_unsupported() -> Message<'static> {
    Message::plain("llm.kind.unsupported", "the provider takes nothing of the kind asked for")
}

/// The key is what says who asks the provider.
pub(crate) const fn kind_unauthorized() -> Message<'static> {
    Message::plain("llm.kind.unauthorized", "the provider refused the key")
}

/// A rate limit is how many requests a provider takes in a while.
pub(crate) const fn kind_rate_limited() -> Message<'static> {
    Message::plain("llm.kind.rate_limited", "the provider's rate limit was reached")
}

/// The account is the one the provider charges.
pub(crate) const fn kind_quota() -> Message<'static> {
    Message::plain("llm.kind.quota", "the account has spent what it may")
}

/// The provider is the company that runs the model.
pub(crate) const fn kind_overloaded() -> Message<'static> {
    Message::plain("llm.kind.overloaded", "the provider is overloaded")
}

/// The prompt is what the model is sent. A model takes a prompt of a length up to its context.
pub(crate) const fn kind_context_too_long() -> Message<'static> {
    Message::plain("llm.kind.context_too_long", "the prompt is longer than the model takes")
}

/// The provider is the company that runs the model.
pub(crate) const fn kind_rejected() -> Message<'static> {
    Message::plain("llm.kind.rejected", "the provider refused the request as it is written")
}

/// The provider is the company that runs the model.
pub(crate) const fn kind_server_error() -> Message<'static> {
    Message::plain("llm.kind.server_error", "the provider failed on its side")
}

/// The answer is the provider's, read within a limit.
pub(crate) const fn kind_too_long() -> Message<'static> {
    Message::plain("llm.kind.too_long", "the provider's answer is longer than is read")
}

/// The answer is the provider's, which is JSON read within a limit of how deep it nests.
pub(crate) const fn kind_too_deep() -> Message<'static> {
    Message::plain("llm.kind.too_deep", "the answer nests deeper than is read")
}

/// The answer is the provider's, which should be JSON as its API writes it.
pub(crate) const fn kind_malformed() -> Message<'static> {
    Message::plain("llm.kind.malformed", "the provider's answer is not the JSON its API writes")
}

/// The model is the language model that was asked.
pub(crate) const fn kind_refused() -> Message<'static> {
    Message::plain("llm.kind.refused", "the model declined to answer")
}

/// A token is a piece of a word, and the most tokens how long an answer may be.
pub(crate) const fn kind_cut_off() -> Message<'static> {
    Message::plain("llm.kind.cut_off", "the answer was cut off at its most tokens")
}

/// The model was asked for an answer in JSON.
pub(crate) const fn kind_not_json() -> Message<'static> {
    Message::plain("llm.kind.not_json", "what the model wrote is not one JSON value")
}

/// The schema is the shape the model's answer is to have.
pub(crate) const fn kind_off_schema() -> Message<'static> {
    Message::plain("llm.kind.off_schema", "what the model wrote does not meet the schema")
}

/// The model's answer is checked against the schema in a number of steps.
pub(crate) const fn kind_too_costly() -> Message<'static> {
    Message::plain("llm.kind.too_costly", "what the model wrote takes longer to check than is taken")
}

/// It is said where a provider gave no answer, and a message of the client follows it.
pub(crate) const fn kind_unanswered() -> Message<'static> {
    Message::plain("llm.kind.unanswered", "nothing answered")
}

/// What is one of the messages under `kind`, with the status after it. The place is a JSON Pointer, such as /priority, in the schema or in what the model wrote, and the keyword one of the schema, such as enum. Both stay as they are.
pub(crate) fn part_place<'m>(what: &'m dyn Says, at: &'m str, keyword: &'m str) -> Message<'m> {
    let english = format!("{what} at `{at}`, by `{keyword}`");
    Message::new("llm.part.place", english)
        .public("what", what.said())
        .private("at", at)
        .private("keyword", keyword)
}

/// What is one of the messages under `kind`, or one around it. The stop is the provider's word for why the model stopped, such as max_tokens, and stays as it is.
pub(crate) fn part_stop<'m>(what: &'m dyn Says, stop: &'m str) -> Message<'m> {
    let english = format!("{what}, stopping for `{stop}`");
    Message::new("llm.part.stop", english)
        .public("what", what.said())
        .private("stop", stop)
}

/// What is one of the messages under `kind`, or one around it. The seconds are how long the provider asked to be left alone.
pub(crate) fn part_wait(what: &dyn Says, seconds: impl Into<Whole>) -> Message<'_> {
    let seconds: Whole = seconds.into();
    let english = format!("{what}; wait {seconds}s");
    Message::new("llm.part.wait", english)
        .public("what", what.said())
        .public("seconds", seconds)
}

/// What is one of the messages under `kind`, or one around it. The words are what the provider or the model said, in its own language.
pub(crate) fn part_words<'m>(what: &'m dyn Says, words: &'m str) -> Message<'m> {
    let english = format!("{what}: {words}");
    Message::new("llm.part.words", english)
        .public("what", what.said())
        .private("words", words)
}

/// A provider is a company that runs language models.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unasked() -> Sentence<'static> {
    Sentence::plain("llm.explained.unasked", "Nothing was asked of the provider.")
}

/// The model is the language model that was asked.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unused() -> Sentence<'static> {
    Sentence::plain("llm.explained.unused", "Nothing the model answered was used.")
}

/// A token is a piece of a word, which a provider charges for.
#[cfg(feature = "problem")]
pub(crate) const fn explained_paid() -> Sentence<'static> {
    Sentence::plain("llm.explained.paid", "The provider counts the tokens of the answer all the same.")
}

/// A provider is a company that runs language models.
#[cfg(feature = "problem")]
pub(crate) const fn explained_written_what() -> Sentence<'static> {
    Sentence::plain("llm.explained.written.what", "The provider, the model or what was asked of it is not written as every provider reads it.")
}

/// The messages are the conversation sent to a model. The most tokens is how long an answer may be, and the temperature how freely a model writes.
#[cfg(feature = "problem")]
pub(crate) const fn explained_written_todo() -> Sentence<'static> {
    Sentence::plain("llm.explained.written.todo", "Name the API by its HTTPS URL and the model by its id, start and end the messages with the user's, taking turns, and keep the most tokens above none and the temperature from 0 to 2.")
}

/// The schema is the shape an answer is to have. A provider holds an answer to some of what a schema can say.
#[cfg(feature = "problem")]
pub(crate) const fn explained_schema_what() -> Sentence<'static> {
    Sentence::plain("llm.explained.schema.what", "The schema is outside the subset every provider holds an answer to.")
}

/// The words in backticks are those of JSON Schema, and stay as they are.
#[cfg(feature = "problem")]
pub(crate) const fn explained_schema_todo() -> Sentence<'static> {
    Sentence::plain("llm.explained.schema.todo", "Make every object list each property as required and set `additionalProperties` to `false`, use `anyOf` and `[\"type\", \"null\"]` for a choice, and move bounds and formats into a `description`.")
}

/// The questions are those a model is asked about a text or an image.
#[cfg(feature = "problem")]
pub(crate) const fn explained_questions_what() -> Sentence<'static> {
    Sentence::plain("llm.explained.questions.what", "The questions are not what the provider takes.")
}

/// A choice is a question with options, and a score one with levels. The state is what the questions are about.
#[cfg(feature = "problem")]
pub(crate) const fn explained_questions_todo() -> Sentence<'static> {
    Sentence::plain("llm.explained.questions.todo", "Ask at least one question, give each choice 1 to 255 options and each score 1 to 10 levels, nest the state no deeper than 64, and write each image's reference where the image belongs.")
}

/// It may be a setting the provider takes none of, such as the temperature.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unsupported_what() -> Sentence<'static> {
    Sentence::plain("llm.explained.unsupported.what", "The provider takes nothing of the kind asked for.")
}

/// The temperature is how freely a model writes. Anthropic is a provider, and stays as it is.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unsupported_todo() -> Sentence<'static> {
    Sentence::plain("llm.explained.unsupported.todo", "Leave it out for this provider, such as the temperature for Anthropic, or ask it the way it is asked.")
}

/// The key is what says who asks the provider.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unauthorized_what() -> Sentence<'static> {
    Sentence::plain("llm.explained.unauthorized.what", "The provider refused the key.")
}

/// The key is what says who asks the provider.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unauthorized_todo() -> Sentence<'static> {
    Sentence::plain("llm.explained.unauthorized.todo", "Give a key the provider issued for this API, with access to the model.")
}

/// A provider is a company that runs language models.
#[cfg(feature = "problem")]
pub(crate) const fn explained_wait_what() -> Sentence<'static> {
    Sentence::plain("llm.explained.wait.what", "The provider asks to be left alone for a while.")
}

/// It is the provider that asked to be left alone.
#[cfg(feature = "problem")]
pub(crate) const fn explained_wait_todo() -> Sentence<'static> {
    Sentence::plain("llm.explained.wait.todo", "Wait as long as it asked, then ask again.")
}

/// The account is the one the provider charges.
#[cfg(feature = "problem")]
pub(crate) const fn explained_quota_what() -> Sentence<'static> {
    Sentence::plain("llm.explained.quota.what", "The account has spent what it may.")
}

/// The account is the one the provider charges.
#[cfg(feature = "problem")]
pub(crate) const fn explained_quota_todo() -> Sentence<'static> {
    Sentence::plain("llm.explained.quota.todo", "Raise the account's limit or add credit; waiting does not help.")
}

/// The prompt is what the model is sent.
#[cfg(feature = "problem")]
pub(crate) const fn explained_context_what() -> Sentence<'static> {
    Sentence::plain("llm.explained.context.what", "The prompt is longer than the model takes.")
}

/// A model's context is how long a prompt it takes.
#[cfg(feature = "problem")]
pub(crate) const fn explained_context_todo() -> Sentence<'static> {
    Sentence::plain("llm.explained.context.todo", "Send less, or ask a model with a longer context.")
}

/// A provider is a company that runs language models.
#[cfg(feature = "problem")]
pub(crate) const fn explained_rejected_what() -> Sentence<'static> {
    Sentence::plain("llm.explained.rejected.what", "The provider refused the request as it is written.")
}

/// What the provider said follows, in its own words.
#[cfg(feature = "problem")]
pub(crate) const fn explained_rejected_todo() -> Sentence<'static> {
    Sentence::plain("llm.explained.rejected.todo", "Read what the provider said, such as a model it does not know, and change the request.")
}

/// The model is the language model that was asked.
#[cfg(feature = "problem")]
pub(crate) const fn explained_refused_what() -> Sentence<'static> {
    Sentence::plain("llm.explained.refused.what", "The model declined to answer.")
}

/// It is what the model was asked.
#[cfg(feature = "problem")]
pub(crate) const fn explained_refused_todo() -> Sentence<'static> {
    Sentence::plain("llm.explained.refused.todo", "Change what is asked; asking the same again is likely declined again.")
}

/// A token is a piece of a word, and the most tokens how long an answer may be.
#[cfg(feature = "problem")]
pub(crate) const fn explained_cut_off_what() -> Sentence<'static> {
    Sentence::plain("llm.explained.cut_off.what", "The answer was cut off at its most tokens.")
}

/// A token is a piece of a word.
#[cfg(feature = "problem")]
pub(crate) const fn explained_cut_off_todo() -> Sentence<'static> {
    Sentence::plain("llm.explained.cut_off.todo", "Ask again with more tokens, or for a shorter answer.")
}

/// The schema is the shape the model's answer is to have.
#[cfg(feature = "problem")]
pub(crate) const fn explained_off_schema_what() -> Sentence<'static> {
    Sentence::plain("llm.explained.off_schema.what", "The model wrote an answer that does not meet the schema.")
}

/// Some providers hold a model's answer to a schema strictly.
#[cfg(feature = "problem")]
pub(crate) const fn explained_off_schema_todo() -> Sentence<'static> {
    Sentence::plain("llm.explained.off_schema.todo", "Ask again, or ask a provider that holds the answer to the schema strictly.")
}

/// The model's answer is checked against the schema in a number of steps.
#[cfg(feature = "problem")]
pub(crate) const fn explained_too_costly_what() -> Sentence<'static> {
    Sentence::plain("llm.explained.too_costly.what", "The model wrote an answer that takes longer to check against the schema than is taken.")
}

/// The check is of the answer against the schema. A union is a choice of shapes, such as anyOf.
#[cfg(feature = "problem")]
pub(crate) const fn explained_too_costly_todo() -> Sentence<'static> {
    Sentence::plain("llm.explained.too_costly.todo", "Give the check more steps, or give the schema fewer unions to try each value against.")
}

/// A provider is a company that runs language models.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unanswered_what() -> Sentence<'static> {
    Sentence::plain("llm.explained.unanswered.what", "The provider did not answer.")
}

/// The request is the one sent to the provider.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unanswered_means() -> Sentence<'static> {
    Sentence::plain("llm.explained.unanswered.means", "The request may or may not have reached it.")
}

/// A provider is a company that runs language models.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unanswered_todo() -> Sentence<'static> {
    Sentence::plain("llm.explained.unanswered.todo", "Check that the provider can be reached from here, then try again.")
}

/// The answer is the provider's.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unread_what() -> Sentence<'static> {
    Sentence::plain("llm.explained.unread.what", "The provider's answer cannot be read.")
}

/// A provider is a company that runs language models.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unread_todo() -> Sentence<'static> {
    Sentence::plain("llm.explained.unread.todo", "Try again later, and report the provider if it answers the same.")
}
