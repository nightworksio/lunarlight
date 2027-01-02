//! Placeholders: where a message of a catalog takes its values, in each
//! syntax catalogs write them in.
//!
//! A translation keeps the placeholders of its source. One that drops a
//! `%s` makes a C program print whatever comes next, one that writes
//! `:naam` for `:name` shows Laravel's user the word `:naam`, and one that
//! loses a `{{count}}` says nothing of how many. Each catalog format writes
//! its placeholders its own way, so each has a function of its own here,
//! written from the reference of that syntax, which reads a message as the
//! program that formats it does. Each answers every placeholder with its
//! bytes, what it refers to and how it is written, in the order of the
//! message, and [`compare`] holds a translation's to its source's, as
//! [`Style::compare`] does by the syntax's own rule.
//!
//! What every syntax shares:
//!
//! - A placeholder's [`span`](Placeholder::span) is the bytes it is
//!   written in, escapes and quotes included, so that a tool that takes it
//!   out of a message puts it back byte for byte. The text it spans reads
//!   back as the same placeholder.
//! - A message longer than [`MOST_BYTES`], or with more than
//!   [`MOST_PLACEHOLDERS`] placeholders, is refused, as is a placeholder
//!   that names an argument past that bound, so that reading any text takes
//!   time and memory in proportion to the text.
//! - What opens a placeholder and does not finish it, or ends it in a way
//!   its syntax gives no meaning, is refused as a [`PlaceholderError`] at
//!   its place, and never read as text: a translation with a broken
//!   placeholder is what a check is there to find.
//! - In ICU, MF2, Python's `str.format` and i18next a placeholder can hold
//!   another, and in the `printf` family a conversion holds a placeholder
//!   for each of its stars. Both are answered, the outer first. Otherwise
//!   placeholders do not overlap.
//!
//! A text whose syntax is not known, such as one compared with a text of
//! another catalog, is read by [`lenient`], which takes what every syntax
//! reads in it, and its tags, and refuses nothing.

mod android;
mod brace;
mod compare;
mod error;
mod laravel;
mod lenient;
mod message;
mod printf;
mod scan;
mod template;

pub use compare::{Mismatch, MismatchKind, compare};
pub use error::{PlaceholderError, PlaceholderErrorKind};
pub(crate) use laravel::names as laravel_names;
pub use lenient::{MOST_REFUSALS, Mark, Tag};

use crate::{Message, Span};

/// The longest message that is read, in bytes: that of
/// [`Message::MOST_BYTES`], so that every syntax takes the same messages.
pub const MOST_BYTES: usize = Message::MOST_BYTES;

/// The most placeholders a message may have, and the highest argument one
/// may name. No message of a real catalog comes near either.
pub const MOST_PLACEHOLDERS: usize = 1024;

/// A placeholder of a message.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct Placeholder {
    /// The bytes it is written in.
    pub span: Span,
    /// What it refers to.
    pub kind: PlaceholderKind,
    /// How its value is written, as the message writes it, without what
    /// says which value it is: `05.2f` of `%1$05.2f`, `number, ::currency`
    /// of ICU's `{amount, number, ::currency}`. Empty where nothing is said.
    /// Each syntax's function says what it holds there.
    pub format: String,
    /// What the value is taken as, written in one way for all that take it
    /// alike, so that two placeholders can be compared by it: `d` for both
    /// `%d` and `%i`, `plural` for an ICU plural. [`compare`] compares it
    /// and not the format. `None` where the syntax takes every value alike.
    pub conversion: Option<String>,
}

/// What a placeholder refers to.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[non_exhaustive]
pub enum PlaceholderKind {
    /// An argument by its name: `:name`, `{{name}}`, `%(name)s`.
    Named(String),
    /// An argument by its place, counted as its syntax counts: `%1$s` is
    /// 1, and Python's and ICU's `{0}` is 0.
    Positional(usize),
    /// The argument after the one before, as `%s` takes it, with the place
    /// that makes it, counted as [`Positional`](Self::Positional) counts in
    /// the same syntax.
    Next(usize),
    /// Another message, by its key: i18next's `$t(key)` and vue-i18n's
    /// `@:key`.
    Linked(String),
    /// A markup of MF2, by its name: `{#link}`, `{/link}` and `{#br/}`.
    Markup(String),
}

