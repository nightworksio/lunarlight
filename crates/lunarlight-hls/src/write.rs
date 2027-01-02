//! A playlist written again with some of its addresses replaced, and every
//! other byte as it was.
//!
//! A proxy in front of a stream rewrites the addresses of the playlists it
//! serves, so that a player fetches the segments, keys and renditions
//! through it as well. What it must not do is change anything else: a tag,
//! a comment, a line end, a byte order the player relies on. So a rewrite
//! changes the bytes of each address it is asked to, as
//! [`Address::span`](crate::Address::span) places them, and copies the rest.
//!
//! An address is replaced only with one that reads back as itself in its
//! place. One that would end its line, close its quotes, turn its line into
//! a comment, lose its spaces to the reader, or be read for a variable is
//! refused, since the playlist it makes says something the caller did not
//! write.

use crate::error::{Error, Kind};
use crate::options::Limits;
use crate::playlist::{Address, Playlist};
use crate::variables::first_reference;

impl Playlist<'_> {
    /// The text with each address `replace` gives a new one for written as
    /// that, and every other byte as it was read. An address it gives
    /// `None` for is kept as it is written, its variables unreplaced.
    ///
    /// A new address is written as it is given, so a relative one is read
    /// against wherever the player fetches the rewritten playlist from.
    /// A variable the playlist defines from its own address, with
    /// `QUERYPARAM`, is read by the player from the address it fetches the
    /// rewritten playlist from.
    ///
    /// # Errors
    ///
    /// [`Kind::BadReplacement`] where a new address would not read back as
    /// itself, and [`Kind::TooLarge`] where the text written would be
    /// longer than the [`Limits`](crate::Limits) it was read within, each
    /// at the address it is about.
    ///
    /// ```
    /// use lunarlight_hls::{Options, read};
    ///
    /// let text = "#EXTM3U\r\n#EXT-X-KEY:METHOD=AES-128,URI=\"key\"\r\n#EXTINF:6,\r\nseg.ts\r\n# made by hand\r\n";
    /// let options = Options::new().address("https://origin.example/a/main.m3u8");
    /// let playlist = read(text.as_bytes(), &options)?;
    /// let written = playlist.rewrite(|address| {
    ///     Some(format!("https://proxy.example/fetch?line={}", address.line()))
    /// })?;
    /// assert_eq!(
    ///     written,
    ///     "#EXTM3U\r\n#EXT-X-KEY:METHOD=AES-128,URI=\"https://proxy.example/fetch?line=2\"\r\n#EXTINF:6,\r\nhttps://proxy.example/fetch?line=4\r\n# made by hand\r\n"
    /// );
    /// # Ok::<(), lunarlight_hls::Error>(())
    /// ```
    pub fn rewrite(
        &self,
        replace: impl FnMut(&Address) -> Option<String>,
    ) -> Result<String, Error> {
        written(self.text, &self.addresses, self.limits, replace)
    }
}

/// `text` with each of its `addresses` that `replace` gives a new one for
/// written as that, within the bytes `limits` allow.
pub(crate) fn written(
    text: &str,
    addresses: &[Address],
    limits: Limits,
    mut replace: impl FnMut(&Address) -> Option<String>,
) -> Result<String, Error> {
    let limit = limits.most_bytes();
    let mut written = String::with_capacity(text.len());
    let mut copied = 0;
    for address in addresses {
        let Some(new) = replace(address) else {
            continue;
        };
        let span = address.span();
        if !readable(&new, address.attribute.is_some()) {
            return Err(Error::new(Kind::BadReplacement, text, span.start));
        }
        let quote = if address.unquoted { "\"" } else { "" };
        let length = written
            .len()
            .saturating_add(span.start.saturating_sub(copied))
            .saturating_add(new.len())
            .saturating_add(quote.len().saturating_mul(2));
        if length > limit {
            return Err(Error::new(Kind::TooLarge { most: limit }, text, span.start));
        }
        written.push_str(text.get(copied..span.start).unwrap_or_default());
        written.push_str(quote);
        written.push_str(&new);
        written.push_str(quote);
        copied = span.end;
    }
    let rest = text.get(copied..).unwrap_or_default();
    if written.len().saturating_add(rest.len()) > limit {
        return Err(Error::new(Kind::TooLarge { most: limit }, text, copied));
    }
    written.push_str(rest);
    Ok(written)
}

/// Whether `new` reads back as itself, written in the place of an attribute's
/// value, in quotes, or of a line or the whole value of a tag, in none.
fn readable(new: &str, quoted: bool) -> bool {
    let plain =
        !new.is_empty() && !new.chars().any(char::is_control) && first_reference(new).is_none();
    plain
        && if quoted {
            !new.contains('"')
        } else {
            !new.starts_with(['#', ' ']) && !new.ends_with(' ')
        }
}

#[cfg(test)]
mod tests;
