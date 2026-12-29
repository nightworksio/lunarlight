//! A schema written while the program is compiled, from its text and the
//! names of the types it refers to, so that each reference says the name
//! its type is held by and no other.

use crate::types::{DEFS, Types};

/// A schema written in pieces: the room left to write it in, and how many
/// bytes the whole of it is, those past the room among them.
///
/// One walk over the pieces both counts and writes, so that the length
/// [`Types::measure`] answers is the one [`Types::join`] fills.
struct Pen<'o> {
    room: &'o mut [u8],
    length: usize,
}

impl Pen<'_> {
    /// `byte` written where there is room for it, and counted.
    const fn byte(self, byte: u8) -> Self {
        let Self { room, length } = self;
        let room: &mut [u8] = match room.split_first_mut() {
            Some((slot, after)) => {
                *slot = byte;
                after
            }
            None => &mut [],
        };
        Self {
            room,
            length: length.saturating_add(1),
        }
    }

    /// Each byte of `text`, as it is.
    const fn text(mut self, text: &[u8]) -> Self {
        let mut rest = text;
        while let Some((&byte, after)) = rest.split_first() {
            self = self.byte(byte);
            rest = after;
        }
        self
    }

    /// The JSON string of the place `$defs` holds the type `name` at,
    /// escaped as `lunarlight-json` escapes a string, so that a name of any
    /// character leaves the schema JSON.
    const fn reference(self, name: &[u8]) -> Self {
        let mut pen = self.byte(b'"').text(DEFS.as_bytes());
        let mut rest = name;
        while let Some((&byte, after)) = rest.split_first() {
            pen = match byte {
                b'"' => pen.text(b"\\\""),
                b'\\' => pen.text(b"\\\\"),
                0x08 => pen.text(b"\\b"),
                0x0c => pen.text(b"\\f"),
                b'\n' => pen.text(b"\\n"),
                b'\r' => pen.text(b"\\r"),
                b'\t' => pen.text(b"\\t"),
                0x00..=0x1f => pen
                    .text(b"\\u00")
                    .byte(hex(byte.wrapping_shr(4)))
                    .byte(hex(byte & 0x0f)),
                _ => pen.byte(byte),
            };
            rest = after;
        }
        pen.byte(b'"')
    }

    /// Each of `pieces`: the text of a schema at the even places, and at
    /// each odd one the name of a type it refers to there.
    const fn pieces(mut self, pieces: &[&str]) -> Self {
        let mut rest = pieces;
        let mut named = false;
        while let Some((&piece, after)) = rest.split_first() {
            self = if named {
                self.reference(piece.as_bytes())
            } else {
                self.text(piece.as_bytes())
            };
            named = !named;
            rest = after;
        }
        self
    }
}

/// The lower-case hexadecimal digit of `nibble`, which is below 16.
const fn hex(nibble: u8) -> u8 {
    if nibble < 10 {
        b'0'.wrapping_add(nibble)
    } else {
        b'a'.wrapping_add(nibble.wrapping_sub(10))
    }
}

/// A schema whose references are written from the `NAME` of each type
/// they refer to, while the program is compiled.
///
/// A reference written out by hand, `"#/$defs/Owner"`, is right only while
/// `Owner::NAME` is `"Owner"`. One written from `Owner::NAME` says the
/// name [`Types::add`] holds the type by, whatever that is, so the two
/// cannot part. A schema is a constant, which is written in three steps,
/// each a constant of its own:
///
/// ```
/// use lunarlight_typed::{Described, Typed, Types};
///
/// struct Owner;
///
/// impl Typed for Owner {
///     // Not the type's name in Rust: the name every client knows it by.
///     const NAME: &str = "Person";
///     const SCHEMA: &str = r#"{"type":"object","properties":{"id":{"type":"string"}}}"#;
/// }
///
/// struct Note;
///
/// impl Typed for Note {
///     const NAME: &str = "Note";
///     const SCHEMA: &str = {
///         const PIECES: &[&str] = &[
///             r#"{"type":"object","properties":{"owner":{"$ref":"#,
///             Owner::NAME,
///             "}}}",
///         ];
///         const BYTES: &[u8] = &Types::join::<{ Types::measure(PIECES) }>(PIECES);
///         Types::text(BYTES)
///     };
///
///     fn uses(types: &mut Types) {
///         types.add::<Owner>();
///     }
/// }
///
/// assert_eq!(
///     Note::SCHEMA,
///     r##"{"type":"object","properties":{"owner":{"$ref":"#/$defs/Person"}}}"##
/// );
/// assert!(Described::of::<Note>().document()?.contains(r#""$defs":{"Person":"#));
/// # Ok::<(), lunarlight_typed::Error>(())
/// ```
impl Types {
    /// How many bytes `pieces` are as [`join`](Self::join) writes them: the
    /// length it is to be given.
    ///
    /// The pieces at the even places, the first among them, are the text of
    /// a schema as it is. Each at an odd place is the `NAME` of a type the
    /// schema refers to there, written as the JSON string of its place in
    /// `$defs`, `"#/$defs/Owner"`, quotes and all.
    #[must_use]
    pub const fn measure(pieces: &[&str]) -> usize {
        let pen = Pen {
            room: &mut [],
            length: 0,
        };
        pen.pieces(pieces).length
    }

    /// The bytes of `pieces`, as [`measure`](Self::measure) reads them, in
    /// an array of the length it answers. A shorter one holds the first of
    /// them, and a longer one zero bytes after them, neither of which is a
    /// schema that is read.
    #[must_use]
    pub const fn join<const N: usize>(pieces: &[&str]) -> [u8; N] {
        let mut out = [0; N];
        let pen = Pen {
            room: &mut out,
            length: 0,
        };
        pen.pieces(pieces);
        out
    }

    /// `bytes` as a text, for the constant a schema is: what
    /// [`join`](Self::join) writes is UTF-8 whenever its pieces are, and
    /// they are each a `&str`. Bytes that are no UTF-8 are the empty text,
    /// which no reader of a schema takes, so a cut one is refused where the
    /// schema is read.
    #[must_use]
    pub const fn text(bytes: &[u8]) -> &str {
        let Ok(text) = core::str::from_utf8(bytes) else {
            return "";
        };
        text
    }
}

#[cfg(test)]
mod tests;