impl PlaceholderKind {
    /// The name it has in every language, in `snake_case`.
    #[must_use]
    pub const fn name(&self) -> &'static str {
        match self {
            Self::Named(_) => "named",
            Self::Positional(_) => "positional",
            Self::Next(_) => "next",
            Self::Linked(_) => "linked",
            Self::Markup(_) => "markup",
        }
    }
}

/// A syntax a catalog writes placeholders in, for a caller that is told it
/// as data, such as by the format of the file a message is in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Style {
    /// ICU's `MessageFormat`: [`icu`].
    Icu,
    /// Unicode `MessageFormat` 2: [`mf2`].
    Mf2,
    /// Laravel's `:name`: [`laravel`].
    Laravel,
    /// Mustache's `{{name}}`, with Handlebars and Vue's templates:
    /// [`mustache`].
    Mustache,
    /// i18next's `{{name}}` and `$t(key)`: [`i18next`].
    I18next,
    /// vue-i18n's `{name}` and `@:key`: [`vue_i18n`].
    VueI18n,
    /// C's `printf`, as GNU gettext checks a `c-format` message: [`printf`].
    Printf,
    /// Android's string resources: [`android`].
    Android,
    /// Android's strings with the resource's own escapes already read:
    /// [`android_text`].
    AndroidText,
    /// Apple's `.strings` and `.stringsdict`: [`apple`].
    Apple,
    /// Python's `%` operator: [`python_percent`].
    PythonPercent,
    /// Python's `str.format`: [`python_brace`].
    PythonBrace,
}

impl Style {
    /// Every syntax.
    pub const ALL: [Self; 12] = [
        Self::Icu,
        Self::Mf2,
        Self::Laravel,
        Self::Mustache,
        Self::I18next,
        Self::VueI18n,
        Self::Printf,
        Self::Android,
        Self::AndroidText,
        Self::Apple,
        Self::PythonPercent,
        Self::PythonBrace,
    ];

    /// The name it has in every language, in `snake_case`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Icu => "icu",
            Self::Mf2 => "mf2",
            Self::Laravel => "laravel",
            Self::Mustache => "mustache",
            Self::I18next => "i18next",
            Self::VueI18n => "vue_i18n",
            Self::Printf => "printf",
            Self::Android => "android",
            Self::AndroidText => "android_text",
            Self::Apple => "apple",
            Self::PythonPercent => "python_percent",
            Self::PythonBrace => "python_brace",
        }
    }

    /// What is wrong with `translation`'s placeholders as those of a
    /// translation of `source`, both read in this syntax: what
    /// [`compare_laravel`] finds for Laravel, which replaces a key and
    /// leaves the text written against it, and what [`compare`] finds for
    /// every other syntax, whose placeholders end where they say. A caller
    /// that knows the keys a Laravel application passes has
    /// [`compare_laravel_with`] for it: no other syntax has any use for
    /// them, so they are not asked for here.
    #[must_use]
    pub fn compare(self, source: &[Placeholder], translation: &[Placeholder]) -> Vec<Mismatch> {
        match self {
            Self::Laravel => compare_laravel(source, translation),
            _ => compare(source, translation),
        }
    }

    /// The placeholders of `text`, read in this syntax.
    ///
    /// # Errors
    ///
    /// What the function of the syntax refuses.
    pub fn find(self, text: &str) -> Result<Vec<Placeholder>, PlaceholderError> {
        match self {
            Self::Icu => icu(text),
            Self::Mf2 => mf2(text),
            Self::Laravel => laravel(text),
            Self::Mustache => mustache(text),
            Self::I18next => i18next(text),
            Self::VueI18n => vue_i18n(text),
            Self::Printf => printf(text),
            Self::Android => android(text),
            Self::AndroidText => android_text(text),
            Self::Apple => apple(text),
            Self::PythonPercent => python_percent(text),
            Self::PythonBrace => python_brace(text),
        }
    }
}

lunarlight_named::named!(Style);

/// `read`, with what refuses it placed in `text`, which it was read from.
fn placed<T>(text: &str, read: scan::Read<T>) -> Result<T, PlaceholderError> {
    read.map_err(|refused| PlaceholderError::new(refused.reason, &refused.span, text))
}

