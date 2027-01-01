//! What this crate says to a person, each message a function of its arguments.
//!
//! Written from `messages/en.toml` by `lunarlight-catalog`, and never by hand: a test fails
//! where the two differ.

use lunarlight_said::{Message, Sentence, Whole};

/// The name is of an extension member of a problem document, and `_` is the character itself.
pub(crate) const fn member_name() -> Message<'static> {
    Message::plain(
        "problem.member.name",
        "the name of an extension member is not a letter and then letters, digits and `_`",
    )
}

/// The document is a problem document, which has members of its own, such as its title.
pub(crate) const fn member_reserved() -> Message<'static> {
    Message::plain(
        "problem.member.reserved",
        "the name of an extension member is one the document writes itself",
    )
}

/// Two extension members of one problem have the same name.
pub(crate) const fn member_repeated() -> Message<'static> {
    Message::plain(
        "problem.member.repeated",
        "the problem has an extension member of the name already",
    )
}

/// A problem holds a set number of extension members at most.
pub(crate) const fn member_too_many() -> Message<'static> {
    Message::plain(
        "problem.member.too_many",
        "the problem has as many extension members as it holds",
    )
}

/// The value is the text of the member, which has a most number of bytes.
pub(crate) const fn member_too_long() -> Message<'static> {
    Message::plain(
        "problem.member.too_long",
        "the value of an extension member is longer than one holds",
    )
}

/// The value is JSON with lists and objects within each other.
pub(crate) const fn member_too_deep() -> Message<'static> {
    Message::plain(
        "problem.member.too_deep",
        "the value of an extension member nests deeper than one holds",
    )
}

/// JSON is the name of a format and stays as it is.
pub(crate) const fn member_json() -> Message<'static> {
    Message::plain(
        "problem.member.json",
        "the value of an extension member is not one JSON value",
    )
}

/// Beside a problem that is shown once and came several times. It is never said for one time.
pub(crate) fn folded_times(times: impl Into<Whole>) -> Message<'static> {
    let times: Whole = times.into();
    let english = if times.is_one() {
        format!("this happened {times} time")
    } else {
        format!("this happened {times} times")
    };
    Message::new("problem.folded.times", english).public("times", times)
}

/// How a failure reads that was still there after it was tried again, the first attempt counted. There are at least two.
pub(crate) fn tried_still_failing(attempts: impl Into<Whole>) -> Message<'static> {
    let attempts: Whole = attempts.into();
    let english = format!("still failing after {attempts} attempts");
    Message::new("problem.tried.still_failing", english).public("attempts", attempts)
}

/// The code is one of an error, such as ACME-1, that is no longer declared.
#[cfg(feature = "index")]
pub(crate) fn index_removed(code: &str) -> Message<'_> {
    let english =
        format!("{code} was published and is gone; declare it again, and say when it was retired");
    Message::new("problem.index.removed", english).public("code", code)
}

/// The code is one of an error that had been withdrawn.
#[cfg(feature = "index")]
pub(crate) fn index_revived(code: &str) -> Message<'_> {
    let english =
        format!("{code} was retired and is raised again; give the problem a code of its own");
    Message::new("problem.index.revived", english).public("code", code)
}

/// The title and the docs are the texts published about the code.
#[cfg(feature = "index")]
pub(crate) fn index_reused(code: &str) -> Message<'_> {
    let english = format!(
        "{code} has another title and other docs than were published; give a new problem a code of its own, or reword one at a time"
    );
    Message::new("problem.index.reused", english).public("code", code)
}

/// Two problems were given one code.
#[cfg(feature = "index")]
pub(crate) fn index_twice(code: &str) -> Message<'_> {
    let english = format!("{code} is declared more than once; give each problem a code of its own");
    Message::new("problem.index.twice", english).public("code", code)
}

/// What was declared about the code breaks one of the rules named.
#[cfg(feature = "index")]
pub(crate) fn index_unexplained(code: &str) -> Message<'_> {
    let english = format!(
        "{code:?} explains nothing; a code is letters, digits, - and _, its status is from 400 to 599, its exit code from 1 to 125, and its title and docs are not blank"
    );
    Message::new("problem.index.unexplained", english).public("code", code)
}

