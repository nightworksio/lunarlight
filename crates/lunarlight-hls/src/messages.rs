//! What this crate says to a person, each message a function of its arguments.
//!
//! Written from `messages/en.toml` by `lunarlight-check messages --write`, and never by hand: a test
//! fails where the two differ.

use lunarlight_said::{Message, Whole};
#[cfg(feature = "problem")]
use lunarlight_said::Sentence;

/// A playlist is a text file in the form HLS that lists the parts of a stream of video or sound.
///
/// `hls.kind.too_large`
pub(crate) fn kind_too_large(limit: impl Into<Whole>) -> Message<'static> {
    let limit: Whole = limit.into();
    let english = if limit.get() == 1 {
        format!("the playlist is longer than {limit} byte")
    } else {
        format!("the playlist is longer than {limit} bytes")
    };
    Message::new("hls.kind.too_large", english)
        .public("limit", limit)
}

/// A playlist is a text file in the form HLS that lists the parts of a stream of video or sound.
///
/// `hls.kind.too_many_lines`
pub(crate) fn kind_too_many_lines(limit: impl Into<Whole>) -> Message<'static> {
    let limit: Whole = limit.into();
    let english = if limit.get() == 1 {
        format!("the playlist has more than {limit} line")
    } else {
        format!("the playlist has more than {limit} lines")
    };
    Message::new("hls.kind.too_many_lines", english)
        .public("limit", limit)
}

/// A playlist is a text file in the form HLS that lists the parts of a stream of video or sound. A variable is a name in the playlist that stands for a text.
///
/// `hls.kind.too_expanded`
pub(crate) fn kind_too_expanded(limit: impl Into<Whole>) -> Message<'static> {
    let limit: Whole = limit.into();
    let english = if limit.get() == 1 {
        format!("the playlist's variables add more than {limit} byte to it")
    } else {
        format!("the playlist's variables add more than {limit} bytes to it")
    };
    Message::new("hls.kind.too_expanded", english)
        .public("limit", limit)
}

/// A playlist is a text file in the form HLS that lists the parts of a stream of video or sound. UTF-8 is the name of an encoding.
///
/// `hls.kind.encoding`
pub(crate) const fn kind_encoding() -> Message<'static> {
    Message::plain("hls.kind.encoding", "the playlist is not UTF-8")
}

/// A playlist is a text file in the form HLS that lists the parts of a stream of video or sound. A byte order mark is an invisible character that says how a text is encoded.
///
/// `hls.kind.byte_order_mark`
pub(crate) const fn kind_byte_order_mark() -> Message<'static> {
    Message::plain("hls.kind.byte_order_mark", "the playlist opens with a byte order mark")
}

/// A playlist is a text file in the form HLS that lists the parts of a stream of video or sound. A control character is one that is not shown.
///
/// `hls.kind.control_character`
pub(crate) const fn kind_control_character() -> Message<'static> {
    Message::plain("hls.kind.control_character", "the playlist holds a control character")
}

/// A playlist is a text file in the form HLS that lists the parts of a stream of video or sound. `#EXTM3U` is what each one starts with.
///
/// `hls.kind.not_a_playlist`
pub(crate) const fn kind_not_a_playlist() -> Message<'static> {
    Message::plain("hls.kind.not_a_playlist", "the text does not open with #EXTM3U")
}

/// A tag is a line of the playlist that starts with `#EXT`.
///
/// `hls.kind.bad_tag`
pub(crate) const fn kind_bad_tag() -> Message<'static> {
    Message::plain("hls.kind.bad_tag", "the tag's value is not in its form")
}

/// A tag is a line of the playlist that starts with `#EXT`. An attribute is a name in it with a value.
///
/// `hls.kind.bad_attributes`
pub(crate) const fn kind_bad_attributes() -> Message<'static> {
    Message::plain("hls.kind.bad_attributes", "the tag's attribute list is not well formed")
}

/// A tag is a line of the playlist that starts with `#EXT`. An attribute is a name in it with a value.
///
/// `hls.kind.repeated_attribute`
pub(crate) const fn kind_repeated_attribute() -> Message<'static> {
    Message::plain("hls.kind.repeated_attribute", "the tag names an attribute twice")
}