/// The placeholders of an ICU `MessageFormat` message, read by
/// [`Message::parse`] as [`Syntax::One`](crate::Syntax::One).
///
/// Each argument is one: `{name}`, `{0}`, `{amount, number, ::currency}`,
/// and a plural or a select, whose span holds its variants and the
/// placeholders in them. A `#` in a plural's variant is one too, of the
/// plural's argument, with the format `#` and the conversion `number`. An
/// argument whose name is ASCII digits alone is
/// [`Positional`](PlaceholderKind::Positional), as ICU's `MessagePattern`
/// takes it, and any other name is a name. The format
/// is what follows the name's comma, trimmed, and for a plural or a select
/// its type and offset alone; the conversion is the type, in small letters.
///
/// Reference: <https://unicode-org.github.io/icu/userguide/format_parse/messages/>.
///
/// # Errors
///
/// A message [`Message::parse`] refuses, as
/// [`Message`](PlaceholderErrorKind::Message) with its first error; an
/// argument numbered with a `0` before it, which ICU refuses; and one past
/// [`MOST_PLACEHOLDERS`].
pub fn icu(text: &str) -> Result<Vec<Placeholder>, PlaceholderError> {
    placed(text, message::icu(text))
}

/// The placeholders of a Unicode `MessageFormat` 2 message, read by
/// [`Message::parse`] as [`Syntax::Two`](crate::Syntax::Two).
///
/// MF2's placeholders are its expressions and its markup. An expression is
/// one where it is about a variable, `{$count :number}`, and its format is
/// what follows the variable, trimmed, its conversion the function's name.
/// Markup is [`Markup`](PlaceholderKind::Markup), with the format `#`, `/`
/// or `#/` and the conversion `open`, `close` or `standalone`. An
/// expression of a literal alone, `{|text|}`, writes what the message says
/// and is none; what a declaration or a `.match` says chooses or names, and
/// writes nothing. A placeholder of a variable that `.input` or `.local`
/// declares is about the argument the declaration reads, with its function
/// where the placeholder names none: in `.local $n = {$count :number}`,
/// `{$n}` is `count` taken as `number`, so that a translation may name its
/// locals as it likes. A local of a literal reads no argument and is none.
/// [`Message::compare`] holds a translation to the arguments of its source
/// in full, options included.
///
/// Reference: <https://unicode.org/reports/tr35/tr35-messageFormat.html>.
///
/// # Errors
///
/// A message [`Message::parse`] refuses, as
/// [`Message`](PlaceholderErrorKind::Message) with its first error.
pub fn mf2(text: &str) -> Result<Vec<Placeholder>, PlaceholderError> {
    placed(text, message::mf2(text))
}

/// The placeholders of a Laravel message: `:name`, `:NAME` and `:Name`.
///
/// Laravel replaces each key it is given, written after a colon, and writes
/// the value in capitals where the key is in capitals, and with a capital
/// first where the key has one. It has no grammar of its own, so a message
/// is read as a placeholder is written in prose: a colon, a letter or `_`,
/// and then letters, digits and `_`, where the colon follows no letter,
/// digit, `_` or colon. So `10:30`, `Class::method`, `Ratio:1` and `Note:
/// done` hold none. The name is the key: in small letters where it is all
/// in capitals, with the format `upper`, and with its first letter small
/// where only that was a capital, with the format `first`.
///
/// Reference: <https://laravel.com/docs/localization#replacing-parameters-in-translation-strings>.
///
/// # Errors
///
/// A message longer than [`MOST_BYTES`], or with more than
/// [`MOST_PLACEHOLDERS`] placeholders.
pub fn laravel(text: &str) -> Result<Vec<Placeholder>, PlaceholderError> {
    placed(text, laravel::read(text, &[]))
}

