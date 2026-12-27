//! What this crate says to a person, each message a function of its arguments.
//!
//! Written from `messages/en.toml` by `lunarlight-check messages --write`, and never by hand: a test
//! fails where the two differ.

use lunarlight_said::{Message, Sentence, Whole};

/// The name is of an extension member of a problem document, and `_` is the character itself.
///
/// `problem.member.name`
pub(crate) const fn member_name() -> Message<'static> {
    Message::plain("problem.member.name", "the name of an extension member is not a letter and then letters, digits and `_`")
}

/// The document is a problem document, which has members of its own, such as its title.
///
/// `problem.member.reserved`
pub(crate) const fn member_reserved() -> Message<'static> {
    Message::plain("problem.member.reserved", "the name of an extension member is one the document writes itself")
}

/// Two extension members of one problem have the same name.
///
/// `problem.member.repeated`
pub(crate) const fn member_repeated() -> Message<'static> {
    Message::plain("problem.member.repeated", "the problem has an extension member of the name already")
}

/// A problem holds a set number of extension members at most.
///
/// `problem.member.too_many`
pub(crate) const fn member_too_many() -> Message<'static> {
    Message::plain("problem.member.too_many", "the problem has as many extension members as it holds")
}

/// The value is the text of the member, which has a most number of bytes.
///
/// `problem.member.too_long`
pub(crate) const fn member_too_long() -> Message<'static> {
    Message::plain("problem.member.too_long", "the value of an extension member is longer than one holds")
}

/// The value is JSON with lists and objects within each other.
///
/// `problem.member.too_deep`
pub(crate) const fn member_too_deep() -> Message<'static> {
    Message::plain("problem.member.too_deep", "the value of an extension member nests deeper than one holds")
}

/// JSON is the name of a format and stays as it is.
///
/// `problem.member.json`
pub(crate) const fn member_json() -> Message<'static> {
    Message::plain("problem.member.json", "the value of an extension member is not one JSON value")
}

/// Beside a problem that is shown once and came several times. It is never said for one time.
///
/// `problem.folded.times`
pub(crate) fn folded_times(times: impl Into<Whole>) -> Message<'static> {
    let times: Whole = times.into();
    let english = if times.is_one() {
        format!("this happened {times} time")
    } else {
        format!("this happened {times} times")
    };
    Message::new("problem.folded.times", english)
        .public("times", times)
}

/// How a failure reads that was still there after it was tried again, the first attempt counted. There are at least two.
///
/// `problem.tried.still_failing`
pub(crate) fn tried_still_failing(attempts: impl Into<Whole>) -> Message<'static> {
    let attempts: Whole = attempts.into();
    let english = format!("still failing after {attempts} attempts");
    Message::new("problem.tried.still_failing", english)
        .public("attempts", attempts)
}

/// The code is one of an error, such as ACME-1, that is no longer declared.
///
/// `problem.index.removed`
#[cfg(feature = "index")]
pub(crate) fn index_removed(code: &str) -> Message<'_> {
    let english = format!("{code} was published and is gone; declare it again, and say when it was retired");
    Message::new("problem.index.removed", english)
        .public("code", code)
}

/// The code is one of an error that had been withdrawn.
///
/// `problem.index.revived`
#[cfg(feature = "index")]
pub(crate) fn index_revived(code: &str) -> Message<'_> {
    let english = format!("{code} was retired and is raised again; give the problem a code of its own");
    Message::new("problem.index.revived", english)
        .public("code", code)
}

/// The title and the docs are the texts published about the code.
///
/// `problem.index.reused`
#[cfg(feature = "index")]
pub(crate) fn index_reused(code: &str) -> Message<'_> {
    let english = format!("{code} has another title and other docs than were published; give a new problem a code of its own, or reword one at a time");
    Message::new("problem.index.reused", english)
        .public("code", code)
}

