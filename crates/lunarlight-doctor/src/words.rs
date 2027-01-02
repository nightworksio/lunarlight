//! One sentence of a report, with the message that says it where one does.

use std::fmt;

use lunarlight_json::{Node, Value};
use lunarlight_said::{Message, Said, Says as _, Sentence};
use serde::ser::Error as _;
use serde::{Serialize, Serializer};
use serde_json::value::RawValue;

use crate::report::Extension;

/// What a check says in one sentence, or what it is titled: a text, or a
/// message a catalog holds in the languages of its readers.
///
/// Every part of a [`Finding`](crate::Finding) takes either. A text is said
/// as it is, whoever reads the report. A message is said in English, and in
/// the language of a reader where [`Report::translated`](crate::Report::translated)
/// puts it in one; and the JSON report writes its id and its public arguments
/// beside the English, so that a program can say it in a language of its own.
///
/// ```
/// use lunarlight_doctor::{Finding, Report};
/// use lunarlight_said::Message;
///
/// let path = "app.toml";
/// let reads = Message::new("acme.config.reads", format!("{path} reads.")).public("path", path);
/// let mut report = Report::new("acme doctor");
/// report.push("config", "The config", Finding::ok(reads));
/// let dutch = report.translated(&|said| match said.id() {
///     "acme.config.reads" => Some("app.toml is leesbaar.".to_owned()),
///     _ => None,
/// });
/// assert_eq!(report.checks()[0].finding().what(), "app.toml reads.");
/// assert_eq!(dutch.checks()[0].finding().what(), "app.toml is leesbaar.");
/// ```
///
/// The English is written whole, a private argument with it, as the person
/// who runs a doctor may read all it found. So what no report may hold goes
/// in no sentence: it is a finding's evidence, which a secret is shown in as
/// its redaction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Words {
    /// The sentence, in the language it was put in.
    text: String,
    /// Its English, where it was put in another language.
    english: Option<String>,
    message: Option<Held>,
}

/// The message a sentence is said by.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Held {
    /// One of this program's, which a catalog puts in a language.
    Said(Said<'static>),
    /// One of a program in another language, as JSON.
    Written(Extension),
}

impl Words {
    /// The same sentence, said by the message `node` writes as
    /// `lunarlight_said::Said::json` writes one, or nothing where it writes
    /// none.
    ///
    /// The report writes it as it is, and puts it in no language, as only
    /// the program that made it has its catalog.
    pub(crate) fn written(&self, node: &Node<'_>) -> Option<Self> {
        if !is_message(node) {
            return None;
        }
        Some(Self {
            message: Some(Held::Written(Extension::of(node.raw()).ok()?)),
            ..self.clone()
        })
    }

    /// The sentence, in the language it was put in.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.text
    }

    /// Its English, whatever language it was put in.
    #[must_use]
    pub fn english(&self) -> &str {
        self.english.as_deref().unwrap_or(&self.text)
    }

    /// What it says in no language, where a message of this program says it.
    #[must_use]
    pub const fn said(&self) -> Option<&Said<'static>> {
        match &self.message {
            Some(Held::Said(said)) => Some(said),
            _ => None,
        }
    }

    /// The sentence `english`, which says what `said` does.
    #[cfg(feature = "problem")]
    pub(crate) fn saying(english: &str, said: &Said<'static>) -> Self {
        Self {
            text: english.to_owned(),
            english: None,
            message: Some(Held::Said(said.clone())),
        }
    }

    /// The message it is said by, as a report writes it.
    pub(crate) const fn held(&self) -> Option<&Held> {
        self.message.as_ref()
    }

    /// The same sentence as `say` puts it, and as it is where it is a text
    /// or `say` has no words for it.
    pub(crate) fn told(&self, say: &dyn Fn(&Said<'_>) -> Option<String>) -> Self {
        let Some(text) = self.said().and_then(say) else {
            return self.clone();
        };
        Self {
            text,
            english: Some(self.english().to_owned()),
            message: self.message.clone(),
        }
    }
}

/// Whether `node` is a message as `Said::json` writes one: an object of an
/// `id` and its `arguments` alone.
fn is_message(node: &Node<'_>) -> bool {
    let Value::Object(message) = node.value() else {
        return false;
    };
    let named = message.get("id").and_then(|id| id.as_str());
    let Some(Value::Object(given)) = message.get("arguments").map(|given| given.value()) else {
        return false;
    };
    message.members().count() == 2
        && named.is_some_and(|id| !id.is_empty())
        && given.members().all(|argument| is_argument(&argument))
}

/// Whether `node` is an argument as `Said::json` writes one: a text, a
/// number, several texts, another message, or `null` for a private one.
fn is_argument(node: &Node<'_>) -> bool {
    match node.value() {
        Value::Null | Value::Number(_) | Value::String(_) => true,
        Value::Array(texts) => texts.items().all(|text| text.as_str().is_some()),
        Value::Object(_) => is_message(node),
        Value::Bool(_) => false,
    }
}

impl fmt::Display for Words {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.text)
    }
}

impl Serialize for Words {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.text)
    }
}

