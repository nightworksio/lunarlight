//! Which format a text is in, told by its media type.

use lunarlight_http::media::{MediaReading, MediaType, TEXT};
use lunarlight_said::Message;

use crate::messages;

/// The media type of `OpenMetrics`, beneath its parameters.
const OPEN_METRICS: &str = "application/openmetrics-text";

/// The media type of the protocol buffers, beneath its parameters.
const PROTOBUF: &str = "application/vnd.google.protobuf";

/// The versions of `OpenMetrics` that are experimental in Prometheus, and are
/// written in another grammar.
const EXPERIMENTAL: [&str; 2] = ["2.0.0", "2.0.0-rc"];

/// A text format of metrics.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Format {
    /// Prometheus' text format, `text/plain`: version 0.0.4, and version
    /// 1.0.0, which is the same with names in UTF-8 between quotes.
    Text,
    /// `OpenMetrics`, `application/openmetrics-text`, versions 0.0.1 and 1.0.0.
    OpenMetrics,
}

impl Format {
    /// What a scraper sends as its `Accept`, so that a program that writes
    /// both answers in `OpenMetrics`, which has the most to say, and any other
    /// in what it writes.
    pub const ACCEPT: &str = "application/openmetrics-text;version=1.0.0;escaping=allow-utf-8;q=0.6,application/openmetrics-text;version=0.0.1;q=0.5,text/plain;version=1.0.0;escaping=allow-utf-8;q=0.4,text/plain;version=0.0.4;q=0.3,*/*;q=0.2";

    /// The format a `Content-Type` names, read as Prometheus reads it: by
    /// the type, and by the version only where it is an experimental one.
    ///
    /// # Errors
    ///
    /// [`MediaError`] where it names none that is read. An answer with no
    /// `Content-Type` is refused as an empty one: a caller that knows the
    /// program takes the format itself.
    pub fn told_by(content_type: &str) -> Result<Self, MediaError> {
        let media =
            MediaType::read(content_type, MediaReading::Lenient).ok_or(MediaError::Unnamed)?;
        match media.essence() {
            TEXT => Ok(Self::Text),
            OPEN_METRICS => match media.parameter("version") {
                Some(version) if EXPERIMENTAL.contains(&version) => Err(MediaError::Experimental),
                _ => Ok(Self::OpenMetrics),
            },
            PROTOBUF => Err(MediaError::Protobuf),
            _ => Err(MediaError::Other),
        }
    }

    /// The format's name: `text` or `open_metrics`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Text => "text",
            Self::OpenMetrics => "open_metrics",
        }
    }
}

/// Why a `Content-Type` names no format that is read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum MediaError {
    /// It is empty, or no media type at all.
    Unnamed,
    /// It names Prometheus' protocol buffers, which are not read.
    Protobuf,
    /// It names `OpenMetrics` 2.0, which Prometheus has as an experiment.
    Experimental,
    /// It names something that is no format of metrics.
    Other,
}

impl MediaError {
    /// The kind's name, in `snake_case`: the same in every language.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::Unnamed => "unnamed",
            Self::Protobuf => "protobuf",
            Self::Experimental => "experimental",
            Self::Other => "other",
        }
    }
}

impl MediaError {
    fn message(self) -> Message<'static> {
        match self {
            Self::Unnamed => messages::media_unnamed(),
            Self::Protobuf => messages::media_protobuf(),
            Self::Experimental => messages::media_experimental(),
            Self::Other => messages::media_other(),
        }
    }
}

lunarlight_said::says!(MediaError);

impl std::error::Error for MediaError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_format_and_a_refusal_have_their_names() {
        assert_eq!(Format::Text.name(), "text");
        assert_eq!(Format::OpenMetrics.name(), "open_metrics");
        for (error, kind, said) in [
            (
                MediaError::Unnamed,
                "unnamed",
                "the metrics have no media type",
            ),
            (
                MediaError::Protobuf,
                "protobuf",
                "the metrics are in protocol buffers, which are not read",
            ),
            (
                MediaError::Experimental,
                "experimental",
                "the metrics are in OpenMetrics 2.0, which is experimental and not read",
            ),
            (
                MediaError::Other,
                "other",
                "the media type is no format of metrics",
            ),
        ] {
            assert_eq!(error.kind(), kind);
            assert_eq!(
                lunarlight_said::Says::said(&error).id(),
                format!("exposition.media.{kind}")
            );
            assert_eq!(error.to_string(), said);
        }
    }

    #[test]
    fn what_a_scraper_accepts_is_what_is_read() {
        let mut formats = Vec::new();
        for written in Format::ACCEPT.split(',') {
            formats.push(Format::told_by(written));
        }
        assert_eq!(
            formats,
            [
                Ok(Format::OpenMetrics),
                Ok(Format::OpenMetrics),
                Ok(Format::Text),
                Ok(Format::Text),
                Err(MediaError::Other),
            ]
        );
    }
}
