//! A JSX tag or an expression that a row starts and does not close on its
//! line, read on into the lines after it, as the parser reads on, to the
//! line it closes on.
//!
//! The parser counts braces in an expression and takes nothing in one for
//! a string, a template or a comment, as it has no reader of JavaScript in
//! the options every parser of this crate is built with: `{ "}" }` ends at
//! its first `}`, as `{ /* } */ }` does. In a tag, an attribute's value between quotes
//! goes on to the same quote, one in braces is an expression, and the tag
//! ends at the first `>` outside both. Where the tag is not JSX, the parser
//! refuses the document, and where the text ends before the tag or the
//! expression does, it reads the row again as text: neither ends here, so
//! what is read on into holds on to the end.

/// What the parser is within, read on from the row that opens it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Pending {
    /// Whether it is a tag; otherwise it is an expression.
    tag: bool,
    /// The quote an attribute's value is within, in a tag.
    quote: Option<u8>,
    /// How many braces are open.
    braces: usize,
}

impl Pending {
    /// What `rest`, the row's text after its markers, opens and leaves
    /// open: a tag at a `<`, an expression at a `{`. Nothing where it
    /// closes on the row, or the row starts neither.
    pub(super) fn of(rest: &[u8]) -> Option<Self> {
        let mut pending = match rest.first() {
            Some(b'<') => Self {
                tag: true,
                quote: None,
                braces: 0,
            },
            Some(b'{') => Self {
                tag: false,
                quote: None,
                braces: 1,
            },
            _ => return None,
        };
        let after = rest.get(1..).unwrap_or_default();
        (!pending.read(after)).then_some(pending)
    }

    /// Reads `bytes`, what a line after the row holds, on from where the
    /// lines before left it, and says whether it closes there.
    pub(super) fn read(&mut self, bytes: &[u8]) -> bool {
        for &byte in bytes {
            match (self.quote, byte) {
                (Some(quote), _) => {
                    if byte == quote {
                        self.quote = None;
                    }
                }
                (None, b'{') => self.braces = self.braces.saturating_add(1),
                // In a tag with no brace open, there is none to close,
                // and the count stays at none.
                (None, b'}') => {
                    self.braces = self.braces.saturating_sub(1);
                    if !self.tag && self.braces == 0 {
                        return true;
                    }
                }
                (None, b'"' | b'\'') if self.tag && self.braces == 0 => self.quote = Some(byte),
                (None, b'>') if self.tag && self.braces == 0 => return true,
                _ => {}
            }
        }
        false
    }
}

#[cfg(test)]
mod tests;
