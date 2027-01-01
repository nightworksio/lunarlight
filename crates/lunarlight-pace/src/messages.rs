//! What this crate says to a person, each message a function of its arguments.
//!
//! Written from `messages/en.toml` by `lunarlight-catalog`, and never by hand: a test fails
//! where the two differ.

use lunarlight_said::{Message, Says, Sentence, Whole};

/// A run is a piece of work of a program that sends many requests. Its budget is how many it may send.
pub(crate) fn budget_requests(most: impl Into<Whole>) -> Sentence<'static> {
    let most: Whole = most.into();
    let english = if most.get() == 1 {
        String::from("the budget of 1 request is spent")
    } else {
        format!("the budget of {most} requests is spent")
    };
    Sentence::new("pace.budget.requests", english)
        .public("most", most)
}

/// A run is a piece of work of a program that sends many requests. Its budget is how many bytes of answers it may read.
pub(crate) fn budget_bytes(most: impl Into<Whole>) -> Sentence<'static> {
    let most: Whole = most.into();
    let english = if most.get() == 1 {
        String::from("the budget of 1 byte is spent")
    } else {
        format!("the budget of {most} bytes is spent")
    };
    Sentence::new("pace.budget.bytes", english)
        .public("most", most)
}

/// An allowance is what a run may spend, such as 1000 tokens. Each unit is a word of the application for what is counted, such as token or tokens, as its number asks for.
pub(crate) fn allowance_overdrawn<'m>(most: impl Into<Whole>, most_unit: &'m str, asked: impl Into<Whole>, asked_unit: &'m str, left: impl Into<Whole>) -> Sentence<'m> {
    let most: Whole = most.into();
    let asked: Whole = asked.into();
    let left: Whole = left.into();
    let english = if left.get() == 1 {
        format!("the allowance of {most} {most_unit} cannot pay for {asked} more {asked_unit}: 1 is left")
    } else {
        format!("the allowance of {most} {most_unit} cannot pay for {asked} more {asked_unit}: {left} are left")
    };
    Sentence::new("pace.allowance.overdrawn", english)
        .public("most", most)
        .public("most_unit", most_unit)
        .public("asked", asked)
        .public("asked_unit", asked_unit)
        .public("left", left)
}

/// A breaker stops requests to a service that failed too often, and lets one through after a pause to try it. Until is a moment, such as 2026-01-02T15:04:06Z.
pub(crate) fn breaker_open(until: &str) -> Message<'_> {
    let english = format!("the breaker is open until {until}");
    Message::new("pace.breaker.open", english)
        .public("until", until)
}

/// A breaker stops requests to a service that failed too often, and lets one through after a pause to try it. It is half-open while that one is out. Until is a moment, such as 2026-01-02T15:04:06Z.
pub(crate) fn breaker_trying(until: &str) -> Message<'_> {
    let english = format!("the breaker is half-open, and another request is its trial until {until}");
    Message::new("pace.breaker.trying", english)
        .public("until", until)
}

/// A breaker stops requests to a service that failed too often, and lets one through after a pause to try it. Its state is kept in a store, and the reason is what the store said.
pub(crate) fn breaker_unkept(reason: &dyn Says) -> Message<'_> {
    let english = format!("the breaker's state could not be kept: {reason}");
    Message::new("pace.breaker.unkept", english)
        .public("reason", reason.said())
}

/// A breaker stops requests to a service that failed too often, and lets one through after a pause to try it. Its state is kept in a store, and the reason is what the store said, in English.
pub(crate) fn breaker_store(reason: &str) -> Message<'_> {
    let english = String::from(reason);
    Message::new("pace.breaker.store", english)
        .private("reason", reason)
}

/// The work is one a program tries again where it fails. The reason is what the application or a service said, in English.
pub(crate) fn work_failed(reason: &str) -> Message<'_> {
    let english = String::from(reason);
    Message::new("pace.work.failed", english)
        .private("reason", reason)
}

