//! What was said, as the fields of a line of a log and the attributes of a
//! span: flat, as a logger that holds no object takes it.

use std::fmt;

use crate::json::EXACT;
use crate::{Argument, Marking, Said, Whole};

/// Where every field of what was said stands: beside the English a line
/// of a log holds, under the name a problem's document gives the same.
const ROOT: &str = "message.";

/// The value of a field, written as [`Said::json`] writes the argument it
/// is of, so that a reader of the log and a reader of the JSON read one
/// value.
///
/// Its `Debug` shows no text and no list of them, as an [`Argument`] shows
/// none.
#[derive(Clone, PartialEq, Eq)]
pub enum Field {
    /// A text, a phrase, a name, a decimal or an instant as it was written, a length
    /// of time as ISO 8601 writes it in seconds, `PT1.5S`, and a whole
    /// number past 2^53 − 1 as its digits.
    Text(String),
    /// A whole number or a size in bytes, within 2^53 − 1 either way: what
    /// every reader of a log holds exactly.
    Whole(i64),
    /// A list of texts.
    Texts(Vec<String>),
}

impl Field {
    /// The field `argument` is, whoever may see it, for whoever writes what
    /// was said in a shape of its own, as a binding writes an array of its
    /// language: none for a message, which is more than one field, and none
    /// for a value that is withheld.
    #[must_use]
    pub fn of(argument: &Argument<'_>) -> Option<Self> {
        let text = |written: &str| Some(Self::Text(written.to_owned()));
        match argument {
            Argument::Text(written) => text(written),
            Argument::Phrase(phrase) => text(phrase.as_str()),
            Argument::Decimal(decimal) => text(decimal.as_str()),
            Argument::Instant(instant) => text(instant.as_str()),
            Argument::Name(name) => text(name.as_str()),
            Argument::Lasting(lasting) => Some(Self::Text(format!("PT{}S", lasting.seconds()))),
            Argument::Whole(number) => Some(whole(*number)),
            Argument::Bytes(size) => Some(whole(size.get().into())),
            Argument::List(list) => Some(Self::Texts(list.texts().map(str::to_owned).collect())),
            Argument::Said(_) | Argument::Withheld => None,
        }
    }
}

impl fmt::Debug for Field {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Text(_) => f.write_str("Text([withheld])"),
            Self::Whole(number) => write!(f, "Whole({number})"),
            Self::Texts(texts) => write!(f, "Texts([withheld; {}])", texts.len()),
        }
    }
}

impl Said<'_> {
    /// What was said as the fields of a line of a log, or the attributes of
    /// a span, for whoever reads the message: `message.id`, and each public
    /// argument as `message.arguments.` and its name.
    ///
    /// A message within it is written the same way under its own name, as
    /// `message.arguments.fault.id`. A private argument is left out, and so
    /// is one that is withheld, so that a field never stands for a value a
    /// reader may not see. Each value is written as [`Field`] says, in the
    /// order the arguments were given.
    ///
    /// ```
    /// use lunarlight_said::{Field, Said, Whole};
    ///
    /// let said = Said::new("acme.name.too_long")
    ///     .public("most", Whole::from(128_u8))
    ///     .private("name", "Robert");
    /// assert_eq!(
    ///     said.fields(),
    ///     [
    ///         ("message.id".to_owned(), Field::Text("acme.name.too_long".to_owned())),
    ///         ("message.arguments.most".to_owned(), Field::Whole(128)),
    ///     ]
    /// );
    /// ```
    #[must_use]
    pub fn fields(&self) -> Vec<(String, Field)> {
        let mut fields = Vec::new();
        self.gather(ROOT, &mut fields);
        fields
    }

    fn gather(&self, under: &str, into: &mut Vec<(String, Field)>) {
        into.push((format!("{under}id"), Field::Text(self.id().to_owned())));
        for given in self.arguments() {
            if given.marking() == Marking::Private {
                continue;
            }
            let key = format!("{under}arguments.{}", given.name());
            match given.argument() {
                Argument::Said(said) => said.gather(&format!("{key}."), into),
                argument => {
                    if let Some(field) = Field::of(argument) {
                        into.push((key, field));
                    }
                }
            }
        }
    }
}