/// The type is the URI that names the code, which a program that reads the problem keeps and matches.
#[cfg(feature = "index")]
pub(crate) fn index_moved(code: &str) -> Message<'_> {
    let english = format!(
        "{code} has another type than was published; keep the index where it was published, or give the problem a code of its own"
    );
    Message::new("problem.index.moved", english).public("code", code)
}

/// The status is the HTTP status the code is answered with, which a program that reads the problem acts on.
#[cfg(feature = "index")]
pub(crate) fn index_recast(code: &str) -> Message<'_> {
    let english = format!(
        "{code} is answered with another HTTP status than was published; give the problem a code of its own"
    );
    Message::new("problem.index.recast", english).public("code", code)
}

/// The type is the URI that names the code. It ends in # and the code in lower case, the heading of the code on the page of the index.
#[cfg(feature = "index")]
pub(crate) fn index_misplaced(code: &str) -> Message<'_> {
    let english = format!(
        "the type of {code:?} does not end in # and the code in lower case, where its heading is on the page"
    );
    Message::new("problem.index.misplaced", english).public("code", code)
}

/// The file is one a person keeps, such as JSON, XML or Markdown.
pub(crate) const fn file_unread() -> Sentence<'static> {
    Sentence::plain("problem.file.unread", "Nothing in the file was read.")
}

/// A change to the file was asked for and not made.
pub(crate) const fn file_unchanged() -> Sentence<'static> {
    Sentence::plain("problem.file.unchanged", "The file was left as it was.")
}

/// The sentence before it names the line.
pub(crate) const fn file_repair() -> Sentence<'static> {
    Sentence::plain(
        "problem.file.repair",
        "Check the file at that line, or ask for a copy that is whole.",
    )
}

/// The file is larger than the application takes.
pub(crate) const fn file_split() -> Sentence<'static> {
    Sentence::plain(
        "problem.file.split",
        "Check that it is the file you meant, and split it if it is.",
    )
}

/// One place is one part of the file, such as a single text in it.
pub(crate) const fn file_larger_read() -> Sentence<'static> {
    Sentence::plain(
        "problem.file.larger.read",
        "The file is larger in one place than this application reads.",
    )
}

/// One place is one part of the file, such as a single text in it. A change would have made it so large.
pub(crate) const fn file_larger_read_and_written() -> Sentence<'static> {
    Sentence::plain(
        "problem.file.larger.read_and_written",
        "The file is larger in one place than this application reads or writes.",
    )
}

/// The fault is a message of its own that says why, such as 'byte 9 is past the end of a text of 4 bytes'.
pub(crate) fn lines_place_what<'m>(fault: &'m Sentence<'m>) -> Sentence<'m> {
    let english = format!("The text has no such place: {fault}.");
    Sentence::new("problem.lines.place.what", english).public("fault", fault)
}

/// The place is in a text that was to be shown or edited.
pub(crate) const fn lines_place_means() -> Sentence<'static> {
    Sentence::plain(
        "problem.lines.place.means",
        "Nothing can be shown or changed there.",
    )
}

/// The place was found in an earlier state of the text.
pub(crate) const fn lines_place_todo() -> Sentence<'static> {
    Sentence::plain(
        "problem.lines.place.todo",
        "Ask for a place within the text as it is: it may have changed since the place was found.",
    )
}

/// The fault is a message of its own that says why, such as 'line 2: byte 2 is not UTF-8'.
pub(crate) fn lines_bytes_what<'m>(fault: &'m Sentence<'m>) -> Sentence<'m> {
    let english = format!("The bytes are not text that is read: {fault}.");
    Sentence::new("problem.lines.bytes.what", english).public("fault", fault)
}

/// It is the bytes that were not read.
pub(crate) const fn lines_bytes_means() -> Sentence<'static> {
    Sentence::plain("problem.lines.bytes.means", "Nothing of them was read.")
}