/// Two problems were given one code.
///
/// `problem.index.twice`
#[cfg(feature = "index")]
pub(crate) fn index_twice(code: &str) -> Message<'_> {
    let english = format!("{code} is declared more than once; give each problem a code of its own");
    Message::new("problem.index.twice", english)
        .public("code", code)
}

/// What was declared about the code breaks one of the rules named.
///
/// `problem.index.unexplained`
#[cfg(feature = "index")]
pub(crate) fn index_unexplained(code: &str) -> Message<'_> {
    let english = format!("{code:?} explains nothing; a code is letters, digits, - and _, its status is from 400 to 599, its exit code from 1 to 125, and its title and docs are not blank");
    Message::new("problem.index.unexplained", english)
        .public("code", code)
}

/// The file is one a person keeps, such as JSON, XML or Markdown.
///
/// `problem.file.unread`
pub(crate) const fn file_unread() -> Sentence<'static> {
    Sentence::plain("problem.file.unread", "Nothing in the file was read.")
}

/// A change to the file was asked for and not made.
///
/// `problem.file.unchanged`
pub(crate) const fn file_unchanged() -> Sentence<'static> {
    Sentence::plain("problem.file.unchanged", "The file was left as it was.")
}

/// The sentence before it names the line.
///
/// `problem.file.repair`
pub(crate) const fn file_repair() -> Sentence<'static> {
    Sentence::plain("problem.file.repair", "Check the file at that line, or ask for a copy that is whole.")
}

/// The file is larger than the application takes.
///
/// `problem.file.split`
pub(crate) const fn file_split() -> Sentence<'static> {
    Sentence::plain("problem.file.split", "Check that it is the file you meant, and split it if it is.")
}

/// One place is one part of the file, such as a single text in it.
///
/// `problem.file.larger.read`
pub(crate) const fn file_larger_read() -> Sentence<'static> {
    Sentence::plain("problem.file.larger.read", "The file is larger in one place than this application reads.")
}

/// One place is one part of the file, such as a single text in it. A change would have made it so large.
///
/// `problem.file.larger.read_and_written`
pub(crate) const fn file_larger_read_and_written() -> Sentence<'static> {
    Sentence::plain("problem.file.larger.read_and_written", "The file is larger in one place than this application reads or writes.")
}

/// The fault is a message of its own that says why, such as 'byte 9 is past the end of a text of 4 bytes'.
///
/// `problem.lines.place.what`
pub(crate) fn lines_place_what<'m>(fault: &'m Sentence<'m>) -> Sentence<'m> {
    let english = format!("The text has no such place: {fault}.");
    Sentence::new("problem.lines.place.what", english)
        .public("fault", fault)
}

/// The place is in a text that was to be shown or edited.
///
/// `problem.lines.place.means`
pub(crate) const fn lines_place_means() -> Sentence<'static> {
    Sentence::plain("problem.lines.place.means", "Nothing can be shown or changed there.")
}

/// The place was found in an earlier state of the text.
///
/// `problem.lines.place.todo`
pub(crate) const fn lines_place_todo() -> Sentence<'static> {
    Sentence::plain("problem.lines.place.todo", "Ask for a place within the text as it is: it may have changed since the place was found.")
}

/// The fault is a message of its own that says why, such as 'line 2: byte 2 is not UTF-8'.
///
/// `problem.lines.bytes.what`
pub(crate) fn lines_bytes_what<'m>(fault: &'m Sentence<'m>) -> Sentence<'m> {
    let english = format!("The bytes are not text that is read: {fault}.");
    Sentence::new("problem.lines.bytes.what", english)
        .public("fault", fault)
}

/// It is the bytes that were not read.
///
/// `problem.lines.bytes.means`
pub(crate) const fn lines_bytes_means() -> Sentence<'static> {
    Sentence::plain("problem.lines.bytes.means", "Nothing of them was read.")
}

/// There were more bytes than are read.
///
/// `problem.lines.bytes.todo.too_large`
pub(crate) const fn lines_bytes_todo_too_large() -> Sentence<'static> {
    Sentence::plain("problem.lines.bytes.todo.too_large", "Send a shorter text, or raise the bound where a text this long is expected.")
}

