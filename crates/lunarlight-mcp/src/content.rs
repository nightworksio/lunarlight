//! What the application answers a question with: what a tool gave, what a
//! resource holds, and the messages of a prompt.

use std::fmt;

use lunarlight_encoding::encode_base64;
use lunarlight_json::New;

use crate::revision::Revision;

/// What a resource holds: text, or bytes, at its URI and of its media type.
#[derive(Clone, PartialEq, Eq)]
pub struct Contents {
    uri: String,
    mime: Option<String>,
    /// Whether [`body`](Self::body) is bytes in base64, and no text.
    blob: bool,
    body: String,
}

impl Contents {
    /// The text `text` of the resource at `uri`, of the media type `mime`
    /// where it has one.
    #[must_use]
    pub fn text(uri: &str, mime: Option<&str>, text: &str) -> Self {
        Self {
            uri: uri.to_owned(),
            mime: mime.map(str::to_owned),
            blob: false,
            body: text.to_owned(),
        }
    }

    /// The bytes `bytes` of the resource at `uri`, of the media type
    /// `mime` where it has one. They are written as base64, as the
    /// protocol carries bytes.
    #[must_use]
    pub fn blob(uri: &str, mime: Option<&str>, bytes: &[u8]) -> Self {
        Self {
            uri: uri.to_owned(),
            mime: mime.map(str::to_owned),
            blob: true,
            body: encode_base64(bytes),
        }
    }

    /// The contents as the protocol writes them.
    pub(crate) fn value(&self) -> New<'_> {
        let mut members = vec![("uri", New::String(&self.uri))];
        if let Some(mime) = &self.mime {
            members.push(("mimeType", New::String(mime)));
        }
        let key = if self.blob { "blob" } else { "text" };
        members.push((key, New::String(&self.body)));
        New::Object(members)
    }
}

/// Whether it is text or bytes and how long, never what it holds: a
/// resource may be a credential's file.
impl fmt::Debug for Contents {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Contents")
            .field("blob", &self.blob)
            .field("bytes", &self.body.len())
            .finish_non_exhaustive()
    }
}

/// One block of what a tool gave or of a prompt's message.
#[derive(Clone, PartialEq, Eq)]
pub struct Content(Block);

/// What a block is.
#[derive(Clone, PartialEq, Eq)]
enum Block {
    Text(String),
    /// An image or a sound: `kind` is `image` or `audio`, and `data` its
    /// bytes in base64.
    Media {
        kind: &'static str,
        data: String,
        mime: String,
    },
    Link {
        uri: String,
        name: String,
        mime: Option<String>,
    },
    Embedded(Contents),
}

impl Content {
    /// The text `text`.
    #[must_use]
    pub fn text(text: &str) -> Self {
        Self(Block::Text(text.to_owned()))
    }

    /// The image whose bytes are `bytes`, of the media type `mime`.
    #[must_use]
    pub fn image(bytes: &[u8], mime: &str) -> Self {
        Self::media("image", bytes, mime)
    }

    /// The sound whose bytes are `bytes`, of the media type `mime`.
    #[must_use]
    pub fn audio(bytes: &[u8], mime: &str) -> Self {
        Self::media("audio", bytes, mime)
    }

    /// A link to the resource at `uri`, named `name`, of the media type
    /// `mime` where it has one. A link has a form from `2025-06-18` on.
    #[must_use]
    pub fn link(uri: &str, name: &str, mime: Option<&str>) -> Self {
        Self(Block::Link {
            uri: uri.to_owned(),
            name: name.to_owned(),
            mime: mime.map(str::to_owned),
        })
    }

    /// The resource `contents`, carried within the block.
    #[must_use]
    pub const fn embedded(contents: Contents) -> Self {
        Self(Block::Embedded(contents))
    }

    /// `bytes` of the media type `mime`, as the block `kind` names.
    fn media(kind: &'static str, bytes: &[u8], mime: &str) -> Self {
        Self(Block::Media {
            kind,
            data: encode_base64(bytes),
            mime: mime.to_owned(),
        })
    }