/// The work is one a program tries again where it fails. The first number is that of the try and the second how many there are at most. The reason is what the application or a service said, in English.
pub(crate) fn work_spent(attempt: impl Into<Whole>, most: impl Into<Whole>, reason: &str) -> Message<'_> {
    let attempt: Whole = attempt.into();
    let most: Whole = most.into();
    let english = format!("its last try, {attempt} of {most}, failed: {reason}");
    Message::new("pace.work.spent", english)
        .public("attempt", attempt)
        .public("most", most)
        .private("reason", reason)
}

/// The work is one a program tries again where it fails. The numbers are seconds. The reason is what the application or a service said, in English.
pub(crate) fn work_too_long(after: impl Into<Whole>, longest: impl Into<Whole>, reason: &str) -> Message<'_> {
    let after: Whole = after.into();
    let longest: Whole = longest.into();
    let english = format!("it asked to wait {after}s, longer than the {longest}s it may wait: {reason}");
    Message::new("pace.work.too_long", english)
        .public("after", after)
        .public("longest", longest)
        .private("reason", reason)
}

/// The work is one a program tries again where it fails. The numbers are milliseconds. The reason is what the application or a service said, in English.
pub(crate) fn work_too_long_millis(after: impl Into<Whole>, longest: impl Into<Whole>, reason: &str) -> Message<'_> {
    let after: Whole = after.into();
    let longest: Whole = longest.into();
    let english = format!("it asked to wait {after}ms, longer than the {longest}ms it may wait: {reason}");
    Message::new("pace.work.too_long_millis", english)
        .public("after", after)
        .public("longest", longest)
        .private("reason", reason)
}

/// A run is a piece of work of a program that sends many requests. The reason is one of the messages under `budget`.
#[cfg(feature = "problem")]
pub(crate) fn explained_budget_what<'m>(reason: &'m Sentence<'m>) -> Sentence<'m> {
    let english = format!("The request was not sent: {reason}.");
    Sentence::new("pace.explained.budget.what", english)
        .public("reason", reason)
}

/// A run is a piece of work of a program that sends many requests.
#[cfg(feature = "problem")]
pub(crate) const fn explained_budget_means() -> Sentence<'static> {
    Sentence::plain("pace.explained.budget.means", "Nothing was sent, so nothing was changed there, and no request of this run will be.")
}

/// A run is a piece of work of a program that sends many requests. Its budget is how many it may send.
#[cfg(feature = "problem")]
pub(crate) const fn explained_budget_requests_todo() -> Sentence<'static> {
    Sentence::plain("pace.explained.budget.requests.todo", "Find out what asked for so many, and raise the budget if the run needs them.")
}

/// A run is a piece of work of a program that sends many requests. Its budget is how many bytes of answers it may read.
#[cfg(feature = "problem")]
pub(crate) const fn explained_budget_bytes_todo() -> Sentence<'static> {
    Sentence::plain("pace.explained.budget.bytes.todo", "Find out what read so much, and raise the budget if the run needs it.")
}

/// The reason is the message `allowance.overdrawn`.
#[cfg(feature = "problem")]
pub(crate) fn explained_allowance_what<'m>(reason: &'m Sentence<'m>) -> Sentence<'m> {
    let english = format!("The work was not started: {reason}.");
    Sentence::new("pace.explained.allowance.what", english)
        .public("reason", reason)
}

/// A run is a piece of work of a program that sends many requests.
#[cfg(feature = "problem")]
pub(crate) const fn explained_allowance_means() -> Sentence<'static> {
    Sentence::plain("pace.explained.allowance.means", "Nothing was spent on it, and what the run spent before stays spent.")
}

/// An allowance is what a run may spend, such as 1000 tokens.
#[cfg(feature = "problem")]
pub(crate) const fn explained_allowance_todo() -> Sentence<'static> {
    Sentence::plain("pace.explained.allowance.todo", "Find out what spent so much, and raise the allowance if the run needs it.")
}

