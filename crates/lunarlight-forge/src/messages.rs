//! What this crate says to a person, each message a function of its arguments.
//!
//! Written from `messages/en.toml` by `lunarlight-catalog`, and never by hand: a test fails
//! where the two differ.

use lunarlight_said::{Message, Says, Whole};
#[cfg(feature = "problem")]
use lunarlight_said::Sentence;

/// It is said of what a forge was asked, or what it answered.
pub(crate) const fn reason_bad_url() -> Message<'static> {
    Message::plain("forge.reason.bad_url", "the API is not the URL of a host over HTTPS, or over HTTP to this machine, on its own")
}

/// It is said of what a forge was asked, or what it answered.
pub(crate) const fn reason_bad_repository() -> Message<'static> {
    Message::plain("forge.reason.bad_repository", "the repository's path is not the names its forge takes, joined by `/`")
}

/// It is said of what a forge was asked, or what it answered.
pub(crate) const fn reason_bad_name() -> Message<'static> {
    Message::plain("forge.reason.bad_name", "the tag, branch, commit, marker or number names nothing a forge is asked for")
}

/// It is said of what a forge was asked, or what it answered.
pub(crate) const fn reason_bad_path() -> Message<'static> {
    Message::plain("forge.reason.bad_path", "the path is not names joined by `/`, none of them empty")
}

/// It is said of what a forge was asked, or what it answered.
pub(crate) const fn reason_empty() -> Message<'static> {
    Message::plain("forge.reason.empty", "the title, the comment, the message, the branch, the change, the app's issuer or the batch is empty")
}

/// It is said of what a forge was asked, or what it answered.
pub(crate) const fn reason_too_many() -> Message<'static> {
    Message::plain("forge.reason.too_many", "the change names more files than one commit takes, or one twice, or the batch asks more than one query takes")
}

/// It is said of what a forge was asked, or what it answered.
pub(crate) const fn reason_unsupported() -> Message<'static> {
    Message::plain("forge.reason.unsupported", "the forge's API cannot do what was asked")
}

/// It is said of what a forge was asked, or what it answered.
pub(crate) const fn reason_malformed() -> Message<'static> {
    Message::plain("forge.reason.malformed", "the forge's answer is not the JSON it should be")
}

/// It is said of what a forge was asked, or what it answered.
pub(crate) const fn reason_too_long() -> Message<'static> {
    Message::plain("forge.reason.too_long", "the forge's answer is longer than is read")
}

/// It is said of what a forge was asked, or what it answered.
pub(crate) const fn reason_bad_link() -> Message<'static> {
    Message::plain("forge.reason.bad_link", "the listing's links are not written as RFC 8288 says")
}

/// It is said of what a forge was asked, or what it answered.
pub(crate) const fn reason_elsewhere() -> Message<'static> {
    Message::plain("forge.reason.elsewhere", "the listing's next page is outside the API it was asked of")
}

/// It is said of what a forge was asked, or what it answered.
pub(crate) const fn reason_unauthorized() -> Message<'static> {
    Message::plain("forge.reason.unauthorized", "the forge asks for a token that was not given or was refused")
}

/// It is said of what a forge was asked, or what it answered.
pub(crate) const fn reason_forbidden() -> Message<'static> {
    Message::plain("forge.reason.forbidden", "the token may not do what was asked")
}

/// It is said of what a forge was asked, or what it answered.
pub(crate) const fn reason_rate_limited() -> Message<'static> {
    Message::plain("forge.reason.rate_limited", "the forge's rate limit was reached")
}

/// It is said of what a forge was asked, or what it answered.
pub(crate) const fn reason_not_a_file() -> Message<'static> {
    Message::plain("forge.reason.not_a_file", "what is at the path is not a file")
}

/// It is said of what a forge was asked, or what it answered.
pub(crate) const fn reason_conflict() -> Message<'static> {
    Message::plain("forge.reason.conflict", "the branch holds other than the write expected")
}

/// It is said of what a forge was asked, or what it answered.
pub(crate) const fn reason_missing() -> Message<'static> {
    Message::plain("forge.reason.missing", "what the write or the listing names is not there")
}

/// It is said of what a forge was asked, or what it answered.
pub(crate) const fn reason_not_an_event() -> Message<'static> {
    Message::plain("forge.reason.not_an_event", "the delivery's headers name no forge's event")
}

/// It is said of what a forge was asked, or what it answered.
pub(crate) const fn reason_no_token() -> Message<'static> {
    Message::plain("forge.reason.no_token", "the forge answered with no token that can be used")
}