/// UTF-8 is the name of an encoding and stays as it is.
///
/// `problem.lines.bytes.todo.other`
pub(crate) const fn lines_bytes_todo_other() -> Sentence<'static> {
    Sentence::plain("problem.lines.bytes.todo.other", "Save the file as UTF-8, and send it again.")
}

/// The name is that of a secret, such as `SMTP_LOGIN`.
///
/// `problem.secret.missing.what`
pub(crate) fn secret_missing_what(name: &str) -> Sentence<'_> {
    let english = format!("No secret is named {name}.");
    Sentence::new("problem.secret.missing.what", english)
        .public("name", name)
}

/// The platform is where the program runs.
///
/// `problem.secret.missing.todo`
pub(crate) fn secret_missing_todo(name: &str) -> Sentence<'_> {
    let english = format!("Set {name} where this platform keeps its secrets.");
    Sentence::new("problem.secret.missing.todo", english)
        .public("name", name)
}

/// What was asked for needs the secret.
///
/// `problem.secret.needed`
pub(crate) const fn secret_needed() -> Sentence<'static> {
    Sentence::plain("problem.secret.needed", "What needs it cannot be done without it.")
}

/// The secret was found in more than one of the places it may be kept.
///
/// `problem.secret.clashing.what`
pub(crate) fn secret_clashing_what(name: &str) -> Sentence<'_> {
    let english = format!("The secret {name} is given more than one way.");
    Sentence::new("problem.secret.clashing.what", english)
        .public("name", name)
}

/// The secret has several values, which may differ.
///
/// `problem.secret.clashing.means`
pub(crate) const fn secret_clashing_means() -> Sentence<'static> {
    Sentence::plain("problem.secret.clashing.means", "Which value is meant is unclear, so none of them is used.")
}

/// The four are the places a secret may be kept: two environment variables, a file and a store.
///
/// `problem.secret.clashing.todo`
pub(crate) fn secret_clashing_todo(name: &str) -> Sentence<'_> {
    let english = format!("Keep one of {name}, {name}_FILE, the file in the secrets directory and the one in the secret store, and remove the others.");
    Sentence::new("problem.secret.clashing.todo", english)
        .public("name", name)
}

/// A secret may be kept in a file.
///
/// `problem.secret.unreadable.what`
pub(crate) fn secret_unreadable_what(name: &str) -> Sentence<'_> {
    let english = format!("The file that holds the secret {name} could not be read.");
    Sentence::new("problem.secret.unreadable.what", english)
        .public("name", name)
}

/// The file holds the secret, and the detail is the technical detail beside this text; the process is the program that reads the file.
///
/// `problem.secret.unreadable.todo`
pub(crate) const fn secret_unreadable_todo() -> Sentence<'static> {
    Sentence::plain("problem.secret.unreadable.todo", "Check that the file the detail names exists and that this process may read it.")
}

/// The secret store of the platform gave an error.
///
/// `problem.secret.unavailable.what`
pub(crate) fn secret_unavailable_what(name: &str) -> Sentence<'_> {
    let english = format!("The secret {name} could not be read where this platform keeps its secrets.");
    Sentence::new("problem.secret.unavailable.what", english)
        .public("name", name)
}

/// No second store was tried.
///
/// `problem.secret.unavailable.means`
pub(crate) const fn secret_unavailable_means() -> Sentence<'static> {
    Sentence::plain("problem.secret.unavailable.means", "What needs it cannot be done without it, and no other place was looked in for it.")
}

/// The process is the program that reads the secret.
///
/// `problem.secret.unavailable.todo`
pub(crate) fn secret_unavailable_todo(name: &str) -> Sentence<'_> {
    let english = format!("Check that the secret store answers, and that this process may read {name} from it.");
    Sentence::new("problem.secret.unavailable.todo", english)
        .public("name", name)
}

