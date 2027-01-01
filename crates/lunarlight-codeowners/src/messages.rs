//! What this crate says to a person, each message a function of its arguments.
//!
//! Written from `messages/en.toml` by `lunarlight-catalog`, and never by hand: a test fails
//! where the two differ.

use lunarlight_said::{Message, Says, Whole};
#[cfg(feature = "problem")]
use lunarlight_said::Sentence;

/// The file is a CODEOWNERS file, which says who owns which files of a project.
pub(crate) fn too_long(bytes: impl Into<Whole>, most: impl Into<Whole>) -> Message<'static> {
    let bytes: Whole = bytes.into();
    let most: Whole = most.into();
    let english = if bytes.get() == 1 && most.get() == 1 {
        String::from("the file is 1 byte long, and at most 1 is read")
    } else if bytes.get() == 1 {
        format!("the file is 1 byte long, and at most {most} are read")
    } else if most.get() == 1 {
        format!("the file is {bytes} bytes long, and at most 1 is read")
    } else {
        format!("the file is {bytes} bytes long, and at most {most} are read")
    };
    Message::new("codeowners.too_long", english)
        .public("bytes", bytes)
        .public("most", most)
}

/// The file is a CODEOWNERS file, which says who owns which files of a project.
pub(crate) fn too_many_lines(lines: impl Into<Whole>, most: impl Into<Whole>) -> Message<'static> {
    let lines: Whole = lines.into();
    let most: Whole = most.into();
    let english = if lines.get() == 1 && most.get() == 1 {
        String::from("the file has 1 line, and at most 1 is read")
    } else if lines.get() == 1 {
        format!("the file has 1 line, and at most {most} are read")
    } else if most.get() == 1 {
        format!("the file has {lines} lines, and at most 1 is read")
    } else {
        format!("the file has {lines} lines, and at most {most} are read")
    };
    Message::new("codeowners.too_many_lines", english)
        .public("lines", lines)
        .public("most", most)
}

/// The expressions are the file's patterns for paths, each turned into a form a program matches by. The number is the size of that form.
pub(crate) fn compiled(most: impl Into<Whole>) -> Message<'static> {
    let most: Whole = most.into();
    let english = if most.get() == 1 {
        String::from("the file's expressions compile to more than 1 byte together")
    } else {
        format!("the file's expressions compile to more than {most} bytes together")
    };
    Message::new("codeowners.compiled", english)
        .public("most", most)
}

/// The path is of a file whose owners were asked for.
pub(crate) fn path_too_long(bytes: impl Into<Whole>, most: impl Into<Whole>) -> Message<'static> {
    let bytes: Whole = bytes.into();
    let most: Whole = most.into();
    let english = if bytes.get() == 1 && most.get() == 1 {
        String::from("the path is 1 byte long, and at most 1 is read")
    } else if bytes.get() == 1 {
        format!("the path is 1 byte long, and at most {most} are read")
    } else if most.get() == 1 {
        format!("the path is {bytes} bytes long, and at most 1 is read")
    } else {
        format!("the path is {bytes} bytes long, and at most {most} are read")
    };
    Message::new("codeowners.path_too_long", english)
        .public("bytes", bytes)
        .public("most", most)
}

/// The reason is one of the messages under `reason`, about the line of this number.
pub(crate) fn skipped(line: impl Into<Whole>, reason: &dyn Says) -> Message<'_> {
    let line: Whole = line.into();
    let english = format!("line {line} is skipped: {reason}");
    Message::new("codeowners.skipped", english)
        .public("line", line)
        .public("reason", reason.said())
}

/// It is a line of the file.
pub(crate) fn reason_too_long(bytes: impl Into<Whole>) -> Message<'static> {
    let bytes: Whole = bytes.into();
    let english = if bytes.get() == 1 {
        String::from("it is 1 byte long, more than is read")
    } else {
        format!("it is {bytes} bytes long, more than is read")
    };
    Message::new("codeowners.reason.too_long", english)
        .public("bytes", bytes)
}

/// It is a line of the file, which names who owns the files its pattern matches.
pub(crate) fn reason_too_many_owners(owners: impl Into<Whole>) -> Message<'static> {
    let owners: Whole = owners.into();
    let english = if owners.get() == 1 {
        String::from("it names 1 owner, more than are read")
    } else {
        format!("it names {owners} owners, more than are read")
    };
    Message::new("codeowners.reason.too_many_owners", english)
        .public("owners", owners)
}

/// GitHub is the name of a service and stays as it is. A pattern says which paths a line is about.
pub(crate) const fn reason_negated() -> Message<'static> {
    Message::plain("codeowners.reason.negated", "GitHub does not read a pattern starting with `!`")
}

/// GitHub is the name of a service and stays as it is. A pattern says which paths a line is about.
pub(crate) const fn reason_escaped_comment() -> Message<'static> {
    Message::plain("codeowners.reason.escaped_comment", "GitHub does not read a pattern starting with `\\#`")
}

