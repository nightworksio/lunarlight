//! What this crate says to a person, each message a function of its arguments.
//!
//! Written from `messages/en.toml` by `lunarlight-catalog`, and never by hand: a test fails
//! where the two differ.

use lunarlight_said::{Message, Says, Whole};
#[cfg(feature = "problem")]
use lunarlight_said::Sentence;

/// Lambda is Amazon's service that runs a function when it is asked for, and an invocation is one such run. The runtime API is where the program fetches each. `AWS_LAMBDA_RUNTIME_API` is the name of a variable.
pub(crate) const fn runtime_unset() -> Message<'static> {
    Message::plain("aws_lambda.runtime.unset", "AWS_LAMBDA_RUNTIME_API is not set, so this is not running as a Lambda function's runtime")
}

/// Lambda is Amazon's service that runs a function when it is asked for, and an invocation is one such run. The runtime API is where the program fetches each. `AWS_LAMBDA_RUNTIME_API` is the name of a variable.
pub(crate) const fn runtime_not_an_address() -> Message<'static> {
    Message::plain("aws_lambda.runtime.not_an_address", "AWS_LAMBDA_RUNTIME_API names no host and port")
}

/// Lambda is Amazon's service that runs a function when it is asked for, and an invocation is one such run. The runtime API is where the program fetches each. The deadline is when it has to be done.
pub(crate) const fn runtime_bad_deadline() -> Message<'static> {
    Message::plain("aws_lambda.runtime.bad_deadline", "the invocation's deadline is not a moment in milliseconds")
}

/// Lambda is Amazon's service that runs a function when it is asked for, and an invocation is one such run. The runtime API is where the program fetches each. The event is what it was asked with.
pub(crate) const fn runtime_too_large() -> Message<'static> {
    Message::plain("aws_lambda.runtime.too_large", "the invocation's event is longer than is read")
}

/// What is `runtime.too_large`. The number is the most bytes that are read.
pub(crate) fn runtime_most(what: &dyn Says, most: impl Into<Whole>) -> Message<'_> {
    let most: Whole = most.into();
    let english = if most.get() == 1 {
        format!("{what}, which is 1 byte")
    } else {
        format!("{what}, which is {most} bytes")
    };
    Message::new("aws_lambda.runtime.most", english)
        .public("what", what.said())
        .public("most", most)
}

/// Lambda is Amazon's service that runs a function when it is asked for, and an invocation is one such run. The runtime API is where the program fetches each. The reason is a message of its own.
pub(crate) fn stopped_unreachable(reason: &dyn Says) -> Message<'_> {
    let english = format!("the runtime API could not be reached: {reason}");
    Message::new("aws_lambda.stopped.unreachable", english)
        .public("reason", reason.said())
}

/// Lambda is Amazon's service that runs a function when it is asked for, and an invocation is one such run. The runtime API is where the program fetches each. The status is the number it answered with.
pub(crate) fn stopped_refused(status: impl Into<Whole>) -> Message<'static> {
    let status: Whole = status.into();
    let english = format!("the runtime API answered {status}");
    Message::new("aws_lambda.stopped.refused", english)
        .public("status", status)
}

/// Lambda is Amazon's service that runs a function when it is asked for, and an invocation is one such run. The runtime API is where the program fetches each.
pub(crate) const fn stopped_unidentified() -> Message<'static> {
    Message::plain("aws_lambda.stopped.unidentified", "the runtime API handed over an invocation without an id")
}

/// Lambda is Amazon's service that runs a function when it is asked for, and an invocation is one such run. The runtime API is where the program fetches each. `AWS_LAMBDA_RUNTIME_API` is the name of a variable.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unset_what() -> Sentence<'static> {
    Sentence::plain("aws_lambda.explained.unset.what", "AWS_LAMBDA_RUNTIME_API is not set, so this is not running as a Lambda function's runtime.")
}

/// Lambda is Amazon's service that runs a function when it is asked for, and an invocation is one such run. The runtime API is where the program fetches each. `AWS_LAMBDA_RUNTIME_API` is the name of a variable.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unset_todo() -> Sentence<'static> {
    Sentence::plain("aws_lambda.explained.unset.todo", "Run the program as a Lambda function's runtime, where Lambda sets AWS_LAMBDA_RUNTIME_API.")
}

/// Lambda is Amazon's service that runs a function when it is asked for, and an invocation is one such run. The runtime API is where the program fetches each. `AWS_LAMBDA_RUNTIME_API` is the name of a variable.
#[cfg(feature = "problem")]
pub(crate) const fn explained_address_what() -> Sentence<'static> {
    Sentence::plain("aws_lambda.explained.address.what", "AWS_LAMBDA_RUNTIME_API names no host and port.")
}

