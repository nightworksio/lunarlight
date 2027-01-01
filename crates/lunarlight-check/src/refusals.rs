//! What this crate says to a person, each message a function of its arguments.
//!
//! Written from `messages/en.toml` by `lunarlight-catalog`, and never by hand: a test fails
//! where the two differ.

use lunarlight_said::{Message, Says};

/// A tier is one group of the checks, and the first word the command is given.
pub(crate) const fn options_no_tier() -> Message<'static> {
    Message::plain("check.options.no_tier", "no tier is named")
}

/// A tier is one group of the checks. The name is the word that was typed.
pub(crate) fn options_unknown_tier(name: &str) -> Message<'_> {
    let english = format!("`{name}` is no tier this checks");
    Message::new("check.options.unknown_tier", english)
        .public("name", name)
}

/// A tier is one group of the checks. The option is the word that was typed.
pub(crate) fn options_unknown_option<'m>(option: &'m str, tier: &'m str) -> Message<'m> {
    let english = format!("`{option}` is no option of `{tier}`");
    Message::new("check.options.unknown_option", english)
        .public("option", option)
        .public("tier", tier)
}

/// The reason is what is wrong with a word, and meant is the word that was most likely meant.
pub(crate) fn options_meant<'m>(reason: &'m dyn Says, meant: &'m str) -> Message<'m> {
    let english = format!("{reason}; did you mean `{meant}`?");
    Message::new("check.options.meant", english)
        .public("reason", reason.said())
        .public("meant", meant)
}

/// What is what the option should name, such as file.
pub(crate) fn options_no_value<'m>(option: &'m str, what: &'m dyn Says) -> Message<'m> {
    let english = format!("{option} names no {what}");
    Message::new("check.options.no_value", english)
        .public("option", option)
        .public("what", what.said())
}

/// The commit is the word that was typed.
pub(crate) fn options_not_a_commit(commit: &str) -> Message<'_> {
    let english = format!("`{commit}` is no commit: a commit's name does not start with `-`");
    Message::new("check.options.not_a_commit", english)
        .public("commit", commit)
}

/// The number is the word that was typed.
pub(crate) fn options_not_seconds(number: &str) -> Message<'_> {
    let english = format!("`{number}` is no number of seconds: it is a whole number above nought");
    Message::new("check.options.not_seconds", english)
        .public("number", number)
}

/// The floor is the least share of the lines the tests run, and the word that was typed.
pub(crate) fn options_not_a_floor(floor: &str) -> Message<'_> {
    let english = format!("`{floor}` is no floor: it is a share in percent from 0 to 100");
    Message::new("check.options.not_a_floor", english)
        .public("floor", floor)
}

/// The language is the word that was typed, such as nl.
pub(crate) fn options_not_a_language(language: &str) -> Message<'_> {
    let english = format!("`{language}` is no language this speaks: it speaks `en` and `nl`");
    Message::new("check.options.not_a_language", english)
        .public("language", language)
}

/// A variable is a setting of the job, by its name.
pub(crate) const fn options_not_a_variable() -> Message<'static> {
    Message::plain("check.options.not_a_variable", "--secret-from names no variable: a name is a letter or `_`, then letters, digits and `_`; the secret is handed to the job, and its variable named here")
}

/// A tier is one group of the checks.
pub(crate) fn options_no_command(tier: &str) -> Message<'_> {
    let english = format!("`--` hands `{tier}` no command");
    Message::new("check.options.no_command", english)
        .public("tier", tier)
}

/// A tier is one group of the checks.
pub(crate) fn options_takes_no_command(tier: &str) -> Message<'_> {
    let english = format!("`{tier}` takes no command");
    Message::new("check.options.takes_no_command", english)
        .public("tier", tier)
}

/// A tier is one group of the checks. What is what it was not given, such as no --runner.
pub(crate) fn options_lacks<'m>(tier: &'m str, what: &'m dyn Says) -> Message<'m> {
    let english = format!("`{tier}` is handed {what}");
    Message::new("check.options.lacks", english)
        .public("tier", tier)
        .public("what", what.said())
}

/// It is said in a sentence such as: --sarif names no file.
pub(crate) const fn names_command() -> Message<'static> {
    Message::plain("check.names.command", "command")
}

/// It is said in a sentence such as: --sarif names no file.
pub(crate) const fn names_commit() -> Message<'static> {
    Message::plain("check.names.commit", "commit")
}

/// It is said in a sentence such as: --sarif names no file.
pub(crate) const fn names_commits() -> Message<'static> {
    Message::plain("check.names.commits", "commits")
}

/// It is said in a sentence such as: --sarif names no file.
pub(crate) const fn names_file() -> Message<'static> {
    Message::plain("check.names.file", "file")
}

/// It is said in a sentence such as: --sarif names no file.
pub(crate) const fn names_language() -> Message<'static> {
    Message::plain("check.names.language", "language")
}

/// It is said in a sentence such as: --sarif names no file.
pub(crate) const fn names_number() -> Message<'static> {
    Message::plain("check.names.number", "number")
}

/// It is said in a sentence such as: --sarif names no file.
pub(crate) const fn names_share() -> Message<'static> {
    Message::plain("check.names.share", "share")
}

/// It is said in a sentence such as: --sarif names no file.
pub(crate) const fn names_variable() -> Message<'static> {
    Message::plain("check.names.variable", "variable")
}

/// It is said in a sentence such as: `vectors` is handed no --runner. What begins with - stays as it is.
pub(crate) const fn needs_runner() -> Message<'static> {
    Message::plain("check.needs.runner", "no --runner")
}

/// It is said in a sentence such as: `vectors` is handed no --runner. What begins with - stays as it is.
pub(crate) const fn needs_component() -> Message<'static> {
    Message::plain("check.needs.component", "no component after `--`")
}

