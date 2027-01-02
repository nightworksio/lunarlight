//! What this crate says to a person, each message a function of its arguments.
//!
//! Written from `messages/en.toml` by `lunarlight-catalog`, and never by hand: a test fails
//! where the two differ.

use lunarlight_said::{Message, Says, Whole};
#[cfg(feature = "problem")]
use lunarlight_said::Sentence;

/// A workflow is a piece of work in steps, and an instance one time it is done.
pub(crate) fn doubled(name: &str) -> Message<'_> {
    let english = format!("the application has a workflow `{name}` already");
    Message::new("workflow.doubled", english)
        .public("name", name)
}

/// A workflow is a piece of work in steps, and an instance one time it is done. The reason is in English.
pub(crate) fn unfit(reason: &str) -> Message<'_> {
    let english = format!("the instance's input cannot be written: {reason}");
    Message::new("workflow.unfit", english)
        .private("reason", reason)
}

/// A workflow is a piece of work in steps, and an instance one time it is done. The reason is in English.
pub(crate) fn unreached(reason: &str) -> Message<'_> {
    let english = format!("the instances could not be reached: {reason}");
    Message::new("workflow.unreached", english)
        .private("reason", reason)
}

/// A workflow is a piece of work in steps, and an instance one time it is done. It stands before what is wrong with the name.
pub(crate) const fn named_workflow() -> Message<'static> {
    Message::plain("workflow.named.workflow", "a workflow's name")
}

/// A workflow is a piece of work in steps, and an instance one time it is done. It stands before what is wrong with the name. An id is a text by which one is known.
pub(crate) const fn named_instance() -> Message<'static> {
    Message::plain("workflow.named.instance", "an instance's id")
}

/// A workflow is a piece of work in steps, and an instance one time it is done. It stands before what is wrong with the name.
pub(crate) const fn named_step() -> Message<'static> {
    Message::plain("workflow.named.step", "a step's name")
}

/// The name is one of the messages under `named`.
pub(crate) fn misnamed_empty(name: &dyn Says) -> Message<'_> {
    let english = format!("{name} is empty");
    Message::new("workflow.misnamed.empty", english)
        .public("name", name.said())
}

/// The name is one of the messages under `named`.
pub(crate) fn misnamed_too_long(name: &dyn Says, most: impl Into<Whole>) -> Message<'_> {
    let most: Whole = most.into();
    let english = format!("{name} is longer than {most} bytes");
    Message::new("workflow.misnamed.too_long", english)
        .public("name", name.said())
        .public("most", most)
}

/// The name is one of the messages under `named`. The byte is a place in it, counted from 0.
pub(crate) fn misnamed_character(name: &dyn Says, at: impl Into<Whole>) -> Message<'_> {
    let at: Whole = at.into();
    let english = format!("{name} holds a byte it may not at {at}");
    Message::new("workflow.misnamed.character", english)
        .public("name", name.said())
        .public("at", at)
}

/// A workflow is a piece of work in steps, and an instance one time it is done. The reason is in English. A run is one go at an instance, which a later run may take further.
pub(crate) fn stopped_failed(reason: &str) -> Message<'_> {
    let english = format!("the run stopped, failed: {reason}");
    Message::new("workflow.stopped.failed", english)
        .private("reason", reason)
}

/// A workflow is a piece of work in steps, and an instance one time it is done. The reason is in English. A run is one go at an instance, which a later run may take further. The reason is the message `reason.asleep`.
pub(crate) fn stopped_asleep(reason: &dyn Says) -> Message<'_> {
    let english = format!("the run stopped, asleep: {reason}");
    Message::new("workflow.stopped.asleep", english)
        .public("reason", reason.said())
}

/// A workflow is a piece of work in steps, and an instance one time it is done. The reason is in English. A run is one go at an instance, which a later run may take further. The reason is the message `reason.lost`.
pub(crate) fn stopped_lost(reason: &dyn Says) -> Message<'_> {
    let english = format!("the run stopped, lost: {reason}");
    Message::new("workflow.stopped.lost", english)
        .public("reason", reason.said())
}