impl Serialize for Held {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            // What a message writes is JSON, so none is refused here.
            Self::Said(said) => RawValue::from_string(said.json())
                .map_err(S::Error::custom)?
                .serialize(serializer),
            Self::Written(message) => message.raw().serialize(serializer),
        }
    }
}

impl From<String> for Words {
    fn from(text: String) -> Self {
        Self {
            text,
            english: None,
            message: None,
        }
    }
}

impl From<&str> for Words {
    fn from(text: &str) -> Self {
        Self::from(text.to_owned())
    }
}

impl From<&String> for Words {
    fn from(text: &String) -> Self {
        Self::from(text.as_str())
    }
}

impl From<Message<'_>> for Words {
    fn from(message: Message<'_>) -> Self {
        Self {
            text: message.english().to_owned(),
            english: None,
            message: Some(Held::Said(message.said().into_owned())),
        }
    }
}

impl From<Sentence<'_>> for Words {
    fn from(sentence: Sentence<'_>) -> Self {
        Self::from(Message::from(sentence))
    }
}

#[cfg(test)]
mod tests {
    use lunarlight_said::Whole;
    use serde_json::json;

    use super::*;

    /// `words` and the message it is said by, as a report writes each.
    fn written(words: &Words) -> (serde_json::Value, serde_json::Value) {
        (
            serde_json::to_value(words).unwrap(),
            serde_json::to_value(words.held()).unwrap(),
        )
    }

    #[test]
    fn a_text_is_said_by_no_message() {
        let text = String::from("It reads.");
        for words in [
            Words::from("It reads."),
            Words::from(&text),
            Words::from(text.clone()),
        ] {
            assert_eq!(
                (words.as_str(), words.english()),
                ("It reads.", "It reads.")
            );
            assert_eq!(words.to_string(), "It reads.");
            assert_eq!(words.said(), None);
            assert_eq!(written(&words), (json!("It reads."), json!(null)));
            assert_eq!(words.told(&|_| Some("Het.".to_owned())), words);
        }
    }

    #[test]
    fn a_message_is_said_in_english_and_written_with_its_id_and_public_arguments() {
        let message = Message::new("acme.read", "7 of a.toml".to_owned())
            .public("keys", Whole::from(7_u64))
            .private("path", "a.toml");
        let words = Words::from(message);
        assert_eq!(
            (words.as_str(), words.english()),
            ("7 of a.toml", "7 of a.toml")
        );
        assert_eq!(words.said().map(Said::id), Some("acme.read"));
        let said = json!({ "id": "acme.read", "arguments": { "keys": 7, "path": null } });
        assert_eq!(written(&words), (json!("7 of a.toml"), said));
        let sentence = Words::from(Sentence::plain("acme.held", "It holds."));
        assert_eq!(sentence.said().map(Said::id), Some("acme.held"));
        assert_eq!(sentence.as_str(), "It holds.");
    }

    #[test]
    fn a_message_put_in_a_language_keeps_its_english_and_its_id() {
        let words = Words::from(Message::plain("acme.held", "It holds."));
        let told = words.told(&|said| (said.id() == "acme.held").then(|| "Het klopt.".to_owned()));
        assert_eq!((told.as_str(), told.english()), ("Het klopt.", "It holds."));
        assert_eq!(told.said(), words.said());
        let again = told.told(&|_| Some("Es stimmt.".to_owned()));
        assert_eq!(
            (again.as_str(), again.english()),
            ("Es stimmt.", "It holds.")
        );
        assert_eq!(words.told(&|_| None), words);
    }

    /// The sentence `It reads.`, said by the message `written` is.
    fn read(written: &str) -> Option<Words> {
        let document = lunarlight_json::parse(written, &lunarlight_json::Options::new());
        Words::from("It reads.").written(&document.unwrap().root())
    }

    #[test]
    fn a_message_of_another_program_is_written_as_it_is_and_put_in_no_language() {
        let message = r#"{ "id": "acme.read", "arguments": { "keys": 7, "files": ["a", "b"], "path": null,
            "why": { "id": "acme.why", "arguments": {} } } }"#;
        let words = read(message).unwrap();
        assert_eq!((words.as_str(), words.said()), ("It reads.", None));
        let same: serde_json::Value = serde_json::from_str(message).unwrap();
        assert_eq!(written(&words), (json!("It reads."), same));
        assert_eq!(words.told(&|_| Some("Het.".to_owned())), words);
    }

    #[test]
    fn what_is_no_message_says_no_sentence() {
        for other in [
            "[]",
            "{}",
            r#"{"id":"acme.read"}"#,
            r#"{"arguments":{}}"#,
            r#"{"id":"","arguments":{}}"#,
            r#"{"id":7,"arguments":{}}"#,
            r#"{"id":"acme.read","arguments":[]}"#,
            r#"{"id":"acme.read","arguments":{},"text":"It reads."}"#,
            r#"{"id":"acme.read","arguments":{"up":true}}"#,
            r#"{"id":"acme.read","arguments":{"files":["a",1]}}"#,
            r#"{"id":"acme.read","arguments":{"why":{"id":"acme.why"}}}"#,
        ] {
            assert_eq!(read(other), None, "{other}");
        }
    }
}