/// There were more bytes than are read.
pub(crate) const fn lines_bytes_todo_too_large() -> Sentence<'static> {
    Sentence::plain(
        "problem.lines.bytes.todo.too_large",
        "Send a shorter text, or raise the bound where a text this long is expected.",
    )
}

/// UTF-8 is the name of an encoding and stays as it is.
pub(crate) const fn lines_bytes_todo_other() -> Sentence<'static> {
    Sentence::plain(
        "problem.lines.bytes.todo.other",
        "Save the file as UTF-8, and send it again.",
    )
}

/// The program needs a secret, such as a password or a key, that was given nowhere.
pub(crate) const fn secret_missing_what() -> Sentence<'static> {
    Sentence::plain(
        "problem.secret.missing.what",
        "A secret this needs is not set.",
    )
}

/// The detail is the technical detail beside this text; the platform is where the program runs.
pub(crate) const fn secret_missing_todo() -> Sentence<'static> {
    Sentence::plain(
        "problem.secret.missing.todo",
        "Set the secret the detail names where this platform keeps its secrets.",
    )
}

/// What was asked for needs the secret.
pub(crate) const fn secret_needed() -> Sentence<'static> {
    Sentence::plain(
        "problem.secret.needed",
        "What needs it cannot be done without it.",
    )
}

/// The secret was found in more than one of the places it may be kept.
pub(crate) const fn secret_clashing_what() -> Sentence<'static> {
    Sentence::plain(
        "problem.secret.clashing.what",
        "A secret this needs is given more than one way.",
    )
}

/// The secret has several values, which may differ.
pub(crate) const fn secret_clashing_means() -> Sentence<'static> {
    Sentence::plain(
        "problem.secret.clashing.means",
        "Which value is meant is unclear, so none of them is used.",
    )
}

/// The detail is the technical detail beside this text, and names the places: two environment variables, a file and a store.
pub(crate) const fn secret_clashing_todo() -> Sentence<'static> {
    Sentence::plain(
        "problem.secret.clashing.todo",
        "Keep the secret in one of the places the detail names, and remove it from the others.",
    )
}

/// A secret may be kept in a file.
pub(crate) const fn secret_unreadable_what() -> Sentence<'static> {
    Sentence::plain(
        "problem.secret.unreadable.what",
        "The file that holds a secret this needs could not be read.",
    )
}

/// The file holds the secret, and the detail is the technical detail beside this text; the process is the program that reads the file.
pub(crate) const fn secret_unreadable_todo() -> Sentence<'static> {
    Sentence::plain(
        "problem.secret.unreadable.todo",
        "Check that the file the detail names exists and that this process may read it.",
    )
}

/// The secret store of the platform gave an error.
pub(crate) const fn secret_unavailable_what() -> Sentence<'static> {
    Sentence::plain(
        "problem.secret.unavailable.what",
        "A secret this needs could not be read where this platform keeps its secrets.",
    )
}

/// No second store was tried.
pub(crate) const fn secret_unavailable_means() -> Sentence<'static> {
    Sentence::plain(
        "problem.secret.unavailable.means",
        "What needs it cannot be done without it, and no other place was looked in for it.",
    )
}

/// The detail is the technical detail beside this text; the process is the program that reads the secret.
pub(crate) const fn secret_unavailable_todo() -> Sentence<'static> {
    Sentence::plain(
        "problem.secret.unavailable.todo",
        "Check that the secret store answers, and that this process may read the secret the detail names from it.",
    )
}

/// A secret can be bound to hosts, the only ones it may be sent to. One of the hosts is written wrong.
pub(crate) const fn secret_unbound_what() -> Sentence<'static> {
    Sentence::plain(
        "problem.secret.unbound.what",
        "A secret is bound to a host that is not a host name or an address on its own.",
    )
}

/// The secret cannot be used until its hosts are right.
pub(crate) const fn secret_unbound_means() -> Sentence<'static> {
    Sentence::plain(
        "problem.secret.unbound.means",
        "The secret is not bound, so nothing that needs it is sent.",
    )
}