/// Lambda is Amazon's service that runs a function when it is asked for, and an invocation is one such run. The runtime API is where the program fetches each. `AWS_LAMBDA_RUNTIME_API` is the name of a variable.
#[cfg(feature = "problem")]
pub(crate) const fn explained_address_todo() -> Sentence<'static> {
    Sentence::plain("aws_lambda.explained.address.todo", "Run the program where Lambda sets AWS_LAMBDA_RUNTIME_API, which names a host and a port.")
}

/// Lambda is Amazon's service that runs a function when it is asked for, and an invocation is one such run. The runtime API is where the program fetches each.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unstarted() -> Sentence<'static> {
    Sentence::plain("aws_lambda.explained.unstarted", "The runtime did not start, and took no invocation.")
}

/// Lambda is Amazon's service that runs a function when it is asked for, and an invocation is one such run. The runtime API is where the program fetches each. The deadline is when it has to be done.
#[cfg(feature = "problem")]
pub(crate) const fn explained_deadline_what() -> Sentence<'static> {
    Sentence::plain("aws_lambda.explained.deadline.what", "The invocation's deadline is not a moment in milliseconds.")
}

/// Lambda is Amazon's service that runs a function when it is asked for, and an invocation is one such run. The runtime API is where the program fetches each. The deadline is when it has to be done.
#[cfg(feature = "problem")]
pub(crate) const fn explained_deadline_todo() -> Sentence<'static> {
    Sentence::plain("aws_lambda.explained.deadline.todo", "Report it to AWS: the runtime API wrote a deadline as it does not document one.")
}

/// Lambda is Amazon's service that runs a function when it is asked for, and an invocation is one such run. The runtime API is where the program fetches each. The event is what it was asked with.
#[cfg(feature = "problem")]
pub(crate) const fn explained_too_large_what() -> Sentence<'static> {
    Sentence::plain("aws_lambda.explained.too_large.what", "The invocation's event is longer than the runtime reads.")
}

/// Lambda is Amazon's service that runs a function when it is asked for, and an invocation is one such run. The runtime API is where the program fetches each. The event is what it was asked with.
#[cfg(feature = "problem")]
pub(crate) const fn explained_too_large_todo() -> Sentence<'static> {
    Sentence::plain("aws_lambda.explained.too_large.todo", "Invoke the function with a smaller event, or raise the most of an event the runtime reads.")
}

/// Lambda is Amazon's service that runs a function when it is asked for, and an invocation is one such run. The runtime API is where the program fetches each.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unanswered() -> Sentence<'static> {
    Sentence::plain("aws_lambda.explained.unanswered", "The invocation was not answered.")
}

/// Lambda is Amazon's service that runs a function when it is asked for, and an invocation is one such run. The runtime API is where the program fetches each.
#[cfg(feature = "problem")]
pub(crate) const fn explained_refused_what() -> Sentence<'static> {
    Sentence::plain("aws_lambda.explained.refused.what", "Lambda's runtime API refused the runtime.")
}

/// Lambda is Amazon's service that runs a function when it is asked for, and an invocation is one such run. The runtime API is where the program fetches each.
#[cfg(feature = "problem")]
pub(crate) const fn explained_refused_todo() -> Sentence<'static> {
    Sentence::plain("aws_lambda.explained.refused.todo", "Let the process end, as Lambda asks; if it recurs, read the function's logs.")
}

/// Lambda is Amazon's service that runs a function when it is asked for, and an invocation is one such run. The runtime API is where the program fetches each.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unidentified_what() -> Sentence<'static> {
    Sentence::plain("aws_lambda.explained.unidentified.what", "Lambda's runtime API handed over an invocation without an id.")
}

/// Lambda is Amazon's service that runs a function when it is asked for, and an invocation is one such run. The runtime API is where the program fetches each.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unidentified_todo() -> Sentence<'static> {
    Sentence::plain("aws_lambda.explained.unidentified.todo", "Let the process end, as Lambda asks; if it recurs, report it to AWS.")
}

/// Lambda is Amazon's service that runs a function when it is asked for, and an invocation is one such run. The runtime API is where the program fetches each.
#[cfg(feature = "problem")]
pub(crate) const fn explained_stopped() -> Sentence<'static> {
    Sentence::plain("aws_lambda.explained.stopped", "The runtime takes no more invocations, and Lambda starts a new process for the next one.")
}