/// A number a double holds exactly as one, and any other as its digits, as
/// [`Said::json`] writes it.
fn whole(number: Whole) -> Field {
    match i64::try_from(number.get()) {
        Ok(exact) if number.get().unsigned_abs() <= EXACT => Field::Whole(exact),
        _ => Field::Text(number.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;
    use crate::{ByteSize, Decimal, Instant, Lasting, List, Name, Phrase};

    fn text(text: &str) -> Field {
        Field::Text(text.to_owned())
    }

    #[test]
    fn each_public_argument_is_a_field_beside_the_id() {
        let listed = ["a", "b"];
        let said = Said::new("acme.every")
            .public("text", "a letter")
            .public("phrase", Phrase::of("wait"))
            .public("name", Name::of("stripe"))
            .public("whole", Whole::from(-7_i8))
            .public("decimal", Decimal::written("1.10").unwrap())
            .public(
                "instant",
                Instant::written("2026-01-02T15:04:06.5+01:00").unwrap(),
            )
            .public("lasting", Lasting::of(Duration::from_millis(1500)))
            .public("bytes", ByteSize::of(4096))
            .public("list", List::of(&listed[..]));
        let key = |name: &str| format!("message.arguments.{name}");
        assert_eq!(
            said.fields(),
            [
                ("message.id".to_owned(), text("acme.every")),
                (key("text"), text("a letter")),
                (key("phrase"), text("wait")),
                (key("name"), text("stripe")),
                (key("whole"), Field::Whole(-7)),
                (key("decimal"), text("1.10")),
                (key("instant"), text("2026-01-02T15:04:06.5+01:00")),
                (key("lasting"), text("PT1.5S")),
                (key("bytes"), Field::Whole(4096)),
                (
                    key("list"),
                    Field::Texts(vec!["a".to_owned(), "b".to_owned()])
                ),
            ]
        );
    }

    #[test]
    fn a_private_or_withheld_argument_is_no_field_however_deep() {
        let within = Said::new("acme.inner")
            .private("path", "/home/robert")
            .public("most", Whole::from(3_u8));
        let said = Said::new("acme.outer")
            .private("name", "Robert")
            .public("fault", within.clone())
            .private("hidden", within)
            .public("gone", Argument::Withheld);
        assert_eq!(
            said.fields(),
            [
                ("message.id".to_owned(), text("acme.outer")),
                ("message.arguments.fault.id".to_owned(), text("acme.inner")),
                (
                    "message.arguments.fault.arguments.most".to_owned(),
                    Field::Whole(3)
                ),
            ]
        );
    }

    #[test]
    fn a_whole_number_past_what_a_double_holds_is_its_digits() {
        let past = Said::new("acme.past")
            .public("over", Whole::from(9_007_199_254_740_992_u64))
            .public("under", Whole::from(-9_007_199_254_740_992_i64))
            .public("most", Whole::from(9_007_199_254_740_991_u64))
            .public("bytes", ByteSize::of(u64::MAX));
        let values: Vec<Field> = past.fields().into_iter().map(|(_, value)| value).collect();
        assert_eq!(
            values,
            [
                text("acme.past"),
                text("9007199254740992"),
                text("-9007199254740992"),
                Field::Whole(9_007_199_254_740_991),
                text("18446744073709551615"),
            ]
        );
    }

    #[test]
    fn an_argument_is_a_field_alone_but_a_message_and_one_withheld() {
        assert_eq!(Field::of(&Argument::from("a")), Some(text("a")));
        assert_eq!(
            Field::of(&Argument::from(Whole::from(7_u8))),
            Some(Field::Whole(7))
        );
        assert_eq!(Field::of(&Argument::Said(Said::new("acme.inner"))), None);
        assert_eq!(Field::of(&Argument::Withheld), None);
    }

    #[test]
    fn a_field_shows_no_text_in_its_debug() {
        let shown = format!(
            "{:?} {:?} {:?}",
            text("s3cret"),
            Field::Texts(vec!["s3cret".to_owned()]),
            Field::Whole(7)
        );
        assert_eq!(shown, "Text([withheld]) Texts([withheld; 1]) Whole(7)");
    }
}