/// `api.example` is an example of a host and stays as it is.
pub(crate) const fn secret_unbound_todo() -> Sentence<'static> {
    Sentence::plain(
        "problem.secret.unbound.todo",
        "Write each host as a name or an address alone, such as api.example, with no scheme, port, path or wildcard, as the detail says.",
    )
}

/// A request with the secret was to go out unencrypted, and was held back.
pub(crate) const fn secret_misdirected_plain() -> Sentence<'static> {
    Sentence::plain(
        "problem.secret.misdirected.plain",
        "A secret would have been sent over plain HTTP.",
    )
}

/// A secret can be bound to hosts, the only ones it may be sent to.
pub(crate) const fn secret_misdirected_elsewhere() -> Sentence<'static> {
    Sentence::plain(
        "problem.secret.misdirected.elsewhere",
        "A secret would have been sent to a host it is not bound to.",
    )
}

/// The request was held back before it left.
pub(crate) const fn secret_misdirected_means() -> Sentence<'static> {
    Sentence::plain(
        "problem.secret.misdirected.means",
        "The request was not sent, so the secret went nowhere.",
    )
}

/// The code is the program's own, which says where a secret may go.
pub(crate) const fn secret_misdirected_todo() -> Sentence<'static> {
    Sentence::plain(
        "problem.secret.misdirected.todo",
        "Check the URL the request was made for: a secret goes only to the hosts the code that reads it binds it to, over HTTPS unless that code takes plain HTTP.",
    )
}

/// Bytes with a set structure, such as a key or a certificate, were read.
#[cfg(feature = "bytes")]
pub(crate) const fn bytes_what() -> Sentence<'static> {
    Sentence::plain("problem.bytes.what", "Bytes could not be read.")
}

/// They were read as a structure they do not have.
#[cfg(feature = "bytes")]
pub(crate) const fn bytes_means() -> Sentence<'static> {
    Sentence::plain(
        "problem.bytes.means",
        "Nothing in them is read: they are not written as the structure they were read as.",
    )
}

/// There are bytes after the end of the structure.
#[cfg(feature = "bytes")]
pub(crate) const fn bytes_todo_trailing() -> Sentence<'static> {
    Sentence::plain(
        "problem.bytes.todo.trailing",
        "Send the structure alone, as its writer wrote it; a writer that adds bytes after it has a fault to mend.",
    )
}

/// The bytes end before the structure does.
#[cfg(feature = "bytes")]
pub(crate) const fn bytes_todo_other() -> Sentence<'static> {
    Sentence::plain(
        "problem.bytes.todo.other",
        "Send the structure whole, as its writer wrote it; bytes cut short on their way are sent again.",
    )
}

/// The bytes end before the structure does; a read names how many it takes.
#[cfg(feature = "bytes")]
pub(crate) const fn bytes_detail_short() -> Sentence<'static> {
    Sentence::plain(
        "problem.bytes.detail.short",
        "fewer bytes are left than a read names",
    )
}

/// There are bytes after the end of the structure.
#[cfg(feature = "bytes")]
pub(crate) const fn bytes_detail_trailing() -> Sentence<'static> {
    Sentence::plain(
        "problem.bytes.detail.trailing",
        "bytes are left after the end of the structure",
    )
}

/// CBOR is the name of a format and stays as it is.
#[cfg(feature = "cbor")]
pub(crate) const fn cbor_what() -> Sentence<'static> {
    Sentence::plain("problem.cbor.what", "CBOR could not be read.")
}

/// It passed a limit on its size, its depth or its number of items.
#[cfg(feature = "cbor")]
pub(crate) const fn cbor_means_larger() -> Sentence<'static> {
    Sentence::plain(
        "problem.cbor.means.larger",
        "Nothing in it is read: it is larger than is read here.",
    )
}

/// CTAP2 is the name of a standard and stays as it is.
#[cfg(feature = "cbor")]
pub(crate) const fn cbor_means_other() -> Sentence<'static> {
    Sentence::plain(
        "problem.cbor.means.other",
        "Nothing in it is read: CBOR is read in the one form CTAP2 writes it.",
    )
}

