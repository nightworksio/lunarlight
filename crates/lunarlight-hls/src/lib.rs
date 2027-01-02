//! Layer 2, engines: HLS playlists (RFC 8216, and its second edition where
//! it is stable) read within bounds, every address in them found and
//! resolved, and the addresses rewritten with nothing else changed.
//!
//! A playlist is a list of addresses: the variants and renditions a
//! multivariant playlist offers, the segments of a media playlist, its key,
//! its initialisation section, its parts and hints, and the interstitials
//! and steering manifests its tags name.
//!
//! A player follows every one of them, so a program that reads a playlist
//! on a player's behalf, checks where it leads or serves it through a proxy
//! must find exactly the addresses the player will, and read each as the
//! player will.
//!
//! Readers written by hand disagree on just that: which attributes are
//! addresses, whether tags have a case, where an attribute list splits,
//! what a comment is, and what `EXT-X-DEFINE` does. Each is answered here
//! once, as the RFC answers it.
//!
//! - [`read`] reads a playlist of either kind into a [`Playlist`]: its
//!   [`Tag`]s with their [`Attribute`]s, its [`Address`]es, each line it
//!   skipped with the [`Skip`] that says why, and its [`Variables`]. A
//!   playlist no line makes one kind or the other, such as `#EXTM3U` alone,
//!   is [`PlaylistKind::Either`], and the caller decides.
//! - Tags are matched in the exact case RFC 8216 §4.1 gives them. A line
//!   that would be a known tag in another case is a comment, and is
//!   reported as [`Skip::TagCase`], so a caller can refuse a playlist a
//!   lenient player might read otherwise. A line with spaces before its
//!   `#` is neither a tag nor an address, and is reported as
//!   [`Skip::Indented`], since a player that trims its lines reads a tag
//!   there.
//! - An attribute list is split at the commas outside its quoted strings
//!   and held to the grammar of §4.2. A [`Value`] is kept as written and
//!   read as the type the caller asks for: a quoted or enumerated string,
//!   a decimal integer, a hexadecimal sequence, a decimal float, a
//!   resolution.
//! - An address is a line, or an attribute that its tag's section makes
//!   one, and nothing else. It is resolved against the playlist's own
//!   address as RFC 3986 §5.2 resolves it, which §4.1 asks for, by
//!   [`lunarlight_http::reference::resolve`]: exactly, so a reader that
//!   resolves as a browser's URL parser does cannot send a player somewhere
//!   the playlist did not say.
//! - `EXT-X-DEFINE` defines variables from `VALUE`, from the multivariant
//!   playlist through `IMPORT`, or from the playlist's own address through
//!   `QUERYPARAM`, and every reference in an address, a quoted string or a
//!   hexadecimal sequence is replaced once, as the second edition's §4.3
//!   and §6.3.1 say.
//! - [`Playlist::rewrite`] writes the text again with the addresses a
//!   caller replaces, such as a proxy's, and every other byte as it was
//!   read.
//! - [`read_every`] finds every address a player might, in a text that need
//!   not be a playlist: each line, and each `URI` of a tag, known or not, in
//!   quotes or not. [`Every::rewrite`] writes the text again, for a proxy
//!   whose player takes what the RFC refuses.
//!
//! # What is held, and what is not
//!
//! A playlist that breaks a rule of how it is written is refused, as §4 of
//! the second edition asks a client to:
//!
//! - no `#EXTM3U` first;
//! - text that is not UTF-8 or opens with a byte order mark, or a control
//!   character;
//! - a known tag's value out of its form, an attribute named twice, or a tag
//!   that may appear once appearing twice;
//! - both kinds' tags in one playlist, or a variant with no address after it;
//! - an address that is not quoted or is empty;
//! - a variable defined twice or not at all.
//!
//! A tag this reader does not know is skipped, as a client skips it, and so
//! is one with an attribute starting with `REQ-` it does not know.
//!
//! What a playlist means is the player's: whether its durations add up, its
//! sequence numbers follow, or its renditions are playable is not checked.
//! Nor is the Unicode normal form §4.1 asks for, which would take a table
//! of Unicode's data to read. An address is resolved, not checked: a scheme
//! a player cannot fetch, such as `skd:` for a key, is given as written.
//!
//! # Bounds
//!
//! A playlist comes from someone else's server, and a live one grows. The
//! [`Limits`] of [`Options`] bound its bytes, its lines, and the bytes its
//! variable references add when replaced, which is how a small playlist
//! asks for a large one. A rewrite is held to the same bytes.
//!
//! # Credentials
//!
//! A signed address carries its token in its query, in the playlist and in
//! the address it was fetched from. The address is a `SecretText`, and the
//! `Debug` of a [`Playlist`], a [`Tag`], an [`Address`], a [`Value`] and
//! [`Variables`] says where and what a thing is, and never what it says.
//! An [`Error`] names a line, and quotes nothing.
//!
//! With the `problem` feature, which is off by default, [`Error`] explains
//! itself as a `lunarlight_problem::Problem`.
//!
//! ```
//! use lunarlight_hls::{Options, PlaylistKind, Skip, read};
//!
//! let text = "#EXTM3U\n\
//!     #EXT-X-DEFINE:NAME=\"cdn\",VALUE=\"https://cdn.example\"\n# three variants\n\
//!     #ext-x-session-key:URI=\"elsewhere\"\n\
//!     #EXT-X-STREAM-INF:BANDWIDTH=1280000,CODECS=\"avc1.4d401f,mp4a.40.2\",RESOLUTION=640x360\n\
//!     {$cdn}/low.m3u8\n\
//!     #EXT-X-MEDIA:TYPE=AUDIO,GROUP-ID=\"aac\",NAME=\"English, described\",URI=\"audio/en.m3u8\"\n";
//! let options = Options::new().address("https://origin.example/show/main.m3u8");
//! let playlist = read(text.as_bytes(), &options)?;
//! assert_eq!(playlist.kind(), PlaylistKind::Multivariant);
//! let resolved: Vec<_> = playlist.addresses().iter().filter_map(|address| address.resolved()).collect();
//! assert_eq!(resolved, ["https://cdn.example/low.m3u8", "https://origin.example/show/audio/en.m3u8"]);
//! let reasons: Vec<_> = playlist.skipped().iter().map(|skipped| skipped.reason()).collect();
//! assert_eq!(reasons, [Skip::Comment, Skip::TagCase]);
//! let variant = &playlist.tags()[2];
//! assert_eq!(variant.attribute("RESOLUTION").and_then(|value| value.as_resolution()), Some((640, 360)));
//! # Ok::<(), lunarlight_hls::Error>(())
//! ```

