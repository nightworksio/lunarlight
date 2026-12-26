//! A pattern a value is written by: printf's, and a date's in the letters
//! of `strftime`, of ICU and Java, and of PHP.

use lunarlight_unicode::is_alphanumeric;

use crate::PatternKind;
use crate::cursor::Cursor;

/// The conversions of C's `printf`, and Objective-C's `@`.
pub(crate) const PRINTF_CONVERSIONS: &str = "diouxXeEfFgGaAcspn@";

/// The flags of a printf directive.
const PRINTF_FLAGS: &[u8] = b"-+ 0#'";

/// The conversions of `strftime`, the literal `%` among them.
pub(crate) const STRFTIME_CONVERSIONS: &str = "aAbBcCdDeFgGhHIjklmMnpPrRsStTuUVwWxXyYzZ+%";

/// The flags glibc takes between the `%` and the conversion.
const STRFTIME_FLAGS: &[u8] = b"-_0^#";

/// The letters of a date pattern of ICU and Java that this reads.
pub(crate) const ICU_LETTERS: &str = "GyYuQqMLwWdDFEecahHKkmsSzZOvVXx";

/// Those of [`ICU_LETTERS`] that are a year, a month, a day, an hour, a
/// minute or a second: a date pattern holds two of them.
pub(crate) const ICU_CORE: &str = "yYMLdDhHKkmsS";

/// The letters of PHP's `date()`.
pub(crate) const PHP_LETTERS: &str = "dDjlNSwzWFmMntLoYyaABgGhHisuveIOPpTZcrU";

/// Those of [`PHP_LETTERS`] that are a year, a month, a day, an hour, a
/// minute or a second.
pub(crate) const PHP_CORE: &str = "YymndjHGhgis";

/// The pattern `text` is, where it is one and nothing else.
///
/// A sentence with a placeholder in it, `Hello %s`, is prose, and so each
/// reader takes only a text that is directives and the marks between them.
/// `%d` is a day to `strftime` and a number to printf; printf is asked
/// first, so a text only printf's conversions are in is printf's.
pub(crate) fn pattern(text: &str) -> Option<PatternKind> {
    if is_printf(text) {
        Some(PatternKind::Printf)
    } else if is_strftime(text) || is_icu(text) || is_php(text) {
        Some(PatternKind::Date)
    } else {
        None
    }
}

/// Whether `text` is printf directives, `%s`, `%1$s`, `%-5.2f`, with no
/// letter and no digit between them.
fn is_printf(text: &str) -> bool {
    let mut found = false;
    let mut resume = 0_usize;
    for (at, character) in text.char_indices() {
        if at < resume {
            continue;
        }
        if character == '%' {
            // A `%` that starts no directive is a mark like any other.
            if let Some(end) = directive(text, at.saturating_add(1)) {
                found = true;
                resume = end;
            }
        } else if is_alphanumeric(character) {
            return false;
        }
    }
    found
}

/// Where the printf directive ends whose `%` is just before the byte `at`
/// of `text`, where it is one: `%%`, or an argument's position, flags, a
/// width, a precision, a length and a conversion, each but the last left
/// out at will.
fn directive(text: &str, at: usize) -> Option<usize> {
    let mut cursor = Cursor::at(text, at);
    if cursor.eat(b'%') {
        return Some(cursor.place());
    }
    // Digits first are a position where a `$` follows them, and a zero
    // flag and a width where none does.
    let leading = cursor.eat_while(|byte| byte.is_ascii_digit());
    if leading == 0 || cursor.eat(b'$') {
        cursor.eat_while(|byte| PRINTF_FLAGS.contains(&byte));
        if !cursor.eat(b'*') {
            cursor.eat_while(|byte| byte.is_ascii_digit());
        }
    }
    if cursor.eat(b'.') && !cursor.eat(b'*') {
        cursor.eat_while(|byte| byte.is_ascii_digit());
    }
    if cursor.eat(b'h') {
        cursor.eat(b'h');
    } else if cursor.eat(b'l') {
        cursor.eat(b'l');
    } else {
        cursor.eat_any(b"Lqjzt");
    }
    cursor
        .eat_any(PRINTF_CONVERSIONS.as_bytes())
        .then(|| cursor.place())
}