/// The limit is a setting of the program that reads.
#[cfg(feature = "cbor")]
pub(crate) const fn cbor_todo_larger() -> Sentence<'static> {
    Sentence::plain(
        "problem.cbor.todo.larger",
        "Send less, or raise the limit where the bytes are known to be this large.",
    )
}

/// The writer is the program that made the bytes.
#[cfg(feature = "cbor")]
pub(crate) const fn cbor_todo_other() -> Sentence<'static> {
    Sentence::plain(
        "problem.cbor.todo.other",
        "Send it as its writer wrote it, unchanged; a writer that wrote it so has a fault to mend.",
    )
}

/// A length of time was given that is no timeout.
#[cfg(feature = "clock")]
pub(crate) const fn clock_what() -> Sentence<'static> {
    Sentence::plain(
        "problem.clock.what",
        "A timeout could not be made for the time given.",
    )
}

/// The work that would have waited did not start.
#[cfg(feature = "clock")]
pub(crate) const fn clock_means() -> Sentence<'static> {
    Sentence::plain(
        "problem.clock.means",
        "Nothing was begun that would wait on it, so nothing was changed.",
    )
}

/// The ceiling is the longest timeout that is taken.
#[cfg(feature = "clock")]
pub(crate) const fn clock_todo() -> Sentence<'static> {
    Sentence::plain(
        "problem.clock.todo",
        "Give the timeout more than no time, and no more than the detail says where it names a ceiling.",
    )
}

/// A timeout of no time was given.
#[cfg(feature = "clock")]
pub(crate) const fn clock_detail_untimed() -> Sentence<'static> {
    Sentence::plain(
        "problem.clock.detail.untimed",
        "a timeout is more than no time",
    )
}

/// A timeout of more than the longest that is taken was given; ms stands for milliseconds.
#[cfg(feature = "clock")]
pub(crate) fn clock_detail_millis(most: impl Into<Whole>) -> Sentence<'static> {
    let most: Whole = most.into();
    let english = format!("a timeout is more than no time and at most {most} ms");
    Sentence::new("problem.clock.detail.millis", english).public("most", most)
}

/// A timeout of more than the longest that is taken was given. The longest is written as the program writes a length of time, such as 1.5µs, and stays as it is.
#[cfg(feature = "clock")]
pub(crate) fn clock_detail_lasting(most: &str) -> Sentence<'_> {
    let english = format!("a timeout is more than no time and at most {most}");
    Sentence::new("problem.clock.detail.lasting", english).public("most", most)
}

/// A pattern or a path was refused.
#[cfg(feature = "glob")]
pub(crate) const fn glob_what() -> Sentence<'static> {
    Sentence::plain("problem.glob.what", "A glob or a path could not be used.")
}

/// A path was to be made by filling in the pattern.
#[cfg(feature = "glob")]
pub(crate) const fn glob_means_unwritten() -> Sentence<'static> {
    Sentence::plain(
        "problem.glob.means.unwritten",
        "No path is written from it.",
    )
}

/// The pattern was to find paths.
#[cfg(feature = "glob")]
pub(crate) const fn glob_means_unmatched() -> Sentence<'static> {
    Sentence::plain("problem.glob.means.unmatched", "Nothing is matched by it.")
}

/// A wildcard is a part of the pattern, such as `*`, that takes any text.
#[cfg(feature = "glob")]
pub(crate) const fn glob_todo_fill() -> Sentence<'static> {
    Sentence::plain(
        "problem.glob.todo.fill",
        "Fill it from what a glob with the same wildcards, in the same order, took, or give each wildcard a text it takes.",
    )
}

/// A segment is what stands between two slashes of a path.
#[cfg(feature = "glob")]
pub(crate) const fn glob_todo_slash() -> Sentence<'static> {
    Sentence::plain(
        "problem.glob.todo.slash",
        "Give a wildcard within a segment a text without `/`, or read the glob over a name.",
    )
}

/// A slot is a named part of the pattern that is filled in.
#[cfg(feature = "glob")]
pub(crate) const fn glob_todo_slot_too_long() -> Sentence<'static> {
    Sentence::plain(
        "problem.glob.todo.slot_too_long",
        "Give the slot a shorter text, or read the glob within limits whose slot takes it.",
    )
}

