//! What this crate says to a person, each message a function of its arguments.
//!
//! Written from `messages/en.toml` by `lunarlight-catalog`, and never by hand: a test fails
//! where the two differ.

#[cfg(feature = "problem")]
use lunarlight_said::{Sentence, Whole};

/// It is said of the question a script asked.
#[cfg(feature = "problem")]
pub(crate) const fn explained_usage_means() -> Sentence<'static> {
    Sentence::plain("ask.explained.usage.means", "Nothing was asked of any service.")
}

/// --help lists the questions, and stays as it is.
#[cfg(feature = "problem")]
pub(crate) const fn explained_usage_todo() -> Sentence<'static> {
    Sentence::plain("ask.explained.usage.todo", "Run `lunarlight-ask --help` for the questions and what each takes.")
}

/// HTTPS is the secured form of HTTP. --inside names the hosts of one's own.
#[cfg(feature = "problem")]
pub(crate) const fn explained_usage_https() -> Sentence<'static> {
    Sentence::plain("ask.explained.usage.https", "A service is reached over HTTPS, but for a host `--inside` names.")
}

/// A forge is a service that holds repositories; the names are written as they are.
#[cfg(feature = "problem")]
pub(crate) const fn explained_usage_forge() -> Sentence<'static> {
    Sentence::plain("ask.explained.usage.forge", "A forge is `github`, `gitlab` or `forgejo`.")
}

/// --state says which issues or pull requests are listed.
#[cfg(feature = "problem")]
pub(crate) const fn explained_usage_states() -> Sentence<'static> {
    Sentence::plain("ask.explained.usage.states", "`--state` is `open` or `all`.")
}

/// An issue and a pull request are those of a forge.
#[cfg(feature = "problem")]
pub(crate) const fn explained_usage_number() -> Sentence<'static> {
    Sentence::plain("ask.explained.usage.number", "An issue and a pull request are named by their number.")
}

/// A scheme is the way a version is written; the names are written as they are.
#[cfg(feature = "problem")]
pub(crate) const fn explained_usage_scheme() -> Sentence<'static> {
    Sentence::plain("ask.explained.usage.scheme", "A scheme is `semver`, `composer`, `pep440` or `tag`.")
}

/// A registry is a service that holds packages; the names are written as they are.
#[cfg(feature = "problem")]
pub(crate) const fn explained_usage_registry() -> Sentence<'static> {
    Sentence::plain("ask.explained.usage.registry", "A registry is `npm`, `crates-io`, `packagist`, `pypi` or `docker-hub`.")
}

/// An image registry holds container images; --user names the account.
#[cfg(feature = "problem")]
pub(crate) const fn explained_usage_account() -> Sentence<'static> {
    Sentence::plain("ask.explained.usage.account", "An image registry takes a credential with its account, which `--user` names.")
}

/// --page says how many entries one answer holds. A registry is a service that holds packages.
#[cfg(feature = "problem")]
pub(crate) const fn explained_usage_page() -> Sentence<'static> {
    Sentence::plain("ask.explained.usage.page", "`--page` says nothing to a registry that answers a listing whole.")
}

/// A credential is a token or a password. --token-env and --token-stdin are the two ways to give one.
#[cfg(feature = "problem")]
pub(crate) const fn explained_credential_one_place() -> Sentence<'static> {
    Sentence::plain("ask.explained.credential.one_place", "A credential comes from one place, `--token-env` or `--token-stdin`.")
}

/// --user and --job-token are options that say whose or what a credential is.
#[cfg(feature = "problem")]
pub(crate) const fn explained_credential_unneeded() -> Sentence<'static> {
    Sentence::plain("ask.explained.credential.unneeded", "`--user` and `--job-token` say whose or what a credential is, and none was given.")
}

/// --token-env takes the name of an environment variable.
#[cfg(feature = "problem")]
pub(crate) const fn explained_credential_variable() -> Sentence<'static> {
    Sentence::plain("ask.explained.credential.variable", "`--token-env` takes the name of a variable, in capitals, and never the credential.")
}

/// --token-env takes the name of an environment variable.
#[cfg(feature = "problem")]
pub(crate) const fn explained_credential_unset() -> Sentence<'static> {
    Sentence::plain("ask.explained.credential.unset", "The variable `--token-env` names is not set.")
}

