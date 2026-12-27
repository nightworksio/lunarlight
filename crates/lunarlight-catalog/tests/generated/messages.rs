//! What this crate says to a person, each message a function of its arguments.
//!
//! Written from `messages/en.toml` by `lunarlight-check messages --write`, and never by hand: a test
//! fails where the two differ.

use lunarlight_said::{ByteSize, Decimal, Instant, Lasting, List, Message, Name, Says, Sentence, Whole};

/// Said on the door.
///
/// `acme.plain.closed`
pub(crate) const fn plain_closed() -> Message<'static> {
    Message::plain("acme.plain.closed", "it's {closed}: \"until\" `eight` ${soon} \\")
}

/// Two lines of note.
/// The second.
///
/// `acme.plain.literal`
pub(crate) const fn plain_literal() -> Message<'static> {
    Message::plain("acme.plain.literal", "a literal stands")
}

/// An argument of each kind that is a text or some of them.
///
/// `acme.value.words`
pub(crate) fn value_words<'m>(text: &'m str, quoted: &'m str, list: List<'m>, name: Name, because: &'m dyn Says) -> Message<'m> {
    let english = format!("{text}, {quoted:?}, {list}, {name} and {because}");
    Message::new("acme.value.words", english)
        .public("text", text)
        .private("quoted", quoted)
        .public("list", list)
        .public("name", name)
        .private("because", because.said())
}

/// An argument of each kind that is a number or a time.
///
/// `acme.value.numbers`
pub(crate) fn value_numbers<'m>(whole: impl Into<Whole>, digits: impl Into<Whole>, decimal: Decimal<'m>, instant: Instant<'m>, lasting: Lasting, bytes: ByteSize) -> Message<'m> {
    let whole: Whole = whole.into();
    let digits: Whole = digits.into();
    let english = format!("{}, {digits}, {decimal}, {instant}, {lasting} and {bytes}", whole.grouped());
    Message::new("acme.value.numbers", english)
        .public("whole", whole)
        .public("digits", digits)
        .public("decimal", decimal)
        .public("instant", instant)
        .public("lasting", lasting)
        .public("bytes", bytes)
}

/// Words that hold what a template and a format string open with, and an argument Rust keeps the name of.
///
/// `acme.value.braces`
pub(crate) fn value_braces<'m>(type_: &'m str, english_: &'m str) -> Message<'m> {
    let english = format!("{{{type_}}} `${{{english_}}}` \\ \"it's\"");
    Message::new("acme.value.braces", english)
        .public("type", type_)
        .public("english", english_)
}

/// A text alone.
///
/// `acme.value.alone`
pub(crate) fn value_alone(said: &str) -> Message<'_> {
    let english = String::from(said);
    Message::new("acme.value.alone", english)
        .public("said", said)
}

/// A number alone.
///
/// `acme.value.digits`
pub(crate) fn value_digits(count: impl Into<Whole>) -> Message<'static> {
    let count: Whole = count.into();
    let english = format!("{count}");
    Message::new("acme.value.digits", english)
        .public("count", count)
}

/// A message alone.
///
/// `acme.value.because`
pub(crate) fn value_because(because: &dyn Says) -> Message<'_> {
    let english = format!("{because}");
    Message::new("acme.value.because", english)
        .public("because", because.said())
}

/// Words written apart that open a value of a template where they meet, and a number declared to have no comma.
///
/// `acme.value.joined`
pub(crate) fn value_joined(count: impl Into<Whole>) -> Message<'static> {
    let count: Whole = count.into();
    let english = format!("costs ${{{count}}}");
    Message::new("acme.value.joined", english)
        .public("count", count)
}

/// By a number: itself, its plural, and anything else.
///
/// `acme.choice.files`
pub(crate) fn choice_files(count: impl Into<Whole>) -> Message<'static> {
    let count: Whole = count.into();
    let english = if count.get() == 0 {
        String::from("no files")
    } else if count.is_one() {
        format!("{} file", count.grouped())
    } else if count.is_many() {
        format!("{} files", count.grouped())
    } else {
        String::from("never")
    };
    Message::new("acme.choice.files", english)
        .public("count", count)
}

/// By a name and then a number.
///
/// `acme.choice.sent`
pub(crate) fn choice_sent(vendor: Name, count: impl Into<Whole>) -> Message<'static> {
    let count: Whole = count.into();
    let english = if vendor.as_str() == "stripe" && count.is_one() {
        String::from("Stripe sent it")
    } else if vendor.as_str() == "stripe" {
        format!("Stripe sent {count}")
    } else if count.is_one() {
        format!("{vendor} sent it")
    } else {
        format!("{vendor} sent {}", count.grouped())
    };
    Message::new("acme.choice.sent", english)
        .public("vendor", vendor)
        .public("count", count)
}

/// By a text.
///
/// `acme.choice.text`
pub(crate) fn choice_text(given: &str) -> Message<'_> {
    let english = if given.is_empty() {
        String::from("nothing")
    } else {
        String::from(given)
    };
    Message::new("acme.choice.text", english)
        .private("given", given)
}

/// Behind one feature.
///
/// `acme.behind.first`
#[cfg(feature = "generate")]
pub(crate) const fn behind_first() -> Message<'static> {
    Message::plain("acme.behind.first", "behind one")
}

/// Behind two.
///
/// `acme.behind.both.second`
#[cfg(all(feature = "generate", feature = "problem"))]
pub(crate) const fn behind_both_second() -> Message<'static> {
    Message::plain("acme.behind.both.second", "behind both")
}

/// A sentence a stranger reads.
///
/// `acme.told.closed`
pub(crate) const fn told_closed() -> Sentence<'static> {
    Sentence::plain("acme.told.closed", "The shop is closed.")
}

/// Another sentence within one.
///
/// `acme.told.because`
pub(crate) fn told_because<'m>(name: &'m str, because: &'m Sentence<'m>) -> Sentence<'m> {
    let english = format!("{name} was not sent: {because}");
    Sentence::new("acme.told.because", english)
        .public("name", name)
        .public("because", because)
}

/// Another sentence alone.
///
/// `acme.told.again`
pub(crate) fn told_again<'m>(because: &'m Sentence<'m>) -> Sentence<'m> {
    let english = format!("{because}");
    Sentence::new("acme.told.again", english)
        .public("because", because)
}