/// It is said of what a forge was asked, or what it answered.
pub(crate) const fn reason_unsigned() -> Message<'static> {
    Message::plain("forge.reason.unsigned", "the app's JWT could not be signed")
}

/// It is said of what a forge was asked, or what it answered.
pub(crate) const fn reason_declined() -> Message<'static> {
    Message::plain("forge.reason.declined", "the forge declined to do what was asked")
}

/// It is said of what a forge was asked, or what it answered.
pub(crate) const fn reason_answered() -> Message<'static> {
    Message::plain("forge.reason.answered", "the forge answered with a status that is no answer to what was asked")
}

/// It is said of what a forge was asked, or what it answered.
pub(crate) const fn reason_unanswered() -> Message<'static> {
    Message::plain("forge.reason.unanswered", "nothing answered")
}

/// What is one of the messages under `reason`. The member is the name of the part of the answer that did not read, as the forge writes it.
pub(crate) fn part_detail<'m>(what: &'m dyn Says, member: &'m str) -> Message<'m> {
    let english = format!("{what}: `{member}` did not read");
    Message::new("forge.part.detail", english)
        .public("what", what.said())
        .public("member", member)
}

/// What is one of the messages under `reason`, or one around it. The origin is the scheme, host and port the listing led to.
pub(crate) fn part_origin<'m>(what: &'m dyn Says, origin: &'m str) -> Message<'m> {
    let english = format!("{what} at {origin}");
    Message::new("forge.part.origin", english)
        .public("what", what.said())
        .public("origin", origin)
}

/// What is one of the messages under `reason`, or one around it. It is the rate limit, and the seconds how long until it resets.
pub(crate) fn part_reset(what: &dyn Says, seconds: impl Into<Whole>) -> Message<'_> {
    let seconds: Whole = seconds.into();
    let english = format!("{what}; it resets in {seconds}s");
    Message::new("forge.part.reset", english)
        .public("what", what.said())
        .public("seconds", seconds)
}

/// What is one of the messages under `reason`, or one around it. What was said is the forge's own reason, in its own words.
pub(crate) fn part_said<'m>(what: &'m dyn Says, said: &'m str) -> Message<'m> {
    let english = format!("{what}: {said}");
    Message::new("forge.part.said", english)
        .public("what", what.said())
        .private("said", said)
}

/// A function says what each file of a write holds, and failed for the one at the path.
#[cfg(feature = "contents")]
pub(crate) fn write_untold(path: &str) -> Message<'_> {
    let english = format!("what `{path}` should hold was not told");
    Message::new("forge.write.untold", english)
        .public("path", path)
}

/// The error is one of the messages under `reason`, or one around it. The commits are those a write of many files made before it was refused.
#[cfg(feature = "contents")]
pub(crate) fn write_refused(error: &dyn Says, commits: impl Into<Whole>) -> Message<'_> {
    let commits: Whole = commits.into();
    let english = format!("{error}, after {commits} commits were made");
    Message::new("forge.write.refused", english)
        .public("error", error.said())
        .public("commits", commits)
}

/// The error is one of the messages under `reason`, or one around it. An annotation is a remark on a line of a file, which a check sends the forge.
#[cfg(feature = "ci")]
pub(crate) fn annotated_refused(error: &dyn Says, sent: impl Into<Whole>) -> Message<'_> {
    let sent: Whole = sent.into();
    let english = format!("{error}, after {sent} annotations were sent");
    Message::new("forge.annotated.refused", english)
        .public("error", error.said())
        .public("sent", sent)
}

/// A forge is a service that holds repositories, such as GitHub, GitLab or Forgejo.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unasked() -> Sentence<'static> {
    Sentence::plain("forge.explained.unasked", "Nothing was asked of the forge.")
}

/// A forge is a service that holds repositories, such as GitHub, GitLab or Forgejo.
#[cfg(feature = "problem")]
pub(crate) const fn explained_refused() -> Sentence<'static> {
    Sentence::plain("forge.explained.refused", "Nothing the forge answered was used.")
}

/// It is said of a write to a repository.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unwritten() -> Sentence<'static> {
    Sentence::plain("forge.explained.unwritten", "Nothing was written.")
}

/// A forge is a service that holds repositories, such as GitHub, GitLab or Forgejo.
#[cfg(feature = "problem")]
pub(crate) const fn explained_written_what() -> Sentence<'static> {
    Sentence::plain("forge.explained.written.what", "The forge, the repository or what was asked of it is not written as the forge reads it.")
}

