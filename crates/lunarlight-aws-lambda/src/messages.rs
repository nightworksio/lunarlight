//! What this crate says to a person, each message a function of its arguments.
//!
//! Written from `messages/en.toml` by `lunarlight-check messages --write`, and never by hand: a test
//! fails where the two differ.

use lunarlight_said::{Message, Says, Whole};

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