/// A breaker stops requests to a service that failed too often, and lets one through after a pause to try it.
#[cfg(feature = "problem")]
pub(crate) const fn explained_open_what() -> Sentence<'static> {
    Sentence::plain("pace.explained.open.what", "The request was not sent: the service failed too often, and is not asked for a while.")
}

/// A breaker stops requests to a service that failed too often, and lets one through after a pause to try it.
#[cfg(feature = "problem")]
pub(crate) const fn explained_open_todo() -> Sentence<'static> {
    Sentence::plain("pace.explained.open.todo", "Wait until the pause is over; a request then is let through to try the service.")
}

/// A breaker stops requests to a service that failed too often, and lets one through after a pause to try it.
#[cfg(feature = "problem")]
pub(crate) const fn explained_trying_what() -> Sentence<'static> {
    Sentence::plain("pace.explained.trying.what", "The request was not sent: another request is trying whether the service is back.")
}

/// A breaker stops requests to a service that failed too often, and lets one through after a pause to try it.
#[cfg(feature = "problem")]
pub(crate) const fn explained_trying_todo() -> Sentence<'static> {
    Sentence::plain("pace.explained.trying.todo", "Wait for that request's answer, and ask again.")
}

/// A breaker stops requests to a service that failed too often, and lets one through after a pause to try it.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unkept_what() -> Sentence<'static> {
    Sentence::plain("pace.explained.unkept.what", "The request was not sent: the breaker's state could not be read or written.")
}

/// A breaker stops requests to a service that failed too often, and lets one through after a pause to try it. Its state is kept in a store.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unkept_todo() -> Sentence<'static> {
    Sentence::plain("pace.explained.unkept.todo", "Check the store the breaker is kept in: until it answers, no request goes through it.")
}

/// It is said of a request that was not sent to a service.
#[cfg(feature = "problem")]
pub(crate) const fn explained_breaker_means() -> Sentence<'static> {
    Sentence::plain("pace.explained.breaker.means", "Nothing was sent, so nothing was changed there.")
}

/// A breaker stops requests to a service that failed too often, and lets one through after a pause to try it. Its state is kept in a store.
#[cfg(feature = "problem")]
pub(crate) const fn explained_store_what() -> Sentence<'static> {
    Sentence::plain("pace.explained.store.what", "The store the breaker is kept in did not answer.")
}

/// A breaker stops requests to a service that failed too often, and lets one through after a pause to try it.
#[cfg(feature = "problem")]
pub(crate) const fn explained_store_means() -> Sentence<'static> {
    Sentence::plain("pace.explained.store.means", "Whether the service may be asked is not known, so no request goes through the breaker.")
}

/// A breaker stops requests to a service that failed too often, and lets one through after a pause to try it. Its state is kept in a store.
#[cfg(feature = "problem")]
pub(crate) const fn explained_store_todo() -> Sentence<'static> {
    Sentence::plain("pace.explained.store.todo", "Check the store the breaker is kept in.")
}

/// The work is one a program tries again where it fails.
#[cfg(feature = "problem")]
pub(crate) const fn explained_work_what() -> Sentence<'static> {
    Sentence::plain("pace.explained.work.what", "A piece of work was not done.")
}

/// The work is one a program tries again where it fails.
#[cfg(feature = "problem")]
pub(crate) const fn explained_work_again() -> Sentence<'static> {
    Sentence::plain("pace.explained.work.again", "It is tried again after its wait, and given up after its last try.")
}

/// The work is one a program tries again where it fails.
#[cfg(feature = "problem")]
pub(crate) const fn explained_work_never() -> Sentence<'static> {
    Sentence::plain("pace.explained.work.never", "It is given up at once, as trying again would only fail again.")
}

/// The detail is a sentence that is shown beside this one.
#[cfg(feature = "problem")]
pub(crate) const fn explained_work_todo() -> Sentence<'static> {
    Sentence::plain("pace.explained.work.todo", "Read why in the detail, and mend what the work needs.")
}
