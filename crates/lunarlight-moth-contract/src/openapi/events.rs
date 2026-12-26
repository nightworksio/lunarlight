//! A stream of server-sent events, as each version of `OpenAPI` says it.
//!
//! `OpenAPI` 3.2 says what each event of a stream is, in the `itemSchema`
//! of its media type. An event is an object of its fields once it is
//! parsed, `data` a string among them, so what that string holds is its
//! `contentSchema`: JSON of the event's type.
//!
//! `OpenAPI` 3.1 has no word for the items of a stream. A document of 3.1
//! names the type of the data as the `schema` of the media type, by a
//! convention of this crate, and leaves `itemSchema` out:
//! [`Contract::unsaid`] lists each place it does.

use lunarlight_json::{New, Node, Pointer};

use super::{Version, schema};
use crate::any::{Reason, Skipped};
use crate::contract::Contract;
use crate::media::{EVENTS, JSON, is_json};
use crate::operation::Form;

/// The member of a media type that says what each item of a stream is.
pub(crate) const ITEM: &str = "itemSchema";

/// The field of an event that holds its data.
pub(crate) const DATA: &str = "data";

/// The media type of a stream of events whose data is each JSON of the
/// type at `place`, in `version`.
pub(super) fn written(place: &str, version: Version) -> New<'_> {
    let (key, said) = match version {
        Version::V3_1 => ("schema", schema(place)),
        Version::V3_2 => (ITEM, event(place)),
    };
    New::Object(vec![(key, said)])
}

/// The schema of an event whose data is JSON of the type at `place`.
fn event(place: &str) -> New<'_> {
    let data = New::Object(vec![
        ("type", New::String("string")),
        ("contentMediaType", New::String(JSON)),
        ("contentSchema", schema(place)),
    ]);
    New::Object(vec![
        ("type", New::String("object")),
        ("properties", New::Object(vec![(DATA, data)])),
        ("required", New::Array(vec![New::String(DATA)])),
    ])
}

/// The schema of the data of each event, as the media type `media` of a
/// document of `version` says it.
pub(super) fn read(media: Node<'_>, version: Version) -> Option<Node<'_>> {
    match version {
        Version::V3_1 => media.get("schema".into()),
        Version::V3_2 => data(media.get(ITEM.into())?),
    }
}

/// The schema of the JSON that the data of an event of the schema `item`
/// holds, where it says one.
pub(crate) fn data(item: Node<'_>) -> Option<Node<'_>> {
    let data = item.get("properties".into())?.get(DATA.into())?;
    let media = data.get("contentMediaType".into())?;
    let json = is_json(&media.as_str()?.to_ascii_lowercase());
    data.get("contentSchema".into()).filter(|_| json)
}

impl Contract {
    /// Each part of the contract that `version` of `OpenAPI` has no word
    /// for, and that a document of it leaves out: in `V3_1`, the
    /// `itemSchema` of each stream of events, in the order the operations
    /// were added.
    ///
    /// ```
    /// use lunarlight_moth_contract::{Contract, Operation, Reason, Typed, Version};
    ///
    /// struct Note;
    ///
    /// impl Typed for Note {
    ///     const NAME: &str = "Note";
    ///     const SCHEMA: &str = r#"{"type": "object", "properties": {"text": {"type": "string"}}}"#;
    /// }
    ///
    /// let contract = Contract::new()
    ///     .with(Operation::get("follow notes", "/notes/events").streams::<Note>(200))?;
    /// let unsaid = contract.unsaid(Version::V3_1);
    /// assert_eq!(unsaid[0].reason(), Reason::Unsaid);
    /// assert_eq!(
    ///     unsaid[0].at(),
    ///     "/paths/~1notes~1events/get/responses/200/content/text~1event-stream/itemSchema"
    /// );
    /// assert_eq!(contract.unsaid(Version::V3_2).len(), 0);
    /// # Ok::<(), lunarlight_moth_contract::Error>(())
    /// ```
    #[must_use]
    pub fn unsaid(&self, version: Version) -> Vec<Skipped> {
        if version != Version::V3_1 {
            return Vec::new();
        }
        let mut unsaid = Vec::new();
        for operation in &self.operations {
            let successes = operation.successes.iter();
            for stream in successes.filter(|success| success.form == Form::Events) {
                let at = Pointer::root()
                    .child("paths")
                    .child(&operation.template)
                    .child(operation.method.key())
                    .child("responses")
                    .child(stream.status.to_string())
                    .child("content")
                    .child(EVENTS)
                    .child(ITEM);
                unsaid.push(Skipped::new(Reason::Unsaid, at.to_string()));
            }
        }
        unsaid
    }
}

#[cfg(test)]
mod tests;