/// owner/name is how a repository's path is written, and GitLab a forge; both stay as they are.
#[cfg(feature = "problem")]
pub(crate) const fn explained_written_todo() -> Sentence<'static> {
    Sentence::plain("forge.explained.written.todo", "Name the API by its HTTPS URL, the repository as `owner/name` or a GitLab project's full path, give each title, branch, tag, message and app's issuer, and each file by its path, once.")
}

/// A write to a branch expects what it holds.
#[cfg(feature = "problem")]
pub(crate) const fn explained_conflict_what() -> Sentence<'static> {
    Sentence::plain("forge.explained.conflict.what", "The branch holds other than the write expected.")
}

/// A write to a branch expects what it holds.
#[cfg(feature = "problem")]
pub(crate) const fn explained_conflict_todo() -> Sentence<'static> {
    Sentence::plain("forge.explained.conflict.todo", "Read what the branch holds now, then write again against it.")
}

/// A submodule is a repository within another.
#[cfg(feature = "problem")]
pub(crate) const fn explained_file_what() -> Sentence<'static> {
    Sentence::plain("forge.explained.file.what", "What is at the path is not a file: a directory, a link or a submodule.")
}

/// The path is the one in the repository.
#[cfg(feature = "problem")]
pub(crate) const fn explained_file_todo() -> Sentence<'static> {
    Sentence::plain("forge.explained.file.todo", "Name the path of a file.")
}

/// A listing is read page by page.
#[cfg(feature = "problem")]
pub(crate) const fn explained_missing_what() -> Sentence<'static> {
    Sentence::plain("forge.explained.missing.what", "What the write or the listing names is not there: the repository, the branch, the commit, the run, the job, the variable or the pull request, or the project a listing's later page reads.")
}

/// A listing is read page by page.
#[cfg(feature = "problem")]
pub(crate) const fn explained_missing_means() -> Sentence<'static> {
    Sentence::plain("forge.explained.missing.means", "Nothing was written, and a listing cut short is not answered as if it were whole.")
}

/// A listing is read page by page.
#[cfg(feature = "problem")]
pub(crate) const fn explained_missing_todo() -> Sentence<'static> {
    Sentence::plain("forge.explained.missing.todo", "Make the branch, or name what is there, and read a listing again from its first page.")
}

/// A forge is a service that holds repositories, such as GitHub, GitLab or Forgejo.
#[cfg(feature = "problem")]
pub(crate) const fn explained_declined_what() -> Sentence<'static> {
    Sentence::plain("forge.explained.declined.what", "The forge declined to do what was asked.")
}

/// A forge is a service that holds repositories, such as GitHub, GitLab or Forgejo.
#[cfg(feature = "problem")]
pub(crate) const fn explained_declined_means() -> Sentence<'static> {
    Sentence::plain("forge.explained.declined.means", "Nothing was done.")
}

/// What the forge said is in the error.
#[cfg(feature = "problem")]
pub(crate) const fn explained_declined_todo() -> Sentence<'static> {
    Sentence::plain("forge.explained.declined.todo", "Read what the forge said of it, put that right, then ask again.")
}

/// The API is the forge's.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unsupported_what() -> Sentence<'static> {
    Sentence::plain("forge.explained.unsupported.what", "The forge's API cannot do what was asked.")
}

/// Forgejo and GitLab are forges, and their names stay as they are.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unsupported_todo() -> Sentence<'static> {
    Sentence::plain("forge.explained.unsupported.todo", "Ask it another way the forge takes, such as without labels by name on Forgejo or without a draft on GitLab.")
}

/// A token is what a forge is asked with.
#[cfg(feature = "problem")]
pub(crate) const fn explained_token_what() -> Sentence<'static> {
    Sentence::plain("forge.explained.token.what", "The forge refuses the token, or what it may do.")
}

/// Scopes are what a token may do.
#[cfg(feature = "problem")]
pub(crate) const fn explained_token_todo() -> Sentence<'static> {
    Sentence::plain("forge.explained.token.todo", "Give a token that may read or write the repository, with the scopes the forge asks for.")
}

/// A forge is a service that holds repositories, such as GitHub, GitLab or Forgejo.
#[cfg(feature = "problem")]
pub(crate) const fn explained_limited_what() -> Sentence<'static> {
    Sentence::plain("forge.explained.limited.what", "The forge's rate limit was reached.")
}