/// A secret can be bound to hosts, the only ones it may be sent to. One of the hosts is written wrong.
///
/// `problem.secret.unbound.what`
pub(crate) const fn secret_unbound_what() -> Sentence<'static> {
    Sentence::plain("problem.secret.unbound.what", "A secret is bound to a host that is not a host name or an address on its own.")
}

/// The secret cannot be used until its hosts are right.
///
/// `problem.secret.unbound.means`
pub(crate) const fn secret_unbound_means() -> Sentence<'static> {
    Sentence::plain("problem.secret.unbound.means", "The secret is not bound, so nothing that needs it is sent.")
}

/// `api.example` is an example of a host and stays as it is.
///
/// `problem.secret.unbound.todo`
pub(crate) const fn secret_unbound_todo() -> Sentence<'static> {
    Sentence::plain("problem.secret.unbound.todo", "Write each host as a name or an address alone, such as api.example, with no scheme, port, path or wildcard, as the detail says.")
}

/// A request with the secret was to go out unencrypted, and was held back.
///
/// `problem.secret.misdirected.plain`
pub(crate) fn secret_misdirected_plain(name: &str) -> Sentence<'_> {
    let english = format!("The secret {name} would have been sent over plain HTTP.");
    Sentence::new("problem.secret.misdirected.plain", english)
        .public("name", name)
}

/// As the one with a name, for a secret that has none.
///
/// `problem.secret.misdirected.plain_unnamed`
pub(crate) const fn secret_misdirected_plain_unnamed() -> Sentence<'static> {
    Sentence::plain("problem.secret.misdirected.plain_unnamed", "A secret would have been sent over plain HTTP.")
}

/// A secret can be bound to hosts, the only ones it may be sent to.
///
/// `problem.secret.misdirected.elsewhere`
pub(crate) fn secret_misdirected_elsewhere(name: &str) -> Sentence<'_> {
    let english = format!("The secret {name} would have been sent to a host it is not bound to.");
    Sentence::new("problem.secret.misdirected.elsewhere", english)
        .public("name", name)
}

/// As the one with a name, for a secret that has none.
///
/// `problem.secret.misdirected.elsewhere_unnamed`
pub(crate) const fn secret_misdirected_elsewhere_unnamed() -> Sentence<'static> {
    Sentence::plain("problem.secret.misdirected.elsewhere_unnamed", "A secret would have been sent to a host it is not bound to.")
}

/// The request was held back before it left.
///
/// `problem.secret.misdirected.means`
pub(crate) const fn secret_misdirected_means() -> Sentence<'static> {
    Sentence::plain("problem.secret.misdirected.means", "The request was not sent, so the secret went nowhere.")
}

/// The code is the program's own, which says where a secret may go.
///
/// `problem.secret.misdirected.todo`
pub(crate) const fn secret_misdirected_todo() -> Sentence<'static> {
    Sentence::plain("problem.secret.misdirected.todo", "Check the URL the request was made for: a secret goes only to the hosts the code that reads it binds it to, over HTTPS unless that code takes plain HTTP.")
}

/// Bytes with a set structure, such as a key or a certificate, were read.
///
/// `problem.bytes.what`
#[cfg(feature = "bytes")]
pub(crate) const fn bytes_what() -> Sentence<'static> {
    Sentence::plain("problem.bytes.what", "Bytes could not be read.")
}

/// They were read as a structure they do not have.
///
/// `problem.bytes.means`
#[cfg(feature = "bytes")]
pub(crate) const fn bytes_means() -> Sentence<'static> {
    Sentence::plain("problem.bytes.means", "Nothing in them is read: they are not written as the structure they were read as.")
}

/// There are bytes after the end of the structure.
///
/// `problem.bytes.todo.trailing`
#[cfg(feature = "bytes")]
pub(crate) const fn bytes_todo_trailing() -> Sentence<'static> {
    Sentence::plain("problem.bytes.todo.trailing", "Send the structure alone, as its writer wrote it; a writer that adds bytes after it has a fault to mend.")
}