/// The placeholders of a Laravel message whose application passes `keys`,
/// the names of what it hands to `__()` or `trans_choice()`.
///
/// Only the application knows where a placeholder ends, since Laravel
/// replaces a key wherever it stands after a colon and leaves what follows
/// it. With `n` passed, `:nmin` is the placeholder `:n`, and `min` is text
/// after its span:
///
/// - Each key is found as it is, in capitals and with a capital first, after
///   any colon, and the longest is taken where several are. That is what
///   `makeReplacements` of Laravel 8.70 and later does with `strtr`; those
///   before it replace one key at a time, the longest first.
/// - The name is the key as it was passed, whatever characters it has, so
///   `first-name` and `0` are found too. The format is `upper` or `first`
///   where the key is written so and was not passed so.
/// - Where no key stands, the message is read as [`laravel`] reads it. With
///   no keys the two are the same.
///
/// `trans_choice()` passes `count` by itself, so it is one of the keys of a
/// message that is chosen by a count. A key whose value is a closure is none
/// of them: Laravel 11 and later write it for `<name>…</name>` and not for
/// `:name`. An empty key is passed over.
///
/// ```
/// use lunarlight_messageformat::placeholder;
///
/// let text = "Took :nmin, :Name";
/// let found = placeholder::laravel_with(text, &["n", "name"])?;
/// assert_eq!(&text[found[0].span.clone()], ":n");
/// assert_eq!(&text[found[1].span.clone()], ":Name");
/// assert_eq!(found[1].format, "first");
/// # Ok::<(), placeholder::PlaceholderError>(())
/// ```
///
/// # Errors
///
/// As [`laravel`]'s.
pub fn laravel_with(text: &str, keys: &[&str]) -> Result<Vec<Placeholder>, PlaceholderError> {
    placed(text, laravel::read(text, keys))
}

/// What is wrong with `translation`'s placeholders as those of a
/// translation of `source`, both read by [`laravel`]: what [`compare`]
/// finds, with each placeholder named by the key Laravel replaces in it.
///
/// Laravel replaces a key wherever it is written after a colon, the longest
/// key first, and leaves what follows it: with the key `n`, `:nmin` is the
/// value and `min`, and its translation `:nм` the value and `м`. A message
/// does not say its keys, so [`laravel`] reads each as one name, and the
/// two are told to be one key here by this rule:
///
/// - A key is written in ASCII letters, digits and `_`. Where letters of
///   another script follow them in a name, the name is that key and text:
///   `:secondsс` is the key `seconds`.
/// - A name in ASCII alone is the longest such key, of either message, that
///   it begins with, and is its own key where there is none: `:nmin` is the
///   key `n` beside `:nм`, and the key `nmin` beside `:n`.
///
/// So `:seconds` and `:secondsс` agree, as `:nmin` and `:nм` do, and
/// `:name` and `:n` do not, nor `:n` and `:nmin`: nothing but the
/// application's keys says whether `min` is text, so a translation that
/// writes ASCII letters against a key is still found, and
/// [`compare_laravel_with`] is for a caller that knows the keys. What
/// passes unfound is a key cut short with text of another script against
/// it, `:nм` for `:name`.
///
/// ```
/// use lunarlight_messageformat::placeholder::{self, MismatchKind};
///
/// let source = placeholder::laravel("Took :nmin")?;
/// let translation = placeholder::laravel("Заняло :nм")?;
/// assert!(placeholder::compare_laravel(&source, &translation).is_empty());
///
/// let cut = placeholder::laravel("Hello :n")?;
/// let found = placeholder::compare_laravel(&placeholder::laravel("Hello :name")?, &cut);
/// assert_eq!(found[0].kind, MismatchKind::Missing);
/// # Ok::<(), placeholder::PlaceholderError>(())
/// ```
#[must_use]
pub fn compare_laravel(source: &[Placeholder], translation: &[Placeholder]) -> Vec<Mismatch> {
    compare_laravel_with(source, translation, &[])
}