/// A credential may be given in a variable or in a file a variable names, but not both.
#[cfg(feature = "problem")]
pub(crate) const fn explained_credential_clashing() -> Sentence<'static> {
    Sentence::plain("ask.explained.credential.clashing", "The credential `--token-env` names is given more than one way.")
}

/// A variable may name a file that holds the credential.
#[cfg(feature = "problem")]
pub(crate) const fn explained_credential_unreadable() -> Sentence<'static> {
    Sentence::plain("ask.explained.credential.unreadable", "The file with the credential `--token-env` names cannot be read.")
}

/// --token-stdin reads a credential from the standard input.
#[cfg(feature = "problem")]
pub(crate) const fn explained_credential_empty() -> Sentence<'static> {
    Sentence::plain("ask.explained.credential.empty", "`--token-stdin` found no credential on the standard input.")
}

/// A credential is a token or a password; a shorter one could be part of any answer.
#[cfg(feature = "problem")]
pub(crate) fn explained_credential_short(least: impl Into<Whole>) -> Sentence<'static> {
    let least: Whole = least.into();
    let english = format!("A credential has {least} bytes at least, as a shorter one cannot be told from an answer it is kept out of.");
    Sentence::new("ask.explained.credential.short", english)
        .public("least", least)
}

/// The standard input is what a script hands the command.
#[cfg(feature = "problem")]
pub(crate) const fn explained_input_text() -> Sentence<'static> {
    Sentence::plain("ask.explained.input.text", "The standard input is not text.")
}

/// The standard input is what a script hands the command.
#[cfg(feature = "problem")]
pub(crate) fn explained_input_long(most: impl Into<Whole>) -> Sentence<'static> {
    let most: Whole = most.into();
    let english = format!("The standard input holds more than the {most} bytes that are read.");
    Sentence::new("ask.explained.input.long", english)
        .public("most", most)
}

/// It is said of the question a script asked.
#[cfg(feature = "problem")]
pub(crate) const fn explained_call_question() -> Sentence<'static> {
    Sentence::plain("ask.explained.call.question", "There is no such question.")
}

/// A credential is a token or a password, and an argument what follows the command's name.
#[cfg(feature = "problem")]
pub(crate) const fn explained_call_credential() -> Sentence<'static> {
    Sentence::plain("ask.explained.call.credential", "A credential is never an argument, which every process here can read: name its variable with `--token-env`, or hand it over with `--token-stdin`.")
}

/// An option is an argument that begins with --.
#[cfg(feature = "problem")]
pub(crate) const fn explained_call_option() -> Sentence<'static> {
    Sentence::plain("ask.explained.call.option", "An option is none of this command's. Its value is an argument of its own, after a space.")
}

/// The option is one of the command's, such as --most.
#[cfg(feature = "problem")]
pub(crate) fn explained_call_twice(option: &str) -> Sentence<'_> {
    let english = format!("`{option}` is given twice.");
    Sentence::new("ask.explained.call.twice", english)
        .public("option", option)
}

/// The option is one of the command's, such as --most.
#[cfg(feature = "problem")]
pub(crate) fn explained_call_value(option: &str) -> Sentence<'_> {
    let english = format!("`{option}` needs a value.");
    Sentence::new("ask.explained.call.value", english)
        .public("option", option)
}

/// The option is one of the command's that takes a count, such as --most.
#[cfg(feature = "problem")]
pub(crate) fn explained_call_count(option: &str, most: impl Into<Whole>) -> Sentence<'_> {
    let most: Whole = most.into();
    let english = format!("`{option}` is a number from 1 to {most}.");
    Sentence::new("ask.explained.call.count", english)
        .public("option", option)
        .public("most", most)
}

/// The question is one of the command's, such as oci tags, and the words what follow it.
#[cfg(feature = "problem")]
pub(crate) fn explained_call_words(question: &str, words: impl Into<Whole>) -> Sentence<'_> {
    let words: Whole = words.into();
    let english = format!("`{question}` takes another number of words than it was given, which is {words}.");
    Sentence::new("ask.explained.call.words", english)
        .public("question", question)
        .public("words", words)
}

