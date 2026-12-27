//! The code written of a catalog that holds every shape a message is
//! written as, held to files that are kept, and the Rust of it compiled and
//! run here.
//!
//! The TypeScript of it is run by a test of `@nightworksio/lunarlight-said`,
//! which holds both languages to the same sentences.

#![cfg(feature = "generate")]

/// What is written, compiled: the features its catalog names are this
/// crate's own.
#[path = "generated/messages.rs"]
#[rustfmt::skip]
mod messages;

use lunarlight_catalog::{Catalog, Code, Limits};
use lunarlight_said::{ByteSize, Decimal, Instant, Lasting, List, Name, Says};
use std::time::Duration;

const FILES: [(&str, &str); 2] = [
    (
        "catalog.toml",
        include_str!("generated/messages/catalog.toml"),
    ),
    ("en.toml", include_str!("generated/messages/en.toml")),
];

#[test]
fn the_files_kept_are_the_ones_written() {
    let catalog = Catalog::read(FILES, Limits::new()).unwrap();
    let written = catalog.code().unwrap();
    let kept = [
        ("messages.rs", include_str!("generated/messages.rs")),
        (
            "../../../../packages/ts/said/test/messages.ts",
            include_str!("../../../packages/ts/said/test/messages.ts"),
        ),
        ("plain.rs", include_str!("generated/plain.rs")),
    ];
    let files: Vec<&str> = written.iter().map(Code::file).collect();
    assert_eq!(files, kept.map(|(file, _)| file));
    for (code, (file, text)) in written.iter().zip(kept) {
        assert_eq!(code.text(), text, "{file}");
    }
}

#[test]
fn a_message_is_there_with_the_features_it_is_behind() {
    assert_eq!(messages::behind_first().to_string(), "behind one");
    #[cfg(feature = "problem")]
    assert_eq!(messages::behind_both_second().to_string(), "behind both");
}

/// Each sentence, which the TypeScript package's test holds its own to, and
/// which is what `lunarlight-messageformat` writes of the same message.
#[test]
fn each_message_says_its_english() {
    let because = messages::plain_closed();
    let shut = messages::told_closed();
    let decimal = Decimal::written("1.50").unwrap();
    let instant = Instant::written("2026-01-02T15:04:06Z").unwrap();
    let lasting = Lasting::of(Duration::from_millis(1_500));
    let list = List::of(&["a", "b", "c"]);
    let stripe = Name::of("stripe");
    let other = Name::of("acme");
    let said = [
        messages::plain_closed(),
        messages::plain_literal(),
        messages::value_words("t", "\"q\"\n", list, other, &because),
        messages::value_numbers(
            1_234_i32,
            5_678_i32,
            decimal,
            instant,
            lasting,
            ByteSize::of(1),
        ),
        messages::value_braces("{t}", "`"),
        messages::value_alone("$&"),
        messages::value_digits(1_000_i32),
        messages::value_because(&because),
        messages::value_joined(1_000_i32),
        messages::choice_files(0_i32),
        messages::choice_files(1_i32),
        messages::choice_files(1_000_i32),
        messages::choice_sent(stripe, 1_i32),
        messages::choice_sent(stripe, 1_000_i32),
        messages::choice_sent(other, 1_i32),
        messages::choice_sent(other, 1_000_i32),
        messages::choice_text(""),
        messages::choice_text("x"),
        messages::told_closed().into(),
        messages::told_because("The order", &shut).into(),
        messages::told_again(&shut).into(),
    ];
    let english: Vec<String> = said.iter().map(ToString::to_string).collect();
    let kept: Vec<&str> = include_str!("generated/english.txt").lines().collect();
    assert_eq!(english, kept);
    let json: Vec<String> = said.iter().map(|one| one.said().json()).collect();
    let kept: Vec<&str> = include_str!("generated/said.txt").lines().collect();
    assert_eq!(json, kept);
    let catalog = Catalog::read(FILES, Limits::new()).unwrap();
    for (one, english) in said.iter().zip(english) {
        assert_eq!(renderer::rendered(&catalog, &one.said()), english);
    }
}

/// The other reading of the text the code is written from.
#[cfg(test)]
mod renderer {
    use lunarlight_catalog::{Catalog, QUOTED};
    use lunarlight_messageformat::{
        Arguments, Call, Formatter, FunctionErrorKind, Input, Message, MessageFunction, Resolved,
        Syntax, Value,
    };
    use lunarlight_said::{Argument, Said};

    /// `lunarlight:quoted`, as a renderer has it.
    struct Quoted;

    impl MessageFunction for Quoted {
        fn format(&self, call: &Call) -> Result<Resolved, FunctionErrorKind> {
            let text = call.operand.and_then(Input::text);
            let text = text.ok_or(FunctionErrorKind::BadOperand)?;
            Ok(Resolved::from(format!("{text:?}")))
        }
    }

    /// The message `said` is of, as `lunarlight-messageformat` writes it from the
    /// catalog. A value `MessageFormat` has no kind for is given as the text English has for it.
    pub(crate) fn rendered(catalog: &Catalog, said: &Said<'_>) -> String {
        let id = said.id().strip_prefix("acme.").unwrap();
        let message = catalog.message(id).unwrap().message();
        let message = Message::parse(message, Syntax::Two).unwrap();
        let mut arguments = Arguments::new();
        for given in said.arguments() {
            let value = match given.argument() {
                Argument::Text(text) => Value::from(&**text),
                Argument::Whole(number) => Value::from(i64::try_from(number.get()).unwrap()),
                Argument::Decimal(decimal) => Value::from(decimal.as_str()),
                Argument::Instant(instant) => Value::from(instant.as_str()),
                Argument::Lasting(lasting) => Value::from(lasting.to_string()),
                Argument::Bytes(size) => Value::from(size.to_string()),
                Argument::List(list) => {
                    Value::from(list.texts().map(str::to_owned).collect::<Vec<_>>())
                }
                Argument::Name(name) => Value::from(name.as_str()),
                Argument::Said(said) => Value::from(rendered(catalog, said)),
                Argument::Withheld => panic!("a message withholds nothing itself"),
            };
            arguments = arguments.with(given.name(), value);
        }
        let formatter = Formatter::new("en".parse().unwrap())
            .isolating(false)
            .with(QUOTED, &Quoted);
        let written = formatter.format(&message, &arguments);
        assert_eq!(written.errors, Vec::new(), "{id}");
        written.to_string()
    }
}