/// What is wrong with `translation`'s placeholders as those of a
/// translation of `source`, where the application passes `keys`: what
/// [`compare_laravel`] finds, with each placeholder that begins with one of
/// the keys named by the longest it begins with, as [`laravel_with`] finds
/// it. With no keys the two are the same.
///
/// So `:nm`, `:nmin` and `:nt` agree where `n` is passed, and `:n` for
/// `:name` is still found where `name` is. A key that neither message has
/// changes nothing. The placeholders are those of [`laravel`] or of
/// [`laravel_with`]: the answers differ in how far a span reaches, and
/// [`laravel`] does not find a key with a character no name in prose has,
/// such as `first-name`.
///
/// Pass every key the application does. A caller that reads them from code
/// may know them only in part, and a key it does not know is then:
///
/// - compared as [`compare_laravel`] compares it, where it begins with none
///   of the keys, so one that is missing is found;
/// - taken for the key it begins with otherwise. With `n` passed and `name`
///   not, `:name` is `n` and text, and `:nom` in its place passes unfound,
///   since nothing tells the two from `:nmin` and `:nm`. A caller that is
///   not sure of the keys of a message has [`compare_laravel`], which finds
///   it.
///
/// ```
/// use lunarlight_messageformat::placeholder::{self, MismatchKind};
///
/// let source = placeholder::laravel("Took :nm")?;
/// let translation = placeholder::laravel("Duurde :nmin")?;
/// let found = placeholder::compare_laravel_with(&source, &translation, &["n"]);
/// assert!(found.is_empty());
///
/// let source = placeholder::laravel("Hello :name")?;
/// let cut = placeholder::laravel("Hallo :n")?;
/// let found = placeholder::compare_laravel_with(&source, &cut, &["name"]);
/// assert_eq!(found[0].kind, MismatchKind::Missing);
/// # Ok::<(), placeholder::PlaceholderError>(())
/// ```
#[must_use]
pub fn compare_laravel_with(
    source: &[Placeholder],
    translation: &[Placeholder],
    keys: &[&str],
) -> Vec<Mismatch> {
    laravel::compare(source, translation, keys)
}

/// The placeholders of a Mustache template: `{{name}}`, `{{{name}}}`,
/// `{{&name}}`, sections `{{#name}}`, `{{^name}}` and `{{/name}}`, and
/// partials `{{>name}}`. Handlebars and Vue's templates write theirs alike.
///
/// The name is what the tag holds after its sigil, trimmed; the format is
/// the sigil (`{` for three braces), and the conversion `&` for a value
/// written unescaped, the sigil of a section or a partial, and `None` for
/// a value. A comment, `{{! … }}`, is none.
///
/// Reference: <https://mustache.github.io/mustache.5.html>.
///
/// # Errors
///
/// A tag that is not closed, one that names nothing, and one that sets
/// other delimiters (`{{=<% %>=}}`), after which the rest reads another
/// way.
pub fn mustache(text: &str) -> Result<Vec<Placeholder>, PlaceholderError> {
    placed(text, template::mustache(text))
}

/// The placeholders of an i18next message: `{{name}}`, `{{- name}}`,
/// `{{value, number}}` and `$t(key)`, with i18next's default delimiters.
/// [`i18next_with`] reads a message with others.
///
/// The name is what comes before the first comma, trimmed. The format is
/// what follows that comma, trimmed, after a `-` where the value is written
/// unescaped; the conversion is the name of each format, before its
/// parentheses, in small letters as i18next finds it, with a comma between
/// them. A nesting, `$t(key, { … })`, is
/// [`Linked`](PlaceholderKind::Linked) and ends at the parenthesis that
/// closes its own; its format is its options, and a placeholder written in
/// them is answered after it, and ends within its parentheses.
///
/// Reference: <https://www.i18next.com/translation-function/interpolation>,
/// <https://www.i18next.com/translation-function/formatting> and
/// <https://www.i18next.com/translation-function/nesting>.
///
/// # Errors
///
/// A placeholder or a nesting that is not closed, and one that names
/// nothing.
pub fn i18next(text: &str) -> Result<Vec<Placeholder>, PlaceholderError> {
    placed(text, template::i18next(text, "{{", "}}"))
}

/// The placeholders of an i18next message whose values are written between
/// `prefix` and `suffix`, as a project sets them in i18next's
/// `interpolation.prefix` and `interpolation.suffix`: with `{` and `}`,
/// `Hi {name}` holds `name`. Everything else is read as [`i18next`] reads
/// it, nestings with their `$t(` and `)` too.
///
/// The delimiters are taken as i18next takes them:
///
/// - An empty one is i18next's default for it, `{{` or `}}`.
/// - The suffix is the first after the end of the prefix, so it never
///   starts inside it: with `%` for both, `%a% and %b%` holds `a` and `b`,
///   and with `<%` and `%>`, `<%>` holds nothing that is closed.
/// - A prefix that starts where a nesting does is a value's, since i18next
///   fills in values before it nests: with `$` and `)`, `$t(a)` is the
///   value `t(a`.
///
/// # Errors
///
/// As [`i18next`]'s.
pub fn i18next_with(
    text: &str,
    prefix: &str,
    suffix: &str,
) -> Result<Vec<Placeholder>, PlaceholderError> {
    let prefix = if prefix.is_empty() { "{{" } else { prefix };
    let suffix = if suffix.is_empty() { "}}" } else { suffix };
    placed(text, template::i18next(text, prefix, suffix))
}