/// The bytes end before the structure does.
///
/// `problem.bytes.todo.other`
#[cfg(feature = "bytes")]
pub(crate) const fn bytes_todo_other() -> Sentence<'static> {
    Sentence::plain("problem.bytes.todo.other", "Send the structure whole, as its writer wrote it; bytes cut short on their way are sent again.")
}

/// CBOR is the name of a format and stays as it is.
///
/// `problem.cbor.what`
#[cfg(feature = "cbor")]
pub(crate) const fn cbor_what() -> Sentence<'static> {
    Sentence::plain("problem.cbor.what", "CBOR could not be read.")
}

/// It passed a limit on its size, its depth or its number of items.
///
/// `problem.cbor.means.larger`
#[cfg(feature = "cbor")]
pub(crate) const fn cbor_means_larger() -> Sentence<'static> {
    Sentence::plain("problem.cbor.means.larger", "Nothing in it is read: it is larger than is read here.")
}

/// CTAP2 is the name of a standard and stays as it is.
///
/// `problem.cbor.means.other`
#[cfg(feature = "cbor")]
pub(crate) const fn cbor_means_other() -> Sentence<'static> {
    Sentence::plain("problem.cbor.means.other", "Nothing in it is read: CBOR is read in the one form CTAP2 writes it.")
}

/// The limit is a setting of the program that reads.
///
/// `problem.cbor.todo.larger`
#[cfg(feature = "cbor")]
pub(crate) const fn cbor_todo_larger() -> Sentence<'static> {
    Sentence::plain("problem.cbor.todo.larger", "Send less, or raise the limit where the bytes are known to be this large.")
}

/// The writer is the program that made the bytes.
///
/// `problem.cbor.todo.other`
#[cfg(feature = "cbor")]
pub(crate) const fn cbor_todo_other() -> Sentence<'static> {
    Sentence::plain("problem.cbor.todo.other", "Send it as its writer wrote it, unchanged; a writer that wrote it so has a fault to mend.")
}

/// A length of time was given that is no timeout.
///
/// `problem.clock.what`
#[cfg(feature = "clock")]
pub(crate) const fn clock_what() -> Sentence<'static> {
    Sentence::plain("problem.clock.what", "A timeout could not be made for the time given.")
}

/// The work that would have waited did not start.
///
/// `problem.clock.means`
#[cfg(feature = "clock")]
pub(crate) const fn clock_means() -> Sentence<'static> {
    Sentence::plain("problem.clock.means", "Nothing was begun that would wait on it, so nothing was changed.")
}

/// The ceiling is the longest timeout that is taken.
///
/// `problem.clock.todo`
#[cfg(feature = "clock")]
pub(crate) const fn clock_todo() -> Sentence<'static> {
    Sentence::plain("problem.clock.todo", "Give the timeout more than no time, and no more than the detail says where it names a ceiling.")
}

/// A pattern or a path was refused.
///
/// `problem.glob.what`
#[cfg(feature = "glob")]
pub(crate) const fn glob_what() -> Sentence<'static> {
    Sentence::plain("problem.glob.what", "A glob or a path could not be used.")
}

/// A path was to be made by filling in the pattern.
///
/// `problem.glob.means.unwritten`
#[cfg(feature = "glob")]
pub(crate) const fn glob_means_unwritten() -> Sentence<'static> {
    Sentence::plain("problem.glob.means.unwritten", "No path is written from it.")
}

/// The pattern was to find paths.
///
/// `problem.glob.means.unmatched`
#[cfg(feature = "glob")]
pub(crate) const fn glob_means_unmatched() -> Sentence<'static> {
    Sentence::plain("problem.glob.means.unmatched", "Nothing is matched by it.")
}

/// A wildcard is a part of the pattern, such as `*`, that takes any text.
///
/// `problem.glob.todo.fill`
#[cfg(feature = "glob")]
pub(crate) const fn glob_todo_fill() -> Sentence<'static> {
    Sentence::plain("problem.glob.todo.fill", "Fill it from what a glob with the same wildcards, in the same order, took, or give each wildcard a text it takes.")
}