/// A workflow is a piece of work in steps, and an instance one time it is done. The reason is in English. A run is one go at an instance, which a later run may take further.
pub(crate) fn stopped_unreached(reason: &str) -> Message<'_> {
    let english = format!("the run stopped, unreached: {reason}");
    Message::new("workflow.stopped.unreached", english)
        .private("reason", reason)
}

/// A workflow is a piece of work in steps, and an instance one time it is done. The reason is in English. A run is one go at an instance, which a later run may take further.
pub(crate) fn stopped_unreadable(reason: &str) -> Message<'_> {
    let english = format!("the run stopped, unreadable: {reason}");
    Message::new("workflow.stopped.unreadable", english)
        .private("reason", reason)
}

/// A workflow is a piece of work in steps, and an instance one time it is done. The reason is in English. A run is one go at an instance, which a later run may take further. It is said of a step whose name is not one.
pub(crate) fn stopped_misnamed(reason: &str) -> Message<'_> {
    let english = format!("the run stopped, misnamed: {reason}");
    Message::new("workflow.stopped.misnamed", english)
        .private("reason", reason)
}

/// A workflow is a piece of work in steps, and an instance one time it is done. It is said of an instance that waits.
pub(crate) const fn reason_asleep() -> Message<'static> {
    Message::plain("workflow.reason.asleep", "it sleeps until an instant still to come")
}

/// A workflow is a piece of work in steps, and an instance one time it is done. A runner is a program that does its steps, and a lease says for how long the instance is its own.
pub(crate) const fn reason_lost() -> Message<'static> {
    Message::plain("workflow.reason.lost", "its runner's lease was taken over, or ran out, while it ran")
}

/// A workflow is a piece of work in steps, and an instance one time it is done.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unset() -> Sentence<'static> {
    Sentence::plain("workflow.explained.unset", "The application does not run as it was written.")
}

/// A workflow is a piece of work in steps, and an instance one time it is done. An id is a text by which one is known.
#[cfg(feature = "problem")]
pub(crate) const fn explained_bad_name_what() -> Sentence<'static> {
    Sentence::plain("workflow.explained.bad_name.what", "A workflow's name, an instance's id or a step's name is not one.")
}

/// A workflow is a piece of work in steps, and an instance one time it is done.
#[cfg(feature = "problem")]
pub(crate) const fn explained_bad_name_todo() -> Sentence<'static> {
    Sentence::plain("workflow.explained.bad_name.todo", "Name each workflow in lower-case letters, digits and `-`, each instance in letters, digits, `_` and `-`, and each step without `/`.")
}

/// A workflow is a piece of work in steps, and an instance one time it is done.
#[cfg(feature = "problem")]
pub(crate) const fn explained_added_twice_what() -> Sentence<'static> {
    Sentence::plain("workflow.explained.added_twice.what", "A workflow was added twice.")
}

/// A workflow is a piece of work in steps, and an instance one time it is done.
#[cfg(feature = "problem")]
pub(crate) const fn explained_added_twice_todo() -> Sentence<'static> {
    Sentence::plain("workflow.explained.added_twice.todo", "Add each workflow once, under a name of its own.")
}

/// A workflow is a piece of work in steps, and an instance one time it is done.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unfit_what() -> Sentence<'static> {
    Sentence::plain("workflow.explained.unfit.what", "An instance's input cannot be written.")
}

/// A workflow is a piece of work in steps, and an instance one time it is done.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unfit_means() -> Sentence<'static> {
    Sentence::plain("workflow.explained.unfit.means", "The instance was not started.")
}

/// A workflow is a piece of work in steps, and an instance one time it is done.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unfit_todo() -> Sentence<'static> {
    Sentence::plain("workflow.explained.unfit.todo", "Start it with an input its type writes, as the detail says.")
}

/// A workflow is a piece of work in steps, and an instance one time it is done.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unreached_what() -> Sentence<'static> {
    Sentence::plain("workflow.explained.unreached.what", "The instances could not be reached.")
}

/// A workflow is a piece of work in steps, and an instance one time it is done.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unreached_means() -> Sentence<'static> {
    Sentence::plain("workflow.explained.unreached.means", "The instance was not started, or where it stands is not known.")
}