/// The pattern or the path has more bytes than are read.
#[cfg(feature = "glob")]
pub(crate) const fn glob_todo_too_long() -> Sentence<'static> {
    Sentence::plain(
        "problem.glob.todo.too_long",
        "Write it shorter, match its paths with several globs, or read it within limits that take it.",
    )
}

/// A class is a set of characters in brackets, such as `[a-z]`.
#[cfg(feature = "glob")]
pub(crate) const fn glob_todo_unclosed() -> Sentence<'static> {
    Sentence::plain(
        "problem.glob.todo.unclosed",
        "Close each class with `]`, or write `\\[` where escapes are read for a bracket that stands for itself.",
    )
}

/// A class is a set of characters in brackets.
#[cfg(feature = "glob")]
pub(crate) const fn glob_todo_backward() -> Sentence<'static> {
    Sentence::plain(
        "problem.glob.todo.backward",
        "Write each range of a class from its lower end, as `[a-z]`.",
    )
}

/// What is in backquotes is how a slot is written, and stays as it is.
#[cfg(feature = "glob")]
pub(crate) const fn glob_todo_unknown_form() -> Sentence<'static> {
    Sentence::plain(
        "problem.glob.todo.unknown_form",
        "Write each slot as `{name}`, or as `{name:word}` for the whole run up to white space.",
    )
}

/// A segment is what stands between two slashes of a path.
#[cfg(feature = "glob")]
pub(crate) const fn glob_todo_other() -> Sentence<'static> {
    Sentence::plain(
        "problem.glob.todo.other",
        "Write it from its root down, its segments parted by `/`, with no `..` and no `\\`.",
    )
}

/// A domain name was given that breaks the rules of one.
#[cfg(feature = "idna")]
pub(crate) const fn idna_what() -> Sentence<'static> {
    Sentence::plain("problem.idna.what", "A domain name could not be read.")
}

/// The name is that of a host a request would go to, or that a rule names.
#[cfg(feature = "idna")]
pub(crate) const fn idna_means() -> Sentence<'static> {
    Sentence::plain(
        "problem.idna.means",
        "Nothing is sent to it or matched by it.",
    )
}

/// A label is a part of a domain name between two dots, and `xn--` begins one that is written in ASCII.
#[cfg(feature = "idna")]
pub(crate) const fn idna_todo_punycode() -> Sentence<'static> {
    Sentence::plain(
        "problem.idna.todo.punycode",
        "Write the label in its own script, or as the `xn--` its registry gave it.",
    )
}

/// A label is a part of a domain name between two dots.
#[cfg(feature = "idna")]
pub(crate) const fn idna_todo_length() -> Sentence<'static> {
    Sentence::plain(
        "problem.idna.todo.length",
        "Write each label in 1 to 63 bytes once it is in ASCII, and the name in at most 253.",
    )
}

/// A label is a part of a domain name between two dots, and a script how a language is written.
#[cfg(feature = "idna")]
pub(crate) const fn idna_todo_other() -> Sentence<'static> {
    Sentence::plain(
        "problem.idna.todo.other",
        "Write the name as it is registered, in letters, digits and hyphens of one script a label.",
    )
}

/// A text was given that is no address.
#[cfg(feature = "ip")]
pub(crate) const fn ip_what() -> Sentence<'static> {
    Sentence::plain(
        "problem.ip.what",
        "An IP address or range could not be read.",
    )
}

/// The address is in a list that others are compared with.
#[cfg(feature = "ip")]
pub(crate) const fn ip_means() -> Sentence<'static> {
    Sentence::plain("problem.ip.means", "Nothing is matched by it.")
}

/// The zone is what stands after `%` in an address such as `fe80::1%eth0`.
#[cfg(feature = "ip")]
pub(crate) const fn ip_todo_zone() -> Sentence<'static> {
    Sentence::plain(
        "problem.ip.todo.zone",
        "Leave out the `%` and the zone after it, or list the address on the link it names.",
    )
}