/// A segment is what stands between two slashes of a path.
///
/// `problem.glob.todo.slash`
#[cfg(feature = "glob")]
pub(crate) const fn glob_todo_slash() -> Sentence<'static> {
    Sentence::plain("problem.glob.todo.slash", "Give a wildcard within a segment a text without `/`, or read the glob over a name.")
}

/// A slot is a named part of the pattern that is filled in.
///
/// `problem.glob.todo.slot_too_long`
#[cfg(feature = "glob")]
pub(crate) const fn glob_todo_slot_too_long() -> Sentence<'static> {
    Sentence::plain("problem.glob.todo.slot_too_long", "Give the slot a shorter text, or read the glob within limits whose slot takes it.")
}

/// The pattern or the path has more bytes than are read.
///
/// `problem.glob.todo.too_long`
#[cfg(feature = "glob")]
pub(crate) const fn glob_todo_too_long() -> Sentence<'static> {
    Sentence::plain("problem.glob.todo.too_long", "Write it shorter, match its paths with several globs, or read it within limits that take it.")
}

/// A class is a set of characters in brackets, such as `[a-z]`.
///
/// `problem.glob.todo.unclosed`
#[cfg(feature = "glob")]
pub(crate) const fn glob_todo_unclosed() -> Sentence<'static> {
    Sentence::plain("problem.glob.todo.unclosed", "Close each class with `]`, or write `\\[` where escapes are read for a bracket that stands for itself.")
}

/// A class is a set of characters in brackets.
///
/// `problem.glob.todo.backward`
#[cfg(feature = "glob")]
pub(crate) const fn glob_todo_backward() -> Sentence<'static> {
    Sentence::plain("problem.glob.todo.backward", "Write each range of a class from its lower end, as `[a-z]`.")
}

/// What is in backquotes is how a slot is written, and stays as it is.
///
/// `problem.glob.todo.unknown_form`
#[cfg(feature = "glob")]
pub(crate) const fn glob_todo_unknown_form() -> Sentence<'static> {
    Sentence::plain("problem.glob.todo.unknown_form", "Write each slot as `{name}`, or as `{name:word}` for the whole run up to white space.")
}

/// A segment is what stands between two slashes of a path.
///
/// `problem.glob.todo.other`
#[cfg(feature = "glob")]
pub(crate) const fn glob_todo_other() -> Sentence<'static> {
    Sentence::plain("problem.glob.todo.other", "Write it from its root down, its segments parted by `/`, with no `..` and no `\\`.")
}

/// A domain name was given that breaks the rules of one.
///
/// `problem.idna.what`
#[cfg(feature = "idna")]
pub(crate) const fn idna_what() -> Sentence<'static> {
    Sentence::plain("problem.idna.what", "A domain name could not be read.")
}

/// The name is that of a host a request would go to, or that a rule names.
///
/// `problem.idna.means`
#[cfg(feature = "idna")]
pub(crate) const fn idna_means() -> Sentence<'static> {
    Sentence::plain("problem.idna.means", "Nothing is sent to it or matched by it.")
}

/// A label is a part of a domain name between two dots, and `xn--` begins one that is written in ASCII.
///
/// `problem.idna.todo.punycode`
#[cfg(feature = "idna")]
pub(crate) const fn idna_todo_punycode() -> Sentence<'static> {
    Sentence::plain("problem.idna.todo.punycode", "Write the label in its own script, or as the `xn--` its registry gave it.")
}

/// A label is a part of a domain name between two dots.
///
/// `problem.idna.todo.length`
#[cfg(feature = "idna")]
pub(crate) const fn idna_todo_length() -> Sentence<'static> {
    Sentence::plain("problem.idna.todo.length", "Write each label in 1 to 63 bytes once it is in ASCII, and the name in at most 253.")
}