/// A workflow is a piece of work in steps, and an instance one time it is done. An id is a text by which one is known.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unreached_todo() -> Sentence<'static> {
    Sentence::plain("workflow.explained.unreached.todo", "Try again later; an instance started again under its id runs once.")
}

/// A workflow is a piece of work in steps, and an instance one time it is done.
#[cfg(feature = "problem")]
pub(crate) const fn explained_stopped_asleep_what() -> Sentence<'static> {
    Sentence::plain("workflow.explained.stopped.asleep.what", "An instance sleeps.")
}

/// A workflow is a piece of work in steps, and an instance one time it is done.
#[cfg(feature = "problem")]
pub(crate) const fn explained_stopped_asleep_means() -> Sentence<'static> {
    Sentence::plain("workflow.explained.stopped.asleep.means", "It goes on once the instant it sleeps until has come.")
}

/// A workflow is a piece of work in steps, and an instance one time it is done.
#[cfg(feature = "problem")]
pub(crate) const fn explained_stopped_asleep_todo() -> Sentence<'static> {
    Sentence::plain("workflow.explained.stopped.asleep.todo", "Nothing; it is how a wait is kept.")
}

/// A workflow is a piece of work in steps, and an instance one time it is done. A runner is a program that does its steps, and a lease says for how long the instance is its own.
#[cfg(feature = "problem")]
pub(crate) const fn explained_stopped_lost_what() -> Sentence<'static> {
    Sentence::plain("workflow.explained.stopped.lost.what", "A runner lost an instance to another.")
}

/// A workflow is a piece of work in steps, and an instance one time it is done. A runner is a program that does its steps, and a lease says for how long the instance is its own.
#[cfg(feature = "problem")]
pub(crate) const fn explained_stopped_lost_means() -> Sentence<'static> {
    Sentence::plain("workflow.explained.stopped.lost.means", "The other goes on with it, and may do the step under way again.")
}

/// A workflow is a piece of work in steps, and an instance one time it is done. A runner is a program that does its steps, and a lease says for how long the instance is its own. A try is one time a step is begun, and its key a text that is the same for no other.
#[cfg(feature = "problem")]
pub(crate) const fn explained_stopped_lost_todo() -> Sentence<'static> {
    Sentence::plain("workflow.explained.stopped.lost.todo", "Key what a step must do once by its try's key; choose a lease longer than the longest step.")
}

/// A workflow is a piece of work in steps, and an instance one time it is done.
#[cfg(feature = "problem")]
pub(crate) const fn explained_stopped_unreached_what() -> Sentence<'static> {
    Sentence::plain("workflow.explained.stopped.unreached.what", "The steps of an instance could not be recorded or read.")
}

/// A workflow is a piece of work in steps, and an instance one time it is done. A run is one go at an instance.
#[cfg(feature = "problem")]
pub(crate) const fn explained_stopped_unreached_means() -> Sentence<'static> {
    Sentence::plain("workflow.explained.stopped.unreached.means", "It goes on from its last step recorded, on a later run.")
}

/// A workflow is a piece of work in steps, and an instance one time it is done. The store is where its steps are kept.
#[cfg(feature = "problem")]
pub(crate) const fn explained_stopped_unreached_todo() -> Sentence<'static> {
    Sentence::plain("workflow.explained.stopped.unreached.todo", "Try again later, once the store answers.")
}

/// A workflow is a piece of work in steps, and an instance one time it is done.
#[cfg(feature = "problem")]
pub(crate) const fn explained_stopped_failed_what() -> Sentence<'static> {
    Sentence::plain("workflow.explained.stopped.failed.what", "An instance failed.")
}

/// A workflow is a piece of work in steps, and an instance one time it is done.
#[cfg(feature = "problem")]
pub(crate) const fn explained_stopped_failed_means() -> Sentence<'static> {
    Sentence::plain("workflow.explained.stopped.failed.means", "It is run no more, and keeps why.")
}

/// A workflow is a piece of work in steps, and an instance one time it is done.
#[cfg(feature = "problem")]
pub(crate) const fn explained_stopped_failed_todo() -> Sentence<'static> {
    Sentence::plain("workflow.explained.stopped.failed.todo", "Read why in the detail, mend it, and start the instance anew.")
}