/// The nearest is the question of the command written most like the one asked.
#[cfg(feature = "problem")]
pub(crate) fn explained_call_nearest(meant: &str) -> Sentence<'_> {
    let english = format!("There is no such question; `{meant}` is the nearest.");
    Sentence::new("ask.explained.call.nearest", english)
        .public("meant", meant)
}

/// The option and the question are the command's own, such as --most and oci tags.
#[cfg(feature = "problem")]
pub(crate) fn explained_call_unrelated<'m>(option: &'m str, question: &'m str) -> Sentence<'m> {
    let english = format!("`{option}` says nothing to `{question}`.");
    Sentence::new("ask.explained.call.unrelated", english)
        .public("option", option)
        .public("question", question)
}

/// The nearest is the option of the command written most like the one given.
#[cfg(feature = "problem")]
pub(crate) fn explained_call_option_nearest(meant: &str) -> Sentence<'_> {
    let english = format!("An option is none of this command's; `{meant}` is the nearest.");
    Sentence::new("ask.explained.call.option_nearest", english)
        .public("meant", meant)
}

/// It is said of what a script asked a service for, which was not there. A credential is a token or a password.
#[cfg(feature = "problem")]
pub(crate) const fn explained_missing_repository() -> Sentence<'static> {
    Sentence::plain("ask.explained.missing.repository", "There is no such repository, or the credential may not see it.")
}

/// It is said of what a script asked a service for, which was not there. A credential is a token or a password.
#[cfg(feature = "problem")]
pub(crate) const fn explained_missing_image() -> Sentence<'static> {
    Sentence::plain("ask.explained.missing.image", "There is no such image, or the credential may not see it.")
}

/// It is said of what a script asked a service for, which was not there. A credential is a token or a password.
#[cfg(feature = "problem")]
pub(crate) const fn explained_missing_release() -> Sentence<'static> {
    Sentence::plain("ask.explained.missing.release", "There is no such release, or the credential may not see it.")
}

/// It is said of what a script asked a service for, which was not there. A credential is a token or a password.
#[cfg(feature = "problem")]
pub(crate) const fn explained_missing_tag() -> Sentence<'static> {
    Sentence::plain("ask.explained.missing.tag", "There is no such tag, or the credential may not see it.")
}

/// It is said of what a script asked a service for, which was not there. A credential is a token or a password.
#[cfg(feature = "problem")]
pub(crate) const fn explained_missing_commit() -> Sentence<'static> {
    Sentence::plain("ask.explained.missing.commit", "There is no such commit, or the credential may not see it.")
}

/// It is said of what a script asked a service for, which was not there. A credential is a token or a password.
#[cfg(feature = "problem")]
pub(crate) const fn explained_missing_issue() -> Sentence<'static> {
    Sentence::plain("ask.explained.missing.issue", "There is no such issue, or the credential may not see it.")
}

/// It is said of what a script asked a service for, which was not there. A credential is a token or a password.
#[cfg(feature = "problem")]
pub(crate) const fn explained_missing_pull() -> Sentence<'static> {
    Sentence::plain("ask.explained.missing.pull", "There is no such pull request, or the credential may not see it.")
}

/// It is said of what a script asked a service for, which was not there. A credential is a token or a password.
#[cfg(feature = "problem")]
pub(crate) const fn explained_missing_file() -> Sentence<'static> {
    Sentence::plain("ask.explained.missing.file", "There is no such file, or the credential may not see it.")
}

/// It is said of what a script asked a service for, which was not there. A credential is a token or a password.
#[cfg(feature = "problem")]
pub(crate) const fn explained_missing_compared() -> Sentence<'static> {
    Sentence::plain("ask.explained.missing.compared", "There is no such base or head, or the credential may not see it.")
}

/// It is said of what a script asked a service for, which was not there. A credential is a token or a password.
#[cfg(feature = "problem")]
pub(crate) const fn explained_missing_listing() -> Sentence<'static> {
    Sentence::plain("ask.explained.missing.listing", "There is no such repository or commit, or the credential may not see it.")
}

