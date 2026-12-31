//! Layer 0, base: IP addresses and the ranges they are listed in, each
//! read one way and written one way.
//!
//! An allow list, a ban, a rate limit and a check of where a request may
//! go all compare addresses, and each that reads them for itself reads a
//! different set of spellings.
//!
//! Two spellings of one range are two bans of it, a range written with bits
//! past its prefix matches what its writer did not mean, and a client
//! counted by its whole IPv6 address is a new client with every request,
//! since one household has a whole `/64`. It is written here once, with no
//! other component and nothing but the addresses `core::net` has:
//!
//! - [`read`]: an address as RFC 4291 writes IPv6 and four decimal numbers
//!   write IPv4, and nothing else. A zone, as in `fe80::1%eth0`, is refused
//!   by a kind of its own: it says which of this machine's links an
//!   address is on, which means nothing to any other machine, so an
//!   address with one is no address to list or to count by.
//! - [`Range`]: a range in CIDR notation, `192.0.2.0/24`. A range written
//!   with a bit set past its prefix is refused: `10.0.0.1/8` is a slip of a
//!   writer who meant one host or meant `10.0.0.0/8`, and reading it as
//!   either widens or narrows a list behind its writer's back.
//!   [`Range::around`] masks those bits away on purpose, for an address
//!   the caller already holds. A range matches an address whatever form the
//!   address was written in, an IPv4 address and its IPv4-mapped IPv6 form
//!   being one host.
//! - [`key`]: the range a client is counted by: an IPv4 address on its
//!   own, an IPv6 address by its `/64`.
//! - [`Carried`]: the IPv4 address an IPv6 one carries, and the form it
//!   carries it in: mapped, compatible, translated, NAT64, 6to4, Teredo or
//!   ISATAP. A connection to such an address ends at the IPv4 one.
//! - [`special`]: the blocks of IANA's registries of special-purpose
//!   addresses that hold an address, with what each registry says of
//!   them. The registries are read from `data/special.txt`, which
//!   `data/regenerate.py` writes from IANA's own files.
//! - [`public`]: whether an address is public, one answer from IANA's
//!   registries: an address is public where no block that holds it says it
//!   is not globally reachable, IPv4's multicast and IPv6 outside
//!   `2000::/3` are not, an IPv4-compatible address among them, and any
//!   other IPv6 address that carries an IPv4 one is judged by the IPv4
//!   address too, as a connection to it ends there.
//! - [`not_public`]: the ranges whose addresses are not public, each once
//!   in the order of their addresses, for a firewall, a page of
//!   documentation or a list a caller shows. It is the table `public`
//!   judges by, so the two never differ. An IPv6 address that carries an
//!   IPv4 one is judged by the IPv4 address, which no range says.
//!
//! An address is written as `core::net` writes it, which for IPv6 is the
//! form RFC 5952 recommends: in lower case, without a zero before a digit,
//! with the longest run of two or more zero groups, the first of equals,
//! written as `::`, and an IPv4-mapped address with its IPv4 part in dotted
//! decimal, `::ffff:192.0.2.1`. A range is its first address, a slash and
//! its prefix, so one range has one spelling.
//!
//! Every text is held to a length before it is read, and nothing read
//! allocates. An error is the kind of fault alone, and holds nothing of the
//! text.
//!
//! The answers are in `vectors/ip/`, for every implementation that reads
//! them.
//!
//! # An allow list, a rate limit and an outward call
//!
//! ```
//! use lunarlight_ip::{Range, key, public, read};
//!
//! // The offices an admin page is open to, as its configuration lists them.
//! let offices = ["192.0.2.0/24", "2001:db8:a::/48"]
//!     .into_iter()
//!     .map(Range::read)
//!     .collect::<Result<Vec<_>, _>>()?;
//!
//! // The address a request came from, as the proxy in front of it wrote it.
//! let client = read("2001:DB8:A::17")?;
//! assert!(offices.iter().any(|office| office.contains(client)));
//!
//! // A rate limit counts the client by its `/64`, as a household has one.
//! assert_eq!(key(client).to_string(), "2001:db8:a::/64");
//!
//! // A webhook a customer points at an address inside the network is not sent.
//! assert!(!public(read("10.0.0.7")?));
//! # Ok::<(), lunarlight_ip::Error>(())
//! ```

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so each
// sum and shift is checked or saturating, and says why it cannot pass its
// bound.
#![deny(clippy::arithmetic_side_effects)]

mod carried;
mod error;
// Written by the generator, and laid out as it lays a file out.
#[rustfmt::skip]
mod messages;
mod public;
mod range;
mod read;
mod special;

pub use carried::Carried;
pub use error::Error;
pub use public::{not_public, public};
pub use range::{KEY_PREFIX_V6, Range, key};
pub use read::{MOST_ADDRESS_BYTES, MOST_RANGE_BYTES, read};
pub use special::{Special, special};

#[cfg(test)]
mod tables;

/// The files of this crate's catalog, each its name and its text, for
/// `lunarlight_catalog::Catalog::read`. By it an application puts why a
/// text is no address or range into its reader's language.
pub const MESSAGES: [(&str, &str); 3] = [
    ("catalog.toml", include_str!("../messages/catalog.toml")),
    ("en.toml", include_str!("../messages/en.toml")),
    ("nl.toml", include_str!("../messages/nl.toml")),
];