/// A range is written as its first address and a length, such as `10.0.0.0/8`.
#[cfg(feature = "ip")]
pub(crate) const fn ip_todo_host_bits() -> Sentence<'static> {
    Sentence::plain(
        "problem.ip.todo.host_bits",
        "Write the range from its first address, or write the one address alone.",
    )
}

/// The prefix is the number after the slash of a range, such as 8 of `10.0.0.0/8`.
#[cfg(feature = "ip")]
pub(crate) const fn ip_todo_prefix() -> Sentence<'static> {
    Sentence::plain(
        "problem.ip.todo.prefix",
        "Write the prefix as a whole number, at most 32 for IPv4 and 128 for IPv6.",
    )
}

/// IPv6 is sometimes written in brackets.
#[cfg(feature = "ip")]
pub(crate) const fn ip_todo_other() -> Sentence<'static> {
    Sentence::plain(
        "problem.ip.todo.other",
        "Write it as four numbers from 0 to 255 parted by dots, or as IPv6 without brackets.",
    )
}

/// More work asked for a lock at one moment than there is room for.
#[cfg(feature = "lock")]
pub(crate) const fn lock_what() -> Sentence<'static> {
    Sentence::plain(
        "problem.lock.what",
        "More keys were asked for at once than the lock keeps.",
    )
}

/// The work did not start.
#[cfg(feature = "lock")]
pub(crate) const fn lock_means() -> Sentence<'static> {
    Sentence::plain(
        "problem.lock.means",
        "The key was not kept, so the work it guards was not begun and nothing was changed.",
    )
}

/// The detail names the most keys there is room for.
#[cfg(feature = "lock")]
pub(crate) const fn lock_todo() -> Sentence<'static> {
    Sentence::plain(
        "problem.lock.todo",
        "Try again once other work is done, or give the lock room for more keys than the detail says it keeps.",
    )
}

/// More work asked for a lock at one moment than there is room for; the number is the most keys there is room for.
#[cfg(feature = "lock")]
pub(crate) fn lock_detail(most: impl Into<Whole>) -> Sentence<'static> {
    let most: Whole = most.into();
    let english = format!("no more keys are held or waited for at once than {most}");
    Sentence::new("problem.lock.detail", english).public("most", most)
}

/// The host is the machine or the platform the program runs on.
#[cfg(feature = "rand")]
pub(crate) const fn rand_what() -> Sentence<'static> {
    Sentence::plain("problem.rand.what", "This host gave no random bytes.")
}

/// A nonce is a value that is used once.
#[cfg(feature = "rand")]
pub(crate) const fn rand_means() -> Sentence<'static> {
    Sentence::plain(
        "problem.rand.means",
        "Nothing that has to be impossible to guess, such as a token, a key or a nonce, can be made.",
    )
}

/// The host is the machine or the platform the program runs on.
#[cfg(feature = "rand")]
pub(crate) const fn rand_todo() -> Sentence<'static> {
    Sentence::plain(
        "problem.rand.todo",
        "Check that this host has a source of random bytes, then try again.",
    )
}

/// A name was to be put around a text of a page, so that the text can be found again.
#[cfg(feature = "textmark")]
pub(crate) const fn textmark_what() -> Sentence<'static> {
    Sentence::plain(
        "problem.textmark.what",
        "A text could not be marked with its name.",
    )
}

/// The text goes to the page without its name.
#[cfg(feature = "textmark")]
pub(crate) const fn textmark_means() -> Sentence<'static> {
    Sentence::plain("problem.textmark.means", "The text carries no name.")
}

/// The name is any text, most often the key of a translation.
#[cfg(feature = "textmark")]
pub(crate) const fn textmark_todo_name() -> Sentence<'static> {
    Sentence::plain(
        "problem.textmark.todo.name",
        "Give it a name of at least one character.",
    )
}

/// The name is any text, most often the key of a translation.
#[cfg(feature = "textmark")]
pub(crate) const fn textmark_todo_shorter() -> Sentence<'static> {
    Sentence::plain(
        "problem.textmark.todo.shorter",
        "Give it a shorter name, such as a number that stands for the long one.",
    )
}