/// A tag is a line of the playlist that starts with `#EXT`.
///
/// `hls.kind.repeated_tag`
pub(crate) const fn kind_repeated_tag() -> Message<'static> {
    Message::plain("hls.kind.repeated_tag", "the tag may appear only once")
}

/// A playlist is a text file in the form HLS that lists the parts of a stream of video or sound. A multivariant playlist lists other playlists, and a media playlist the parts of a stream.
///
/// `hls.kind.mixed_kinds`
pub(crate) const fn kind_mixed_kinds() -> Message<'static> {
    Message::plain("hls.kind.mixed_kinds", "the playlist mixes multivariant and media playlist tags")
}

/// A playlist is a text file in the form HLS that lists the parts of a stream of video or sound. A variant is the stream in one quality.
///
/// `hls.kind.variant_without_address`
pub(crate) const fn kind_variant_without_address() -> Message<'static> {
    Message::plain("hls.kind.variant_without_address", "the variant is not followed by its address")
}

/// An address is a URL in the playlist.
///
/// `hls.kind.unquoted_address`
pub(crate) const fn kind_unquoted_address() -> Message<'static> {
    Message::plain("hls.kind.unquoted_address", "the address is not a quoted string")
}

/// An address is a URL in the playlist.
///
/// `hls.kind.empty_address`
pub(crate) const fn kind_empty_address() -> Message<'static> {
    Message::plain("hls.kind.empty_address", "the address is empty")
}

/// A variable is a name in the playlist that stands for a text. RFC 8216 is the standard for playlists.
///
/// `hls.kind.bad_define`
pub(crate) const fn kind_bad_define() -> Message<'static> {
    Message::plain("hls.kind.bad_define", "the variable is not defined as RFC 8216 asks")
}

/// A variable is a name in the playlist that stands for a text.
///
/// `hls.kind.repeated_variable`
pub(crate) const fn kind_repeated_variable() -> Message<'static> {
    Message::plain("hls.kind.repeated_variable", "the variable is defined twice")
}

/// A variable is a name in the playlist that stands for a text.
///
/// `hls.kind.undefined_variable`
pub(crate) const fn kind_undefined_variable() -> Message<'static> {
    Message::plain("hls.kind.undefined_variable", "the variable is not defined before it")
}

/// A variable is a name in the playlist that stands for a text. A multivariant playlist lists other playlists, and defines variables for them.
///
/// `hls.kind.unimported_variable`
pub(crate) const fn kind_unimported_variable() -> Message<'static> {
    Message::plain("hls.kind.unimported_variable", "the variable is not in the multivariant playlist")
}

/// A playlist is a text file in the form HLS that lists the parts of a stream of video or sound. The parameter is a name after the `?` of its URL.
///
/// `hls.kind.missing_query_parameter`
pub(crate) const fn kind_missing_query_parameter() -> Message<'static> {
    Message::plain("hls.kind.missing_query_parameter", "the playlist's address has no value for the parameter")
}

/// A variable is a name in the playlist that stands for a text. The parameter is a name after the `?` of a URL.
///
/// `hls.kind.bad_query_parameter`
pub(crate) const fn kind_bad_query_parameter() -> Message<'static> {
    Message::plain("hls.kind.bad_query_parameter", "the parameter's value cannot be a variable's")
}

/// A playlist is a text file in the form HLS that lists the parts of a stream of video or sound. A scheme is what a URL starts with, such as `https`.
///
/// `hls.kind.relative_base`
pub(crate) const fn kind_relative_base() -> Message<'static> {
    Message::plain("hls.kind.relative_base", "the playlist's address has no scheme")
}

/// An address is a URL in the playlist.
///
/// `hls.kind.bad_replacement`
pub(crate) const fn kind_bad_replacement() -> Message<'static> {
    Message::plain("hls.kind.bad_replacement", "the new address would not read back as itself")
}