/// The placeholders of a vue-i18n message: named `{name}`, listed `{0}`,
/// `%{name}`, and linked `@:key` and `@.modifier:key`.
///
/// A name is a letter or `_` and then letters, digits, `_`, `$` and `-`; a
/// list's index is digits. Space may stand inside the braces. A literal,
/// `{'text'}`, writes its text and is none; in it `\\` and `\'` write the
/// character after the `\`, and `\uXXXX` and `\UXXXXXX` the character of
/// their digits. A linked message's key is what follows the `:` and any
/// tabs after it, up to a brace, an `@`, a `|`, a parenthesis, a space, a
/// tab or a line feed, as vue-i18n's tokenizer reads it, so a full stop at
/// its end is the key's;
/// `@:{'key'}` names any key. Its format is its modifier. A `|` between
/// plural forms is text. An `@` that starts neither form is text too,
/// where vue-i18n's compiler refuses some: a message that writes an
/// address, `mail@example.com`, is read as its translator meant it.
///
/// Reference: <https://vue-i18n.intlify.dev/guide/essentials/syntax>.
///
/// # Errors
///
/// A brace or a literal that is not closed, a brace that closes nothing, a
/// placeholder or a linked message that names nothing, a character no name
/// has, and an escape a literal does not have.
pub fn vue_i18n(text: &str) -> Result<Vec<Placeholder>, PlaceholderError> {
    placed(text, template::vue_i18n(text))
}

/// The placeholders of a C `printf` format, as GNU gettext reads a message
/// marked `c-format`.
///
/// A conversion is `%`, an argument's place and `$`, flags of `'-+ #0` and
/// glibc's `I`, a width of digits, `*` or `*m$`, a precision of `.` and
/// the same, a size of `hh`, `h`, `l`, `ll`, `q`, `L`, `j`, `z`, `Z`, `t`
/// or C 23's `w8` to `w64` and `wf8` to `wf64`, and one of
/// `diouxXbfFeEgGaAcspnCS`, or an ISO C 99 macro such as `<PRId64>`. `%%`
/// and glibc's `%m` take no argument. A space is a flag, so `50% off` holds
/// `% o`, as it does for C.
///
/// Each star takes an `int` argument of its own, before the value's, as
/// gettext counts them, so it is a placeholder of its own within its
/// conversion: its span and format are the star as written, `*` or `*2$`,
/// and its conversion is `d`. A translation may so write `%*d` as
/// `%2$*1$d`.
///
/// The format is what follows the place; the conversion is the type of the
/// value as one `printf` spelling names it: `d` for `d` and `i`, `u` for
/// `o`, `u`, `x`, `X` and `b`, `f` for every floating conversion, `lc` and
/// `ls` for `C` and `S`, with the size before it as gettext takes it:
/// `ll` for `L`, `ll` and `q` before an integer, `Lf` for any of them
/// before a floating conversion, before which an `l` says nothing, and `z`
/// for `Z`. Only `l` is a size of `c` and `s`, and a size says nothing of
/// `p`, `C` and `S`.
///
/// References: <https://pubs.opengroup.org/onlinepubs/9799919799/functions/fprintf.html>
/// and <https://www.gnu.org/software/gettext/manual/html_node/c_002dformat.html>.
///
/// # Errors
///
/// A conversion that the message ends in or that ends in another
/// character, a `c` or an `s` with a size but `l`, argument 0 or one past
/// [`MOST_PLACEHOLDERS`], a macro that is none of C's, and a message that
/// takes some arguments by their place and others in their order.
pub fn printf(text: &str) -> Result<Vec<Placeholder>, PlaceholderError> {
    placed(text, printf::read(text, printf::Dialect::C))
}