    /// Whether `revision` has a form for the block: a link came with
    /// `2025-06-18`.
    pub(crate) fn fits(&self, revision: Revision) -> bool {
        !matches!(self.0, Block::Link { .. }) || revision >= Revision::June2025
    }

    /// The block as the protocol writes it.
    pub(crate) fn value(&self) -> New<'_> {
        New::Object(match &self.0 {
            Block::Text(text) => vec![("type", New::String("text")), ("text", New::String(text))],
            Block::Media { kind, data, mime } => vec![
                ("type", New::String(kind)),
                ("data", New::String(data)),
                ("mimeType", New::String(mime)),
            ],
            Block::Link { uri, name, mime } => {
                let mut members = vec![
                    ("type", New::String("resource_link")),
                    ("uri", New::String(uri)),
                    ("name", New::String(name)),
                ];
                if let Some(mime) = mime {
                    members.push(("mimeType", New::String(mime)));
                }
                members
            }
            Block::Embedded(contents) => vec![
                ("type", New::String("resource")),
                ("resource", contents.value()),
            ],
        })
    }
}

/// The kind of block and how long it is, never what it says.
impl fmt::Debug for Content {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (kind, bytes) = match &self.0 {
            Block::Text(text) => ("text", text.len()),
            Block::Media { kind, data, .. } => (*kind, data.len()),
            Block::Link { uri, .. } => ("resource_link", uri.len()),
            Block::Embedded(contents) => ("resource", contents.body.len()),
        };
        f.debug_struct("Content")
            .field("kind", &kind)
            .field("bytes", &bytes)
            .finish()
    }
}

/// What a tool gave: its blocks, what it gave as a JSON object where it
/// has structure, and whether it is the tool's own failure.
#[derive(Clone, PartialEq, Eq)]
pub struct ToolResult {
    pub(crate) content: Vec<Content>,
    pub(crate) structured: Option<String>,
    pub(crate) failed: bool,
}

impl ToolResult {
    /// What a tool gave, as `content`.
    #[must_use]
    pub const fn new(content: Vec<Content>) -> Self {
        Self {
            content,
            structured: None,
            failed: false,
        }
    }

    /// The same, with what it gave as the JSON object `json`, which is
    /// read when the result is handed to its session.
    #[must_use]
    pub fn structured(mut self, json: &str) -> Self {
        self.structured = Some(json.to_owned());
        self
    }

    /// The same, as the tool's own failure, which its blocks tell of and
    /// a model may correct itself by.
    #[must_use]
    pub const fn failed(mut self) -> Self {
        self.failed = true;
        self
    }
}

/// How many blocks and how many bytes of structure, never what they say.
impl fmt::Debug for ToolResult {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ToolResult")
            .field("content", &self.content)
            .field(
                "structured_bytes",
                &self.structured.as_ref().map(String::len),
            )
            .field("failed", &self.failed)
            .finish()
    }
}

/// The messages of a prompt, each said by the user or by the assistant.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Prompted {
    pub(crate) description: Option<String>,
    /// Each message: whether the assistant says it, and what it is.
    pub(crate) messages: Vec<(bool, Content)>,
}

impl Prompted {
    /// A prompt with no messages yet.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The same, described as `description`.
    #[must_use]
    pub fn description(mut self, description: &str) -> Self {
        self.description = Some(description.to_owned());
        self
    }

    /// The same, with `content` said by the user after its messages.
    #[must_use]
    pub fn user(mut self, content: Content) -> Self {
        self.messages.push((false, content));
        self
    }

    /// The same, with `content` said by the assistant after its messages.
    #[must_use]
    pub fn assistant(mut self, content: Content) -> Self {
        self.messages.push((true, content));
        self
    }
}