/// The parts are the pieces of the text that are marked, each by its first byte and the one after its last.
#[cfg(feature = "textmark")]
pub(crate) const fn textmark_todo_parts() -> Sentence<'static> {
    Sentence::plain(
        "problem.textmark.todo.parts",
        "Give the parts in their order, each within the text and between two characters.",
    )
}

/// A text was given that is no size, such as 1.5 GB.
#[cfg(feature = "units")]
pub(crate) const fn units_size_what() -> Sentence<'static> {
    Sentence::plain("problem.units.size.what", "A size could not be read.")
}

/// The symbols of the units stay as they are.
#[cfg(feature = "units")]
pub(crate) const fn units_size_todo_ambiguous() -> Sentence<'static> {
    Sentence::plain(
        "problem.units.size.todo.ambiguous",
        "Write the unit's symbol: kB, MB or GB for thousands, KiB, MiB or GiB for 1024s.",
    )
}

/// The symbols of the units stay as they are.
#[cfg(feature = "units")]
pub(crate) const fn units_size_todo_unit() -> Sentence<'static> {
    Sentence::plain(
        "problem.units.size.todo.unit",
        "Write the unit as one of B, kB, MB, GB, TB, PB, EB, KiB, MiB, GiB, TiB, PiB and EiB.",
    )
}

/// The symbol of the unit stays as it is.
#[cfg(feature = "units")]
pub(crate) const fn units_size_todo_too_large() -> Sentence<'static> {
    Sentence::plain(
        "problem.units.size.todo.too_large",
        "Write a size of at most 8 EiB less a byte.",
    )
}

/// The size came to a part of a byte.
#[cfg(feature = "units")]
pub(crate) const fn units_size_todo_partial_byte() -> Sentence<'static> {
    Sentence::plain(
        "problem.units.size.todo.partial_byte",
        "Write a whole number of bytes, or the size in a larger unit.",
    )
}

/// The example is written so whatever the language.
#[cfg(feature = "units")]
pub(crate) const fn units_size_todo_other() -> Sentence<'static> {
    Sentence::plain(
        "problem.units.size.todo.other",
        "Write a number, with a point and no comma for a fraction, then the unit, as 1.5 GB.",
    )
}

/// A text was given that is no length of time, such as 90m, and no rate, such as 120/m.
#[cfg(feature = "units")]
pub(crate) const fn units_time_what() -> Sentence<'static> {
    Sentence::plain(
        "problem.units.time.what",
        "A length of time or a rate could not be read.",
    )
}

/// The symbols of the units stay as they are.
#[cfg(feature = "units")]
pub(crate) const fn units_time_todo_unit() -> Sentence<'static> {
    Sentence::plain(
        "problem.units.time.todo.unit",
        "Write the unit as one of ms, s, m, h, d and w, in small letters: m is a minute.",
    )
}

/// It is the longest time that is counted.
#[cfg(feature = "units")]
pub(crate) const fn units_time_todo_too_large() -> Sentence<'static> {
    Sentence::plain(
        "problem.units.time.todo.too_large",
        "Write a length of time of at most 9007199254740991 milliseconds.",
    )
}

/// A rate is a count in a length of time, such as 120/m.
#[cfg(feature = "units")]
pub(crate) const fn units_time_todo_rate() -> Sentence<'static> {
    Sentence::plain(
        "problem.units.time.todo.rate",
        "Write a count from 1 to 4294967295, a slash and a unit, as 120/m.",
    )
}

/// The example is written so whatever the language.
#[cfg(feature = "units")]
pub(crate) const fn units_time_todo_other() -> Sentence<'static> {
    Sentence::plain(
        "problem.units.time.todo.other",
        "Write a whole number, with no point, then the unit, as 90m.",
    )
}

/// The size, the time or the rate was to be a limit.
#[cfg(feature = "units")]
pub(crate) const fn units_means() -> Sentence<'static> {
    Sentence::plain("problem.units.means", "Nothing is held to it.")
}