/// The placeholders of an Android string resource, as `String.format`
/// reads the string the resource compiler makes of it.
///
/// The text is the resource's as its XML holds it, with the XML's entities
/// read. Its escapes (`\n`, `\t`, `\'`, `\"`, `\\`, `\@`, `\?` and
/// `\uXXXX`; any other character after a `\` is itself) are read, a `"`
/// that is not escaped is a quote and no character, and a run of white
/// space outside quotes is one space, so that a `%` written as `%`
/// starts a placeholder as it does on the device. A span holds what the
/// placeholder is written with, escapes and quotes included. A caller that
/// has read the escapes asks [`android_text`], since reading them here
/// would read each backslash twice.
///
/// A placeholder is Java's `%`, an argument's place and `$`, flags of
/// `-#+ 0,(`, a width, a precision of `.` and digits, and one of
/// `bBhHsScCdoxXeEfgGaA`, or `t` or `T` and a date's field. `%%` and `%n`
/// take no argument. As the resource compiler refuses it, a string that
/// takes more than one argument names the place of each, so that a
/// translation can put them in another order, and `%<s`, which takes the
/// argument of the placeholder before it, is refused. The format is what
/// follows the place, as the resource writes it; the conversion is `s`, `b`, `h`, `c`, `d` for every
/// integer, `f` for every floating conversion, and `t` for a date.
///
/// References: <https://developer.android.com/guide/topics/resources/string-resource#FormattingAndStyling>
/// and <https://docs.oracle.com/en/java/javase/21/docs/api/java.base/java/util/Formatter.html#syntax>.
///
/// # Errors
///
/// A placeholder that the message ends in or that ends in another
/// character, argument 0 or one past [`MOST_PLACEHOLDERS`], a `\u` without
/// four hexadecimal digits of a character, and a string with more than one
/// argument that does not place each.
pub fn android(text: &str) -> Result<Vec<Placeholder>, PlaceholderError> {
    placed(text, android::resource(text))
}

/// The placeholders of an Android string whose resource is already read:
/// the text `String.format` is given on the device.
///
/// The grammar is [`android`]'s, Java's `Formatter` with a place for each of
/// several arguments, over a text that has no escapes and no quotes of its
/// own. A `\` and a `"` are themselves, `\u0025` is six characters and no
/// `%`, and every space of a run stands, so `C:\users %1$s` takes one
/// argument.
///
/// A caller that reads the file itself, or keeps its messages un-escaped,
/// asks this; the span and the format are the bytes of that text, and not
/// of the file.
///
/// ```
/// use lunarlight_messageformat::placeholder::{self, PlaceholderKind};
///
/// let found = placeholder::android_text(r"C:\users %1$s")?;
/// assert_eq!(found[0].kind, PlaceholderKind::Positional(1));
/// assert_eq!(found[0].span, 9..13);
/// # Ok::<(), placeholder::PlaceholderError>(())
/// ```
///
/// Reference: <https://docs.oracle.com/en/java/javase/21/docs/api/java.base/java/util/Formatter.html#syntax>.
///
/// # Errors
///
/// What [`android`] refuses, but for an escape, of which this text has none.
pub fn android_text(text: &str) -> Result<Vec<Placeholder>, PlaceholderError> {
    placed(text, android::compiled(text))
}

/// The placeholders of an Apple `.strings` or `.stringsdict` message, as
/// Foundation's `String(format:)` reads it, with the variables of a
/// `.stringsdict`'s format key.
///
/// The text is the message after the file's own escapes are read. It is
/// [`printf`]'s grammar with Foundation's additions: `%@` for an object,
/// the size `q` for `ll`, and `D`, `U` and `O` for `d`, `u` and `o`; and
/// `%#@name@`, which a `.stringsdict` writes for the variable `name`
/// whose rules say what is written, and which takes its argument as any
/// conversion does. Its format and its conversion are `#@name@`.
///
/// References: <https://developer.apple.com/library/archive/documentation/Cocoa/Conceptual/Strings/Articles/formatSpecifiers.html>
/// and <https://developer.apple.com/documentation/xcode/localizing-strings-that-contain-plurals>.
///
/// # Errors
///
/// What [`printf`] refuses, but for its macros and `%m`, which Foundation
/// does not have, and for the sizes of `c` and `s`, which are gettext's;
/// and a variable that is not closed or names nothing.
pub fn apple(text: &str) -> Result<Vec<Placeholder>, PlaceholderError> {
    placed(text, printf::read(text, printf::Dialect::Apple))
}