/// GitHub is the name of a service and stays as it is. A pattern says which paths a line is about.
pub(crate) const fn reason_class() -> Message<'static> {
    Message::plain("codeowners.reason.class", "GitHub does not read `[ ]` in a pattern")
}

/// GitHub is the name of a service and stays as it is. A pattern says which paths a line is about.
pub(crate) const fn reason_escape() -> Message<'static> {
    Message::plain("codeowners.reason.escape", "GitHub reads `\\` in a pattern only before a space, a tab, `\\`, `#`, `[` or `]`")
}

/// A pattern says which paths a line is about.
pub(crate) const fn reason_no_path() -> Message<'static> {
    Message::plain("codeowners.reason.no_path", "the pattern names no path, or holds `//`")
}

/// The word is one the line writes where an owner stands. GitHub is the name of a service, and `@login` and `@org/team` are how it names a person and a team; each stays as it is.
pub(crate) fn reason_not_an_owner(word: &str) -> Message<'_> {
    let english = format!("`{word}` is no owner GitHub reads: write @login, @org/team or an email address");
    Message::new("codeowners.reason.not_an_owner", english)
        .private("word", word)
}

/// It is a line of the file. Forgejo is the name of a program and stays as it is.
pub(crate) const fn reason_no_owner() -> Message<'static> {
    Message::plain("codeowners.reason.no_owner", "it names no owner Forgejo reads")
}

/// It is a line of the file that begins a section, whose name stands in brackets.
pub(crate) const fn reason_unclosed_heading() -> Message<'static> {
    Message::plain("codeowners.reason.unclosed_heading", "its section heading never closes with `]`")
}

/// The number is of a later line. GitLab is the name of a service and stays as it is.
pub(crate) fn reason_replaced(by: impl Into<Whole>) -> Message<'static> {
    let by: Whole = by.into();
    let english = format!("line {by} writes the same pattern in the same section, and GitLab keeps only the last");
    Message::new("codeowners.reason.replaced", english)
        .public("by", by)
}

/// A regular expression is a way to write a pattern. The why is the words of the program that reads one, in English.
pub(crate) fn reason_regex(why: &str) -> Message<'_> {
    let english = format!("its pattern is no regular expression that is read: {why}");
    Message::new("codeowners.reason.regex", english)
        .private("why", why)
}

/// The pattern is turned into a form a program matches by, and the number is the most that form may be.
pub(crate) fn reason_compiled(most: impl Into<Whole>) -> Message<'static> {
    let most: Whole = most.into();
    let english = if most.get() == 1 {
        String::from("its pattern compiles to more than 1 byte")
    } else {
        format!("its pattern compiles to more than {most} bytes")
    };
    Message::new("codeowners.reason.compiled", english)
        .public("most", most)
}

/// It is a line of the file. A pattern says which paths a line is about.
pub(crate) const fn reason_pattern_too_long() -> Message<'static> {
    Message::plain("codeowners.reason.pattern_too_long", "its pattern is longer than is read")
}

/// It is a line of the file. Forgejo is the name of a program and stays as it is.
pub(crate) const fn reason_ends_reading() -> Message<'static> {
    Message::plain("codeowners.reason.ends_reading", "it is 64 KiB or longer, and Forgejo reads neither it nor any line after it")
}

/// CODEOWNERS is the name of a file and stays as it is.
#[cfg(feature = "problem")]
pub(crate) const fn explained_what_unread() -> Sentence<'static> {
    Sentence::plain("codeowners.explained.what.unread", "The CODEOWNERS file cannot be read.")
}

/// CODEOWNERS is the name of a file and stays as it is. Its patterns say which paths each line is about.
#[cfg(feature = "problem")]
pub(crate) const fn explained_what_compiled() -> Sentence<'static> {
    Sentence::plain("codeowners.explained.what.compiled", "The CODEOWNERS file's patterns cannot be read together.")
}

/// The path is of a file whose owners were asked for.
#[cfg(feature = "problem")]
pub(crate) const fn explained_what_path() -> Sentence<'static> {
    Sentence::plain("codeowners.explained.what.path", "The path is longer than its owners are looked for.")
}

/// The owners of a file are who is asked to look at a change of it.
#[cfg(feature = "problem")]
pub(crate) const fn explained_means_unasked() -> Sentence<'static> {
    Sentence::plain("codeowners.explained.means.unasked", "No owners were looked for, so none were named.")
}

/// The limit is one the program sets on how much of a file it reads.
#[cfg(feature = "problem")]
pub(crate) const fn explained_todo_simpler() -> Sentence<'static> {
    Sentence::plain("codeowners.explained.todo.simpler", "Write fewer or simpler patterns, or raise the limit if the file is the one you meant.")
}

/// The repository is where the project's files are kept. The limit is one the program sets on how long a path is.
#[cfg(feature = "problem")]
pub(crate) const fn explained_todo_path() -> Sentence<'static> {
    Sentence::plain("codeowners.explained.todo.path", "Check that the path is one in the repository, or raise the limit if it is.")
}