/// What the application answers a question with.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Outcome {
    /// What the tool that was called gave.
    Tool(ToolResult),
    /// What the resource that was read holds, a part for each of its
    /// contents.
    Resource(Vec<Contents>),
    /// The messages of the prompt that was asked for.
    Prompt(Prompted),
    /// There is no resource at the URI that was read.
    NotFound,
    /// The application failed, and says no more of it to the client.
    Failed,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_block_is_written_as_the_protocol_writes_it() {
        assert_eq!(
            Content::text("a \"b\"").value().compact(),
            r#"{"type":"text","text":"a \"b\""}"#
        );
        assert_eq!(
            Content::image(b"foo", "image/png").value().compact(),
            r#"{"type":"image","data":"Zm9v","mimeType":"image/png"}"#
        );
        assert_eq!(
            Content::audio(b"fo", "audio/wav").value().compact(),
            r#"{"type":"audio","data":"Zm8=","mimeType":"audio/wav"}"#
        );
        assert_eq!(
            Content::link("file:///a", "a", Some("text/plain"))
                .value()
                .compact(),
            r#"{"type":"resource_link","uri":"file:///a","name":"a","mimeType":"text/plain"}"#
        );
        assert_eq!(
            Content::link("file:///a", "a", None).value().compact(),
            r#"{"type":"resource_link","uri":"file:///a","name":"a"}"#
        );
        let embedded = Content::embedded(Contents::text("file:///a", Some("text/plain"), "hi"));
        assert_eq!(
            embedded.value().compact(),
            r#"{"type":"resource","resource":{"uri":"file:///a","mimeType":"text/plain","text":"hi"}}"#
        );
        assert_eq!(
            Contents::blob("file:///b", None, b"foo").value().compact(),
            r#"{"uri":"file:///b","blob":"Zm9v"}"#
        );
        assert_eq!(
            Contents::text("file:///c", None, "").value().compact(),
            r#"{"uri":"file:///c","text":""}"#
        );
    }

    #[test]
    fn a_link_has_a_form_from_june_2025_on_and_every_other_block_always() {
        let link = Content::link("file:///a", "a", None);
        assert!(!link.fits(Revision::March2025));
        assert!(link.fits(Revision::June2025));
        assert!(link.fits(Revision::November2025));
        for block in [
            Content::text("a"),
            Content::image(b"a", "image/png"),
            Content::embedded(Contents::text("a", None, "a")),
        ] {
            assert!(block.fits(Revision::March2025));
            assert!(block.fits(Revision::November2025));
        }
    }

    #[test]
    fn nothing_prints_what_it_holds() {
        let secret = "hunter2-hunter2";
        let shown = format!(
            "{:?} {:?} {:?} {:?} {:?} {:?}",
            Content::text(secret),
            Content::link(secret, secret, Some(secret)),
            Content::embedded(Contents::text(secret, Some(secret), secret)),
            Contents::text(secret, Some(secret), secret),
            ToolResult::new(vec![Content::text(secret)]).structured(secret),
            Outcome::Prompt(Prompted::new().description("d").user(Content::text(secret))),
        );
        assert!(!shown.contains("hunter2"), "{shown}");
        assert_eq!(
            format!("{:?}", Content::text("abc")),
            r#"Content { kind: "text", bytes: 3 }"#
        );
        assert_eq!(
            format!("{:?}", Content::image(b"foo", "image/png")),
            r#"Content { kind: "image", bytes: 4 }"#
        );
        assert_eq!(
            format!("{:?}", Contents::blob("u", None, b"foo")),
            "Contents { blob: true, bytes: 4, .. }"
        );
        assert_eq!(
            format!(
                "{:?}",
                ToolResult::new(Vec::new()).structured("{}").failed()
            ),
            "ToolResult { content: [], structured_bytes: Some(2), failed: true }"
        );
    }

    #[test]
    fn a_result_and_a_prompt_keep_what_they_were_given() {
        let result = ToolResult::new(vec![Content::text("a")]);
        assert_eq!(result.content, [Content::text("a")]);
        assert_eq!(result.structured, None);
        assert!(!result.failed);
        let result = result.structured("{\"a\": 1}").failed();
        assert_eq!(result.structured.as_deref(), Some("{\"a\": 1}"));
        assert!(result.failed);

        let prompted = Prompted::new()
            .description("A review.")
            .user(Content::text("u"))
            .assistant(Content::text("a"));
        assert_eq!(prompted.description.as_deref(), Some("A review."));
        assert_eq!(
            prompted.messages,
            [(false, Content::text("u")), (true, Content::text("a"))]
        );
        assert_eq!(Prompted::new(), Prompted::default());
        assert_eq!(Prompted::new().messages, Vec::new());
    }
}
