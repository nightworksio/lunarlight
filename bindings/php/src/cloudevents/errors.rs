//! Why something is no event, the mode of a message and what an event's
//! data is, each by the names every language gives them.

use crate::entries::runtime_exception;
use crate::http::refusal::{kinds, refusal};
#[cfg(feature = "problem")]
use crate::problem::{Explain, PhpInterfaceExplain};
use crate::thrown::thrown_by_factories;

kinds!(
    /// Why something is no event of CloudEvents 1.0.
    Reason = "Lunarlight\\CloudEvents\\Reason", default Json, [
        /// The document is not JSON.
        Json = "Json": "json",
        /// An attribute, a member of an object or the `Content-Type` is
        /// given twice, which readers settle differently.
        Repeated = "Repeated": "repeated",
        /// There are more bytes than are read.
        TooLarge = "TooLarge": "too_large",
        /// The JSON nests deeper than is read.
        TooDeep = "TooDeep": "too_deep",
        /// An event has more extensions than are taken.
        TooManyExtensions = "TooManyExtensions": "too_many_extensions",
        /// A batch holds more events than are read.
        TooManyEvents = "TooManyEvents": "too_many_events",
        /// An event is not a JSON object.
        NotAnEvent = "NotAnEvent": "not_an_event",
        /// A batch is not a JSON array.
        NotABatch = "NotABatch": "not_a_batch",
        /// The message is in an event format that is not JSON.
        Mode = "Mode": "mode",
        /// A required attribute is missing.
        Missing = "Missing": "missing",
        /// The attribute is empty, which only one that is left out may say.
        Empty = "Empty": "empty",
        /// The version is one nobody here reads: only `1.0` is.
        SpecVersion = "SpecVersion": "spec_version",
        /// A name is no attribute's: not of lower-case letters and digits,
        /// too long, or one this event cannot carry there.
        Name = "Name": "name",
        /// The attribute is of a type it does not have.
        Type = "Type": "type",
        /// The attribute holds a character no attribute may.
        Characters = "Characters": "characters",
        /// The header of the attribute is not ASCII, or its escapes write
        /// no text.
        Escape = "Escape": "escape",
        /// The attribute is no URI, or no reference to one.
        Uri = "Uri": "uri",
        /// The attribute is no media type.
        MediaType = "MediaType": "media_type",
        /// The attribute is no moment as RFC 3339 writes one.
        Time = "Time": "time",
        /// The data is not of the kind its media type says it is.
        Data = "Data": "data",
        /// The event has both `data` and `data_base64`.
        BothData = "BothData": "both_data",
        /// The data is not in base64.
        Base64 = "Base64": "base64",
        /// The data is a text its media type gives another character
        /// encoding than UTF-8.
        Charset = "Charset": "charset",
    ]
);

refusal!(
    /// Why something is no event of CloudEvents 1.0: the reason, the
    /// attribute it is about, and the place of its event in a batch. It
    /// holds no value of an attribute and nothing of the data, so it may be
    /// printed.
    CloudEventError = "Lunarlight\\CloudEvents\\CloudEventError" extends runtime_exception "\\RuntimeException",
    told lunarlight_cloudevents::Error, reason Reason, with {
        /// The attribute it is about, where it is about one whose name can
        /// be given: a name that is no attribute's is not quoted.
        #[php(getter)]
        pub fn get_attribute(&self) -> Option<String> {
            let refusal = self.refusal.as_ref()?;
            refusal.attribute().map(str::to_owned)
        }

        /// The place of the event it is about in its batch, the first being
        /// 0.
        #[php(getter)]
        pub fn get_event(&self) -> Option<i64> {
            let refusal = self.refusal.as_ref()?;
            refusal.event().map(crate::number::whole)
        }
    }
);

kinds!(
    /// How a message carries events.
    Mode = "Lunarlight\\CloudEvents\\Mode", default Binary, [
        /// One event, its attributes in headers and its data the body.
        Binary = "Binary": "binary",
        /// One event, whole in the body as a document.
        Structured = "Structured": "structured",
        /// Any number of events, in the body as one document. A sender uses
        /// it only where its receiver asked for it.
        Batched = "Batched": "batched",
    ]
);

crate::mirrored::mirrored!(
    Mode,
    lunarlight_cloudevents::Mode,
    of_read,
    [Binary, Structured, Batched]
);

kinds!(
    /// What an event's data is.
    DataKind = "Lunarlight\\CloudEvents\\DataKind", default Json, [
        /// A value of JSON, as the text that writes it.
        Json = "Json": "json",
        /// A text of another media type.
        Text = "Text": "text",
        /// Bytes.
        Bytes = "Bytes": "bytes",
    ]
);