#![forbid(unsafe_code)]
// A reader of a stranger's playlist counts its bytes and its lines, and an
// overflow there panics in a debug build and wraps in a release one. Each
// sum is checked or saturating, and says why it cannot pass the text.
#![deny(clippy::arithmetic_side_effects)]

mod attributes;
mod error;
mod every;
// Written by the generator, and laid out as it lays a file out.
#[rustfmt::skip]
mod messages;
mod options;
mod playlist;
#[cfg(feature = "problem")]
mod problem;
mod read;
#[cfg(test)]
mod tables;
mod tags;
mod value;
mod variables;
mod write;

pub use error::{Error, Kind};
pub use every::{Every, read_every};
pub use options::{Limits, Options};
pub use playlist::{Address, Attribute, Playlist, PlaylistKind, Role, Skip, Skipped, Tag};
pub use read::read;
pub use value::Value;
pub use variables::Variables;

/// The files of this crate's catalog, each its name and its text, for
/// `lunarlight_catalog::Catalog::read`. By it an application puts
/// a refused playlist into its reader's language.
pub const MESSAGES: [(&str, &str); 3] = [
    ("catalog.toml", include_str!("../messages/catalog.toml")),
    ("en.toml", include_str!("../messages/en.toml")),
    ("nl.toml", include_str!("../messages/nl.toml")),
];