/// A label is a part of a domain name between two dots, and a script how a language is written.
///
/// `problem.idna.todo.other`
#[cfg(feature = "idna")]
pub(crate) const fn idna_todo_other() -> Sentence<'static> {
    Sentence::plain("problem.idna.todo.other", "Write the name as it is registered, in letters, digits and hyphens of one script a label.")
}

/// A text was given that is no address.
///
/// `problem.ip.what`
#[cfg(feature = "ip")]
pub(crate) const fn ip_what() -> Sentence<'static> {
    Sentence::plain("problem.ip.what", "An IP address or range could not be read.")
}

/// The address is in a list that others are compared with.
///
/// `problem.ip.means`
#[cfg(feature = "ip")]
pub(crate) const fn ip_means() -> Sentence<'static> {
    Sentence::plain("problem.ip.means", "Nothing is matched by it.")
}

/// The zone is what stands after `%` in an address such as `fe80::1%eth0`.
///
/// `problem.ip.todo.zone`
#[cfg(feature = "ip")]
pub(crate) const fn ip_todo_zone() -> Sentence<'static> {
    Sentence::plain("problem.ip.todo.zone", "Leave out the `%` and the zone after it, or list the address on the link it names.")
}

/// A range is written as its first address and a length, such as `10.0.0.0/8`.
///
/// `problem.ip.todo.host_bits`
#[cfg(feature = "ip")]
pub(crate) const fn ip_todo_host_bits() -> Sentence<'static> {
    Sentence::plain("problem.ip.todo.host_bits", "Write the range from its first address, or write the one address alone.")
}

/// The prefix is the number after the slash of a range, such as 8 of `10.0.0.0/8`.
///
/// `problem.ip.todo.prefix`
#[cfg(feature = "ip")]
pub(crate) const fn ip_todo_prefix() -> Sentence<'static> {
    Sentence::plain("problem.ip.todo.prefix", "Write the prefix as a whole number, at most 32 for IPv4 and 128 for IPv6.")
}

/// IPv6 is sometimes written in brackets.
///
/// `problem.ip.todo.other`
#[cfg(feature = "ip")]
pub(crate) const fn ip_todo_other() -> Sentence<'static> {
    Sentence::plain("problem.ip.todo.other", "Write it as four numbers from 0 to 255 parted by dots, or as IPv6 without brackets.")
}

/// More work asked for a lock at one moment than there is room for.
///
/// `problem.lock.what`
#[cfg(feature = "lock")]
pub(crate) const fn lock_what() -> Sentence<'static> {
    Sentence::plain("problem.lock.what", "More keys were asked for at once than the lock keeps.")
}

/// The work did not start.
///
/// `problem.lock.means`
#[cfg(feature = "lock")]
pub(crate) const fn lock_means() -> Sentence<'static> {
    Sentence::plain("problem.lock.means", "The key was not kept, so the work it guards was not begun and nothing was changed.")
}

/// The detail names the most keys there is room for.
///
/// `problem.lock.todo`
#[cfg(feature = "lock")]
pub(crate) const fn lock_todo() -> Sentence<'static> {
    Sentence::plain("problem.lock.todo", "Try again once other work is done, or give the lock room for more keys than the detail says it keeps.")
}

/// The host is the machine or the platform the program runs on.
///
/// `problem.rand.what`
#[cfg(feature = "rand")]
pub(crate) const fn rand_what() -> Sentence<'static> {
    Sentence::plain("problem.rand.what", "This host gave no random bytes.")
}

/// A nonce is a value that is used once.
///
/// `problem.rand.means`
#[cfg(feature = "rand")]
pub(crate) const fn rand_means() -> Sentence<'static> {
    Sentence::plain("problem.rand.means", "Nothing that has to be impossible to guess, such as a token, a key or a nonce, can be made.")
}

/// The host is the machine or the platform the program runs on.
///
/// `problem.rand.todo`
#[cfg(feature = "rand")]
pub(crate) const fn rand_todo() -> Sentence<'static> {
    Sentence::plain("problem.rand.todo", "Check that this host has a source of random bytes, then try again.")
}