/// Whether `text` is `strftime` directives, `%Y-%m-%d`, with nothing
/// between them but marks, characters beyond ASCII and the `T` and `Z` of
/// an ISO 8601 date.
///
/// One of the directives is none of printf's. A text whose directives are
/// all printf's too comes here only with a letter between them, and is a
/// sentence with placeholders in it.
fn is_strftime(text: &str) -> bool {
    let mut own = false;
    let mut resume = 0_usize;
    for (at, byte) in text.bytes().enumerate() {
        if at < resume {
            continue;
        }
        if byte == b'%' {
            let from = at.saturating_add(1);
            let mut cursor = Cursor::at(text, from);
            own = own || directive(text, from).is_none();
            cursor.eat_any(STRFTIME_FLAGS);
            cursor.eat_any(b"EO");
            if !cursor.eat_any(STRFTIME_CONVERSIONS.as_bytes()) {
                return false;
            }
            resume = cursor.place();
        } else if byte.is_ascii_alphanumeric() && byte != b'T' && byte != b'Z' {
            return false;
        }
    }
    own
}

/// Whether `text` is a date pattern of ICU and Java: runs of one letter
/// each, `yyyy-MM-dd`, with marks, characters beyond ASCII and quoted text
/// between them.
///
/// Nearly every letter is a pattern letter, so `add` and `my` would be
/// patterns by the letters alone. A text is one only where no letter
/// starts two runs, two runs that touch are both of two letters or more
/// (`yyyyMMdd`, not `my`), two runs are of [`ICU_CORE`] and one run is of
/// two letters or more.
fn is_icu(text: &str) -> bool {
    let units: Vec<char> = text.chars().collect();
    let mut fields = Fields::default();
    // Quoted text runs to the next quote, and stands for itself.
    let mut quoted = false;
    for run in units.chunk_by(|before, unit| same_letter(*before, *unit)) {
        if run == ['\''] {
            quoted = !quoted;
            fields.touching = 0;
        } else if !quoted && !takes(&mut fields, run) {
            return false;
        }
    }
    !quoted && fields.core >= 2 && fields.long
}

/// What a reader of an ICU pattern holds between two runs of it.
#[derive(Default)]
struct Fields {
    /// The letters that started a run.
    seen: String,
    /// How many runs are of [`ICU_CORE`].
    core: usize,
    /// Whether a run is of two letters or more.
    long: bool,
    /// The length of the run of letters that ends just before this place,
    /// or 0 where none does.
    touching: usize,
}

/// Whether `unit` is the ASCII letter `before` is, and so of the run it is
/// in: every other character is a run alone.
pub(crate) fn same_letter(before: char, unit: char) -> bool {
    before == unit && unit.is_ascii_alphabetic()
}

/// Whether `run` may stand where it does in an ICU pattern, with what
/// `fields` holds of the runs before it, which then hold it too. A digit
/// never may, and a mark always.
fn takes(fields: &mut Fields, run: &[char]) -> bool {
    let unit = run.first().copied().unwrap_or_default();
    if !unit.is_ascii_alphabetic() {
        fields.touching = 0;
        return !unit.is_ascii_digit();
    }
    let apart = fields.touching == 0 || (fields.touching >= 2 && run.len() >= 2);
    if !(apart && ICU_LETTERS.contains(unit) && !fields.seen.contains(unit)) {
        return false;
    }
    fields.seen.push(unit);
    fields.core = fields
        .core
        .saturating_add(usize::from(ICU_CORE.contains(unit)));
    fields.long = fields.long || run.len() >= 2;
    fields.touching = run.len();
    true
}

/// Whether `text` is a format of PHP's `date()`: single letters,
/// `Y-m-d H:i`, with marks, characters beyond ASCII and characters after a
/// backslash between them.
///
/// Every letter is a format letter here too, so a text is one only where
/// no two letters touch, none is there twice and two are of [`PHP_CORE`].
/// A format written without marks, `Ymd`, is a word to this reader.
fn is_php(text: &str) -> bool {
    let mut seen: Vec<u8> = Vec::new();
    let mut core = 0_usize;
    let (mut touching, mut escaped) = (false, false);
    for &byte in text.as_bytes() {
        if escaped {
            escaped = false;
            touching = false;
        } else if byte == b'\\' {
            escaped = true;
        } else if byte.is_ascii_alphabetic() {
            if touching || !PHP_LETTERS.as_bytes().contains(&byte) || seen.contains(&byte) {
                return false;
            }
            seen.push(byte);
            core = core.saturating_add(usize::from(PHP_CORE.as_bytes().contains(&byte)));
            touching = true;
        } else if byte.is_ascii_digit() {
            return false;
        } else {
            touching = false;
        }
    }
    !escaped && core >= 2
}
