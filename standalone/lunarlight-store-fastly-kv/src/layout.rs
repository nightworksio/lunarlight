//! How the items of a store are laid out, so that one written by another
//! program reads as it was written.

use lunarlight_store::StoreError;

use crate::key::REFUSED;

/// What the items of a store are named, how their versionstamps are made,
/// and what marks a deleted one.
///
/// The default is this crate's own layout. Another is chosen to read and
/// write a store that another program wrote, and every program that writes
/// the store has to agree on it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Layout {
    /// What the item at a key is named.
    pub names: Names,
    /// How the versionstamp of a value is made.
    pub stamps: Stamps,
    /// The metadata of an item that marks its key as deleted.
    pub tombstone: String,
}

impl Default for Layout {
    fn default() -> Self {
        Self {
            names: Names::Escaped,
            stamps: Stamps::Drawn,
            tombstone: Self::TOMBSTONE.to_owned(),
        }
    }
}

impl Layout {
    /// The metadata of a deleted item where nothing else is said. No
    /// versionstamp that is drawn is this short.
    pub const TOMBSTONE: &str = "deleted";

    /// The layout, where it can be read back: a tombstone that is text, which
    /// no drawn versionstamp is, and a separator that is neither `%`, which
    /// escapes it, nor a hexadecimal digit, which an escape is written in and
    /// would be split at, nor a character Fastly refuses in a name.
    pub(crate) fn checked(self) -> Result<Self, StoreError> {
        let refused = |why: &str| Err(StoreError::refused(format_args!("the layout: {why}")));
        if self.tombstone.is_empty() {
            return refused("a tombstone is some text, as a live item's metadata may be none");
        }
        if self.stamps == Stamps::Drawn && drawn(&self.tombstone) {
            return refused("a tombstone is no text a drawn versionstamp may be");
        }
        if let Names::Joined(separator) = self.names
            && (separator == '%' || separator.is_ascii_hexdigit())
        {
            return refused(
                "parts are joined by another character than `%` or a hexadecimal digit, which escapes are made of",
            );
        }
        if let Names::Joined(separator) = self.names
            && REFUSED.contains(&separator)
        {
            return refused("parts are joined by a character Fastly takes in a name");
        }
        Ok(self)
    }
}

/// What the item at a key is named.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Names {
    /// As every store with flat names writes one, by `lunarlight_store::names`:
    /// each part closed by a `~`, with letters, digits and `-` as they are and
    /// any other byte as `_` and two digits. No character Fastly refuses in a
    /// name or a prefix is written.
    Escaped,
    /// The parts joined by the character, as `a/b/c`, which is neither `%` nor
    /// a hexadecimal digit, nor one Fastly refuses in a name. Within a part the
    /// character and `%` are written as `%` and the two upper-case digits of
    /// each of their bytes, so no two keys have one name; a name with no `%` in
    /// it reads as it was written.
    ///
    /// What Fastly refuses in a name is written so too, as no item of another
    /// program holds it: `#`, `;`, `?`, `^`, `|`, a line feed, a carriage
    /// return, and a `.` the name would begin with. A key of one empty part has
    /// no name, and is refused where it is written.
    ///
    /// A name is a key's only where writing that key gives the name back. An
    /// item another program named with another escape, such as `a%20b` for
    /// `a b`, is no key's: it is not listed, and `a b` is another item.
    Joined(char),
}

/// How the versionstamp of a value is made.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stamps {
    /// Sixteen random bytes in hexadecimal, drawn for each write and kept as
    /// the item's metadata. An item with none was written by another program,
    /// which would change it and not its versionstamp, and is refused.
    Drawn,
    /// The generation Fastly gives each write of the item, in decimal. The
    /// metadata of a live item is not read, and a write keeps none.
    ///
    /// A write does not answer with the generation it made, so it is read
    /// back. A store that answers that read with the item as it was before,
    /// as one that is eventually consistent may, answers a versionstamp that
    /// the next write does not hold, and that write is refused rather than
    /// lost. Where another writer came between the write and the read, the
    /// item read back holds another value, whose generation would let the
    /// next write replace a value its writer never read: there, and wherever
    /// the value read back is not the one written, the write answers a
    /// versionstamp no item holds, and the next write is refused too.
    Generation,
}

/// Whether `text` may be a versionstamp that was drawn.
fn drawn(text: &str) -> bool {
    text.len() == 32
        && text
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_is_the_crate_s_own() {
        let layout = Layout::default();
        assert_eq!(layout.names, Names::Escaped);
        assert_eq!(layout.stamps, Stamps::Drawn);
        assert_eq!(layout.tombstone, "deleted");
        assert_eq!(layout.clone().checked(), Ok(layout));
    }

    #[test]
    fn a_layout_that_cannot_be_read_back_is_refused() {
        let joined = |separator| Layout {
            names: Names::Joined(separator),
            ..Layout::default()
        };
        for separator in ['/', ':', 'G', 'g', '\u{e9}'] {
            assert!(joined(separator).checked().is_ok(), "{separator}");
        }
        for separator in [
            '%', '0', '2', '5', '9', 'A', 'F', 'a', 'f', '#', ';', '?', '^', '|', '\n', '\r',
        ] {
            assert!(joined(separator).checked().is_err(), "{separator}");
        }
        let marked = |tombstone: &str, stamps| Layout {
            tombstone: tombstone.to_owned(),
            stamps,
            ..Layout::default()
        };
        let stamp = "0123456789abcdef0123456789abcdef";
        assert!(marked("", Stamps::Generation).checked().is_err());
        assert!(marked("", Stamps::Drawn).checked().is_err());
        assert!(marked(stamp, Stamps::Drawn).checked().is_err());
        assert!(marked(stamp, Stamps::Generation).checked().is_ok());
        assert!(
            marked(&stamp.to_uppercase(), Stamps::Drawn)
                .checked()
                .is_ok()
        );
        assert!(marked(&stamp[1..], Stamps::Drawn).checked().is_ok());
        let error = marked("", Stamps::Drawn).checked().unwrap_err();
        assert!(error.reason().starts_with("the layout: "), "{error}");
    }
}