/// A text was given that is no size, such as 1.5 GB.
///
/// `problem.units.size.what`
#[cfg(feature = "units")]
pub(crate) const fn units_size_what() -> Sentence<'static> {
    Sentence::plain("problem.units.size.what", "A size could not be read.")
}

/// The symbols of the units stay as they are.
///
/// `problem.units.size.todo.ambiguous`
#[cfg(feature = "units")]
pub(crate) const fn units_size_todo_ambiguous() -> Sentence<'static> {
    Sentence::plain("problem.units.size.todo.ambiguous", "Write the unit's symbol: kB, MB or GB for thousands, KiB, MiB or GiB for 1024s.")
}

/// The symbols of the units stay as they are.
///
/// `problem.units.size.todo.unit`
#[cfg(feature = "units")]
pub(crate) const fn units_size_todo_unit() -> Sentence<'static> {
    Sentence::plain("problem.units.size.todo.unit", "Write the unit as one of B, kB, MB, GB, TB, PB, EB, KiB, MiB, GiB, TiB, PiB and EiB.")
}

/// The symbol of the unit stays as it is.
///
/// `problem.units.size.todo.too_large`
#[cfg(feature = "units")]
pub(crate) const fn units_size_todo_too_large() -> Sentence<'static> {
    Sentence::plain("problem.units.size.todo.too_large", "Write a size of at most 8 EiB less a byte.")
}

/// The size came to a part of a byte.
///
/// `problem.units.size.todo.partial_byte`
#[cfg(feature = "units")]
pub(crate) const fn units_size_todo_partial_byte() -> Sentence<'static> {
    Sentence::plain("problem.units.size.todo.partial_byte", "Write a whole number of bytes, or the size in a larger unit.")
}

/// The example is written so whatever the language.
///
/// `problem.units.size.todo.other`
#[cfg(feature = "units")]
pub(crate) const fn units_size_todo_other() -> Sentence<'static> {
    Sentence::plain("problem.units.size.todo.other", "Write a number, with a point and no comma for a fraction, then the unit, as 1.5 GB.")
}

/// A text was given that is no length of time, such as 90m, and no rate, such as 120/m.
///
/// `problem.units.time.what`
#[cfg(feature = "units")]
pub(crate) const fn units_time_what() -> Sentence<'static> {
    Sentence::plain("problem.units.time.what", "A length of time or a rate could not be read.")
}

/// The symbols of the units stay as they are.
///
/// `problem.units.time.todo.unit`
#[cfg(feature = "units")]
pub(crate) const fn units_time_todo_unit() -> Sentence<'static> {
    Sentence::plain("problem.units.time.todo.unit", "Write the unit as one of ms, s, m, h, d and w, in small letters: m is a minute.")
}

/// It is the longest time that is counted.
///
/// `problem.units.time.todo.too_large`
#[cfg(feature = "units")]
pub(crate) const fn units_time_todo_too_large() -> Sentence<'static> {
    Sentence::plain("problem.units.time.todo.too_large", "Write a length of time of at most 9007199254740991 milliseconds.")
}

/// A rate is a count in a length of time, such as 120/m.
///
/// `problem.units.time.todo.rate`
#[cfg(feature = "units")]
pub(crate) const fn units_time_todo_rate() -> Sentence<'static> {
    Sentence::plain("problem.units.time.todo.rate", "Write a count from 1 to 4294967295, a slash and a unit, as 120/m.")
}

/// The example is written so whatever the language.
///
/// `problem.units.time.todo.other`
#[cfg(feature = "units")]
pub(crate) const fn units_time_todo_other() -> Sentence<'static> {
    Sentence::plain("problem.units.time.todo.other", "Write a whole number, with no point, then the unit, as 90m.")
}

/// The size, the time or the rate was to be a limit.
///
/// `problem.units.means`
#[cfg(feature = "units")]
pub(crate) const fn units_means() -> Sentence<'static> {
    Sentence::plain("problem.units.means", "Nothing is held to it.")
}