/// The placeholders of a format for Python's `%` operator: `%s`, `%5.2f`,
/// `%(name)s`.
///
/// A conversion is `%`, a key in parentheses (which may hold parentheses
/// of its own, in pairs), flags of `#0- +`, a width of digits or `*`, a
/// precision of `.` and the same, one size of `h`, `l` or `L`, which
/// Python passes over, and one of `diouxXeEfFgGcrsa`. Only `%%` writes a
/// `%`. Arguments are counted from 0, as Python counts a tuple, and each
/// star takes one before the value's, a placeholder of its own as in
/// [`printf`]. The format is what follows the key; the conversion is `d`
/// for every integer, `f` for every floating conversion, `c`, and `s` for
/// `s`, `r` and `a`.
///
/// Reference: <https://docs.python.org/3/library/stdtypes.html#printf-style-string-formatting>.
///
/// # Errors
///
/// A conversion that the message ends in or that ends in another
/// character, and a message that takes some arguments by their key and
/// others in their order, as a star does beside a key.
pub fn python_percent(text: &str) -> Result<Vec<Placeholder>, PlaceholderError> {
    placed(text, printf::read(text, printf::Dialect::Python))
}

/// The placeholders of a format for Python's `str.format`: `{}`, `{0}`,
/// `{name}`, `{user.name!r:>{width}}`.
///
/// A field is read as `CPython` reads it: its name runs to a `!`, a `:` or
/// the `}`, and what is in square brackets in it is the brackets' own. The
/// argument is the name up to its first `.` or `[`: none is the next, one
/// of decimal digits alone, of any script, a place, from 0, and anything
/// else a name. A field in a
/// format spec is a placeholder too, and one in its spec is refused, as
/// Python refuses it. `{{` and `}}` write a brace. The format is what
/// follows the argument's name; the conversion is the attributes and items
/// taken of it with its `!r`, `!s` or `!a`, which a translation keeps, and
/// not the spec, which it may write for its own language.
///
/// Reference: <https://docs.python.org/3/library/string.html#format-string-syntax>.
///
/// # Errors
///
/// A field that is not closed, a `}` that closes nothing, a name with a
/// `{`, an empty attribute or an empty key, a conversion but `r`, `s` and
/// `a`, a field too deep, a place past [`MOST_PLACEHOLDERS`], and a
/// message that takes some arguments by their place and others in their
/// order.
pub fn python_brace(text: &str) -> Result<Vec<Placeholder>, PlaceholderError> {
    placed(text, brace::read(text))
}

/// What a text whose syntax is not known holds: every span a syntax of
/// [`Style::ALL`] reads as a placeholder, and every tag, in the order of
/// the text and none overlapping another. Nothing is refused.
///
/// Each syntax reads the text as its function does. Where it refuses, it
/// reads what is before the place it refuses at, and the text after the
/// character there, as if the text started after it, so that `{name}` is
/// found in `Hi {name}, {` and a broken placeholder is text. Where ICU or
/// MF2 refuses at the end of what it reads, as they do a brace that is not
/// closed, the place is the last `{` before it. A syntax
/// that refuses [`MOST_REFUSALS`] times reads no more, and only the first
/// [`MOST_BYTES`] bytes of a text are read, so the work is in proportion
/// to the text. What a syntax reads is what it reads in prose too: a space
/// is a flag of `printf`, so `50% off` holds `% o`.
///
/// Where marks overlap, the one that starts first stands, the longest of
/// those that start at one place, and of those of one span the one of the
/// first syntax of [`Style::ALL`]; a tag comes after every syntax. So
/// `{{name}}` is Mustache's, `{0}` is ICU's, an ICU plural stands for the
/// placeholders in it, and `<a href="{url}">` is a tag.
///
/// A tag is `<`, a name, space and attributes, and `>`, or `/>` for one
/// that stands alone; `</`, a name, and `>` closes. A name is a letter and
/// then letters, digits, `-`, `_`, `.` and `:`, or digits alone with
/// nothing after them, as i18next numbers the elements of a translation.
/// A tag holds no `<` and ends at its first `>`, so an attribute that
/// holds a `>` ends it.
#[must_use]
pub fn lenient(text: &str) -> Vec<Mark> {
    lenient::read(text)
}

#[cfg(test)]
mod tests;