/// The rate limit resets after a while.
#[cfg(feature = "problem")]
pub(crate) const fn explained_limited_todo() -> Sentence<'static> {
    Sentence::plain("forge.explained.limited.todo", "Wait until it resets, then ask again; with a token the limit is higher.")
}

/// A listing's pages are linked by the forge.
#[cfg(feature = "problem")]
pub(crate) const fn explained_elsewhere_what() -> Sentence<'static> {
    Sentence::plain("forge.explained.elsewhere.what", "The forge led to a page outside the API it was asked of.")
}

/// A listing's pages are linked by the forge.
#[cfg(feature = "problem")]
pub(crate) const fn explained_elsewhere_todo() -> Sentence<'static> {
    Sentence::plain("forge.explained.elsewhere.todo", "Name the API at the address the forge writes its own links with.")
}

/// A delivery is what a forge's webhook sends.
#[cfg(feature = "problem")]
pub(crate) const fn explained_event_what() -> Sentence<'static> {
    Sentence::plain("forge.explained.event.what", "The delivery's headers name no event of a forge this reads.")
}

/// A delivery is what a forge's webhook sends.
#[cfg(feature = "problem")]
pub(crate) const fn explained_event_means() -> Sentence<'static> {
    Sentence::plain("forge.explained.event.means", "Nothing of the delivery was read.")
}

/// A webhook is how a forge sends its events.
#[cfg(feature = "problem")]
pub(crate) const fn explained_event_todo() -> Sentence<'static> {
    Sentence::plain("forge.explained.event.todo", "Send the forge's webhook here with its own headers, and read it as the forge that sends it.")
}

/// A token is what a forge is asked with.
#[cfg(feature = "problem")]
pub(crate) const fn explained_no_token_what() -> Sentence<'static> {
    Sentence::plain("forge.explained.no_token.what", "The forge answered with no token that can be used.")
}

/// To report it is to tell whoever runs the forge.
#[cfg(feature = "problem")]
pub(crate) const fn explained_no_token_todo() -> Sentence<'static> {
    Sentence::plain("forge.explained.no_token.todo", "Ask for the token again later, and report the forge if it answers the same.")
}

/// A JWT is the token an app signs to be given another.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unsigned_what() -> Sentence<'static> {
    Sentence::plain("forge.explained.unsigned.what", "The app's JWT could not be signed.")
}

/// RS256 is a way to sign, and GitHub a forge; both stay as they are.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unsigned_todo() -> Sentence<'static> {
    Sentence::plain("forge.explained.unsigned.todo", "Give the app's private key, as GitHub wrote it, to a signer that signs RS256 with it, and sign at the time it is now.")
}

/// A forge is a service that holds repositories, such as GitHub, GitLab or Forgejo.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unanswered_what() -> Sentence<'static> {
    Sentence::plain("forge.explained.unanswered.what", "The forge did not answer.")
}

/// The request is the one sent to the forge.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unanswered_means() -> Sentence<'static> {
    Sentence::plain("forge.explained.unanswered.means", "The request may or may not have reached it.")
}

/// Here is where the request is sent from.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unanswered_todo() -> Sentence<'static> {
    Sentence::plain("forge.explained.unanswered.todo", "Check that the forge can be reached from here, then try again.")
}

/// A forge is a service that holds repositories, such as GitHub, GitLab or Forgejo.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unread_what() -> Sentence<'static> {
    Sentence::plain("forge.explained.unread.what", "The forge's answer cannot be read.")
}

/// To report it is to tell whoever runs the forge.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unread_todo() -> Sentence<'static> {
    Sentence::plain("forge.explained.unread.todo", "Try again later, and report the forge if it answers the same.")
}

/// A function says what each file of a write holds.
#[cfg(all(feature = "problem", feature = "contents"))]
pub(crate) const fn explained_wanted_what() -> Sentence<'static> {
    Sentence::plain("forge.explained.wanted.what", "What a file should hold could not be told.")
}

/// A function says what each file of a write holds.
#[cfg(all(feature = "problem", feature = "contents"))]
pub(crate) const fn explained_wanted_todo() -> Sentence<'static> {
    Sentence::plain("forge.explained.wanted.todo", "Read why the function that says what each file holds failed, put that right, then write again.")
}

/// The path is that of the file in the repository.
#[cfg(all(feature = "problem", feature = "contents"))]
pub(crate) fn wanted_file(path: &str) -> Message<'_> {
    let english = format!("the file at `{path}`");
    Message::new("forge.wanted.file", english)
        .public("path", path)
}