/// It is said of what a script asked a service for, which was not there. A credential is a token or a password.
#[cfg(feature = "problem")]
pub(crate) const fn explained_missing_package() -> Sentence<'static> {
    Sentence::plain("ask.explained.missing.package", "There is no such package, or the credential may not see it.")
}

/// It is said of what a script asked a service for, which was not there. A credential is a token or a password.
#[cfg(feature = "problem")]
pub(crate) const fn explained_missing_namespace() -> Sentence<'static> {
    Sentence::plain("ask.explained.missing.namespace", "There is no such namespace, or the credential may not see it.")
}

/// It is said of what a script asked a service for, which was not there. A credential is a token or a password.
#[cfg(feature = "problem")]
pub(crate) const fn explained_missing_bump() -> Sentence<'static> {
    Sentence::plain("ask.explained.missing.bump", "There is no such move of a dependency in the message, or the credential may not see it.")
}

/// The service is the one asked.
#[cfg(feature = "problem")]
pub(crate) const fn explained_missing_means() -> Sentence<'static> {
    Sentence::plain("ask.explained.missing.means", "The service was asked and has nothing to answer with.")
}

/// --token-env and --token-stdin are the two ways to give a credential.
#[cfg(feature = "problem")]
pub(crate) const fn explained_missing_todo() -> Sentence<'static> {
    Sentence::plain("ask.explained.missing.todo", "Check how it is written. A private one needs a credential, by `--token-env` or `--token-stdin`.")
}

/// The question has the time --timeout gives it.
#[cfg(feature = "problem")]
pub(crate) const fn explained_late_what() -> Sentence<'static> {
    Sentence::plain("ask.explained.late.what", "The answer did not come whole within the time the question has.")
}

/// What was read is the part of the answer that came.
#[cfg(feature = "problem")]
pub(crate) const fn explained_late_means() -> Sentence<'static> {
    Sentence::plain("ask.explained.late.means", "What was read by then is left out, as it is not all there is.")
}

/// --timeout gives the question its time.
#[cfg(feature = "problem")]
pub(crate) const fn explained_late_todo() -> Sentence<'static> {
    Sentence::plain("ask.explained.late.todo", "Give the question longer with `--timeout`, or ask for less.")
}

/// The answer is written to the standard output.
#[cfg(feature = "problem")]
pub(crate) const fn explained_failed_written() -> Sentence<'static> {
    Sentence::plain("ask.explained.failed.written", "The answer could not be written.")
}

/// A request is sent by a client the command sets up.
#[cfg(feature = "problem")]
pub(crate) const fn explained_failed_client() -> Sentence<'static> {
    Sentence::plain("ask.explained.failed.client", "No request can be sent from here.")
}

/// The standard input is what a script hands the command.
#[cfg(feature = "problem")]
pub(crate) const fn explained_failed_input() -> Sentence<'static> {
    Sentence::plain("ask.explained.failed.input", "The standard input cannot be read.")
}

/// It is said of the command's own part.
#[cfg(feature = "problem")]
pub(crate) const fn explained_failed_means() -> Sentence<'static> {
    Sentence::plain("ask.explained.failed.means", "There is no answer to read.")
}

/// The detail is what the machine said went wrong.
#[cfg(feature = "problem")]
pub(crate) const fn explained_failed_todo() -> Sentence<'static> {
    Sentence::plain("ask.explained.failed.todo", "Check what the detail names on this machine, then ask again.")
}

/// The host is one a request may not reach under the command's policy.
#[cfg(feature = "problem")]
pub(crate) const fn explained_kept_in_what() -> Sentence<'static> {
    Sentence::plain("ask.explained.kept_in.what", "The request would have led to a host it may not reach.")
}

/// It is the request.
#[cfg(feature = "problem")]
pub(crate) const fn explained_kept_in_means() -> Sentence<'static> {
    Sentence::plain("ask.explained.kept_in.means", "It was not sent.")
}

/// --inside names the hosts of one's own.
#[cfg(feature = "problem")]
pub(crate) const fn explained_kept_in_todo() -> Sentence<'static> {
    Sentence::plain("ask.explained.kept_in.todo", "Name the host with `--inside` where it is your own, and every other host the service leads to.")
}
