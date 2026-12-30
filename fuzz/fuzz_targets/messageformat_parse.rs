//! `lunarlight_messageformat::Message::parse` never stops the process in
//! either syntax, and what it reads is checked and written without doing so.
//!
//! The first byte of the input says which syntax the rest is read as and
//! which language it is written for. A text that is refused says where, in
//! spans that lie within the text on the boundaries of its characters, each
//! on the line of its first byte as `lunarlight-lines` counts it. A
//! message that is read is asked for its arguments, checked in its language,
//! compared with itself, which finds nothing, and written twice with a value
//! for each argument of the kind the message takes it for, which gives the
//! same both times, and once with no values at all.

#![no_main]

use libfuzzer_sys::fuzz_target;
use lunarlight_lines::{Ends, line_of};
use lunarlight_locale::Tag;
use lunarlight_messageformat::{
    ArgumentKind, Arguments, Formatter, Message, MessageError, Span, Syntax,
};

/// Languages with every kind of plural rule, both directions of writing,
/// and one CLDR knows nothing of.
const LOCALES: &[&str] = &[
    "en", "nl", "fr", "ar", "he", "ja", "ru", "pl", "cy", "ga", "lt", "sl", "pt-PT", "zh-Hant",
    "tlh",
];

fuzz_target!(|data: &[u8]| {
    let Some((first, rest)) = data.split_first() else {
        return;
    };
    let Ok(text) = std::str::from_utf8(rest) else {
        return;
    };
    let syntax = if first & 1 == 0 {
        Syntax::One
    } else {
        Syntax::Two
    };
    let locale: Tag = LOCALES[usize::from(first >> 1) % LOCALES.len()]
        .parse()
        .expect("each is a tag");

    let message = match Message::parse(text, syntax) {
        Ok(message) => message,
        Err(errors) => {
            assert!(!errors.is_empty(), "a refusal says what is wrong");
            placed(text, &errors);
            return;
        }
    };
    assert_eq!(message.syntax(), syntax);
    assert!(text.len() <= Message::MOST_BYTES);

    let needed = message.arguments();
    for argument in &needed {
        within(text, &argument.span);
    }
    for finding in message.check(&locale) {
        within(text, &finding.span);
    }
    assert_eq!(message.compare(&message), [], "it translates itself");

    let arguments = needed.iter().fold(Arguments::new(), |arguments, needed| {
        if needed.kinds.contains(&ArgumentKind::Number) {
            arguments.with(&needed.name, 3)
        } else if needed.kinds.contains(&ArgumentKind::DateTime) {
            arguments.with(&needed.name, "2026-01-02T15:04:06+01:00")
        } else {
            arguments.with(&needed.name, "a value")
        }
    });
    for formatter in [
        Formatter::new(locale.clone()),
        Formatter::new(locale.clone()).isolating(true),
        Formatter::new(locale.clone()).isolating(false),
    ] {
        let written = formatter.format(&message, &arguments);
        placed(text, &written.errors);
        assert_eq!(written, formatter.format(&message, &arguments));
        let _ = written.to_string();
        placed(text, &formatter.format(&message, &Arguments::new()).errors);
    }
});

/// Every error is about bytes of the text, on the line its first byte is
/// on, where a line ends at `\n`, `\r\n` or a lone `\r`.
fn placed(text: &str, errors: &[MessageError]) {
    for error in errors {
        within(text, &error.span());
        let line = line_of(text, Ends::All, error.place().offset());
        assert_eq!(error.place().line(), line, "{:?}", error.span());
        assert!(!error.kind().is_empty());
        let _ = error.to_string();
    }
}

/// `span` lies within `text`, on the boundaries of its characters.
fn within(text: &str, span: &Span) {
    assert!(span.start <= span.end, "{span:?}");
    assert!(text.is_char_boundary(span.start), "{span:?}");
    assert!(text.is_char_boundary(span.end), "{span:?}");
}