/// A playlist is a text file in the form HLS that lists the parts of a stream of video or sound.
///
/// `hls.explained.what.unread`
#[cfg(feature = "problem")]
pub(crate) const fn explained_what_unread() -> Sentence<'static> {
    Sentence::plain("hls.explained.what.unread", "The playlist cannot be read.")
}

/// A playlist is a text file in the form HLS that lists the parts of a stream of video or sound.
///
/// `hls.explained.what.not_a_playlist`
#[cfg(feature = "problem")]
pub(crate) const fn explained_what_not_a_playlist() -> Sentence<'static> {
    Sentence::plain("hls.explained.what.not_a_playlist", "The address does not answer with an HLS playlist.")
}

/// A media playlist lists the parts of a stream.
///
/// `hls.explained.what.media`
#[cfg(feature = "problem")]
pub(crate) const fn explained_what_media() -> Sentence<'static> {
    Sentence::plain("hls.explained.what.media", "The media playlist cannot be read.")
}

/// A playlist is a text file in the form HLS that lists the parts of a stream of video or sound.
///
/// `hls.explained.what.unwritten`
#[cfg(feature = "problem")]
pub(crate) const fn explained_what_unwritten() -> Sentence<'static> {
    Sentence::plain("hls.explained.what.unwritten", "The playlist cannot be rewritten.")
}

/// A playlist is a text file in the form HLS that lists the parts of a stream of video or sound.
///
/// `hls.explained.means.unwritten`
#[cfg(feature = "problem")]
pub(crate) const fn explained_means_unwritten() -> Sentence<'static> {
    Sentence::plain("hls.explained.means.unwritten", "The playlist was not rewritten, and nothing of it was served.")
}

/// A playlist is a text file in the form HLS that lists the parts of a stream of video or sound. The limit is one of the application.
///
/// `hls.explained.todo.larger`
#[cfg(feature = "problem")]
pub(crate) const fn explained_todo_larger() -> Sentence<'static> {
    Sentence::plain("hls.explained.todo.larger", "Check that the address is the playlist you meant, or raise the limit if it is.")
}

/// A playlist is a text file in the form HLS that lists the parts of a stream of video or sound.
///
/// `hls.explained.todo.not_a_playlist`
#[cfg(feature = "problem")]
pub(crate) const fn explained_todo_not_a_playlist() -> Sentence<'static> {
    Sentence::plain("hls.explained.todo.not_a_playlist", "Check that the address is the stream's playlist, and not a page or an error.")
}

/// A variable is a name in the playlist that stands for a text. A multivariant playlist lists other playlists, and defines variables for them.
///
/// `hls.explained.todo.unimported_variable`
#[cfg(feature = "problem")]
pub(crate) const fn explained_todo_unimported_variable() -> Sentence<'static> {
    Sentence::plain("hls.explained.todo.unimported_variable", "Read it with the variables of the multivariant playlist it was reached from.")
}

/// A playlist is a text file in the form HLS that lists the parts of a stream of video or sound. A parameter is a name after the `?` of its URL.
///
/// `hls.explained.todo.query_parameter`
#[cfg(feature = "problem")]
pub(crate) const fn explained_todo_query_parameter() -> Sentence<'static> {
    Sentence::plain("hls.explained.todo.query_parameter", "Read it with the address it was fetched from, the parameters it names included.")
}

/// A playlist is a text file in the form HLS that lists the parts of a stream of video or sound. A scheme is what a URL starts with, such as `https`.
///
/// `hls.explained.todo.relative_base`
#[cfg(feature = "problem")]
pub(crate) const fn explained_todo_relative_base() -> Sentence<'static> {
    Sentence::plain("hls.explained.todo.relative_base", "Give the whole address the playlist was fetched from, with its scheme.")
}

/// An address is a URL in the playlist. A variable is a name in the playlist that stands for a text.
///
/// `hls.explained.todo.bad_replacement`
#[cfg(feature = "problem")]
pub(crate) const fn explained_todo_bad_replacement() -> Sentence<'static> {
    Sentence::plain("hls.explained.todo.bad_replacement", "Give each address a replacement that is one line of text with no quote, control character or variable in it.")
}