/// It is said in a sentence such as: `vectors` is handed no --runner. What begins with - stays as it is.
pub(crate) const fn needs_directory() -> Message<'static> {
    Message::plain("check.needs.directory", "no directory after `--`")
}

/// It is said in a sentence such as: `vectors` is handed no --runner. What begins with - stays as it is.
pub(crate) const fn needs_tool() -> Message<'static> {
    Message::plain("check.needs.tool", "no tool after `--`")
}

/// JSON is a format. The reason is the words of the library that read it, in English.
pub(crate) fn manifest_json(reason: &str) -> Message<'_> {
    let english = format!("the manifest is not JSON: {reason}");
    Message::new("check.manifest.json", english)
        .private("reason", reason)
}

/// `tools` is a name in the file, and stays as it is.
pub(crate) const fn manifest_no_tools() -> Message<'static> {
    Message::plain("check.manifest.no_tools", "the manifest has no `tools` object")
}

/// The tool is the name of a program, and what is what its pin lacks.
pub(crate) fn manifest_incomplete<'m>(tool: &'m str, what: &'m dyn Says) -> Message<'m> {
    let english = format!("the pin of {tool} has no {what}");
    Message::new("check.manifest.incomplete", english)
        .public("tool", tool)
        .public("what", what.said())
}

/// The tool is the name of a program, and the platform a system, such as linux-arm64.
pub(crate) fn manifest_build<'m>(tool: &'m str, platform: &'m str, what: &'m dyn Says) -> Message<'m> {
    let english = format!("the build of {tool} for {platform} has no {what}");
    Message::new("check.manifest.build", english)
        .public("tool", tool)
        .public("platform", platform)
        .public("what", what.said())
}

/// It is said in a sentence such as: the pin of typos has no version.
pub(crate) const fn lacks_version() -> Message<'static> {
    Message::plain("check.lacks.version", "version")
}

/// It is said in a sentence such as: the pin of typos has no version. SHA-256 is a kind of checksum.
pub(crate) const fn lacks_digest() -> Message<'static> {
    Message::plain("check.lacks.digest", "SHA-256 of 64 lower-case hexadecimal digits")
}

/// It is said in a sentence such as: the pin of typos has no version. `platforms` is a name in the file, and stays as it is.
pub(crate) const fn lacks_platforms() -> Message<'static> {
    Message::plain("check.lacks.platforms", "object of each other system's build as its `platforms`")
}

/// The file is one the command was given.
pub(crate) fn run_unread<'m>(file: &'m str, reason: &'m str) -> Message<'m> {
    let english = format!("{file} cannot be read: {reason}");
    Message::new("check.run.unread", english)
        .private("file", file)
        .private("reason", reason)
}

/// The file is one the command was told to write.
pub(crate) fn run_unwritten<'m>(file: &'m str, reason: &'m str) -> Message<'m> {
    let english = format!("{file} cannot be written: {reason}");
    Message::new("check.run.unwritten", english)
        .private("file", file)
        .private("reason", reason)
}

/// The file is one the job names for its summary.
pub(crate) fn run_unopened<'m>(file: &'m str, reason: &'m str) -> Message<'m> {
    let english = format!("{file} cannot be opened: {reason}");
    Message::new("check.run.unopened", english)
        .private("file", file)
        .private("reason", reason)
}

/// The standard output is where a command writes what it says.
pub(crate) fn run_unsaid(reason: &str) -> Message<'_> {
    let english = format!("the standard output cannot be written: {reason}");
    Message::new("check.run.unsaid", english)
        .private("reason", reason)
}

/// The file is the manifest, and the reason what is wrong with it.
pub(crate) fn run_manifest<'m>(file: &'m str, reason: &'m dyn Says) -> Message<'m> {
    let english = format!("{file}: {reason}");
    Message::new("check.run.manifest", english)
        .private("file", file)
        .public("reason", reason.said())
}

/// The kit is what the command carries, and the reason what is wrong with its manifest.
pub(crate) fn run_kit_manifest(reason: &dyn Says) -> Message<'_> {
    let english = format!("the kit's manifest: {reason}");
    Message::new("check.run.kit_manifest", english)
        .public("reason", reason.said())
}

/// It is said where the command broke off.
pub(crate) const fn run_stopped() -> Message<'static> {
    Message::plain("check.run.stopped", "the checks stopped before they were done")
}

/// The kit is the scripts the command carries, which it writes to a directory for the run.
pub(crate) fn run_unpacked<'m>(directory: &'m str, reason: &'m str) -> Message<'m> {
    let english = format!("the kit's scripts cannot be unpacked under {directory}: {reason}");
    Message::new("check.run.unpacked", english)
        .private("directory", directory)
        .private("reason", reason)
}

/// Translate the first word and the words in angle brackets alone. What is left is typed as it is, and every line stays a line.
pub(crate) const fn usage() -> Message<'static> {
    Message::plain("check.usage", "usage: lunarlight-check <tier> [--manifest <file>] [--sarif <file>] [--code-quality <file>] [--timeout <seconds>] [--language <language>] [<option>...]\n  smoke [--no-typos] [--no-workflows] [-- <command>...]\n  test [-- <command>...]\n  coverage [--floor <percent>] [--report <file>] [-- <command>...]\n  mutants [--base <commit>] [-- <command> <argument>...]\n  fuzz [--seconds <seconds>] [--base <commit>]\n  supply-chain\n  secrets [--log-opts <options>]\n  vectors --runner <command> [--directory <directory>] -- <component>...\n  messages [--write] [--strict] [--since <commit>] [-- <directory>...]\n  cassettes [--secret-from <variable>...] -- <directory>...\n  install -- <tool>...")
}
