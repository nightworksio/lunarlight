//! Content codings (RFC 9110, section 8.4): which of those a server has an
//! answer in a client takes, by its `Accept-Encoding`, and what the answer
//! says beside it.
//!
//! An answer that is packed for one client and not for another is several
//! answers at one URL, and each header that tells answers apart has to say
//! so. A cache that is not told `Vary` hands packed bytes to a client that
//! cannot read them, and one that finds the same strong `ETag` on two of
//! them joins half of one to half of the other. So the choice and what it
//! changes are here together:
//!
//! - [`choose`] weighs what is offered by section 12.5.3.
//! - [`vary`] adds the header a choice was made by to `Vary` (section
//!   12.5.5): on every answer that might have been another, the one that is
//!   not packed among them.
//! - [`weakened`] is the `ETag` of an answer whose bytes were changed on
//!   the way out (section 8.8.3).
//!
//! What packs the bytes is `lunarlight-gzip`. Whether an answer is packed
//! at all is the server's to say: one that is small or packed already gains
//! nothing, and one that holds a secret beside what a stranger chose gives
//! the secret away by its length.

use crate::field::Reading;

/// The coding of gzip (section 8.4.1.3).
pub const GZIP: &str = "gzip";

/// No coding at all, as `Accept-Encoding` names it.
pub const IDENTITY: &str = "identity";

/// The header a client says its codings in, which [`vary`] is given.
pub const ACCEPT_ENCODING: &str = "Accept-Encoding";

/// How many entries of an `Accept-Encoding` are read. A browser sends a few,
/// and the field is whatever a stranger sends.
pub const MOST_CODINGS: usize = 32;

/// What stands for every coding not named beside it, and in `Vary` for
/// everything about a request.
const ANY: &str = "*";

/// The weight of a coding named without one, in thousandths.
const WHOLE: u16 = 1000;

/// The coding of `offered` that suits the client best whose request has the
/// `Accept-Encoding` `field`, several lines of it joined by commas, or
/// nothing where it takes none of them, which is answered `406` or, as
/// section 12.5.3 lets a server do, with no coding all the same.
///
/// `offered` is every coding the answer can be sent in, the one the server
/// likes best first, and [`IDENTITY`] among them where it can be sent as it
/// is. Of those the client weighs the same the first is chosen.
///
/// - A coding is taken where the field names it, or `*` stands for it, with
///   a weight that is not 0. The least weight counts where it is named
///   twice. `x-gzip` is `gzip` and `x-compress` `compress` (section 8.4.1).
/// - [`IDENTITY`] is taken as well where nothing names it, after every
///   coding that is named; `identity;q=0` refuses it, and so does `*;q=0`
///   where it is not named itself.
/// - An empty field takes [`IDENTITY`] alone.
/// - An entry that is not written as RFC 9110 writes one is passed over, as
///   is every one after the first [`MOST_CODINGS`]: a coding is never sent
///   to a client that was not read to take it.
/// - A request with no field says nothing, so any coding would do, and it is
///   answered with [`IDENTITY`] where that is offered: a client that names
///   no coding may read none.
///
/// ```
/// use lunarlight_http::coding::{GZIP, IDENTITY, choose};
///
/// let offered = [GZIP, IDENTITY];
/// assert_eq!(choose(Some("br, gzip;q=0.8"), &offered), Some("gzip"));
/// assert_eq!(choose(Some("br"), &offered), Some("identity"));
/// assert_eq!(choose(Some("br, *;q=0"), &offered), None);
/// assert_eq!(choose(None, &offered), Some("identity"));
/// ```
#[must_use]
pub fn choose<'o>(field: Option<&str>, offered: &[&'o str]) -> Option<&'o str> {
    let Some(named) = field.map(read) else {
        let plain = offered.iter().find(|coding| same(coding, IDENTITY));
        return plain.or(offered.first()).copied();
    };
    let weight = |name: &str| {
        let weights = named.iter().filter(|(coding, _)| same(coding, name));
        weights.map(|(_, weight)| *weight).min()
    };
    // From the last, as the greatest found last is the one answered.
    let taken = offered.iter().rev().filter_map(|coding| {
        let said = weight(coding).or_else(|| weight(ANY));
        let rank = match said {
            Some(0) => None,
            // Taken, and after any that is named.
            None if same(coding, IDENTITY) => Some(0),
            said => said,
        };
        Some((rank?, *coding))
    });
    taken
        .max_by_key(|(rank, _)| *rank)
        .map(|(_, coding)| coding)
}

/// Whether two names are of one coding: a name carries no case, and two
/// have an older one that means the same.
fn same(one: &str, other: &str) -> bool {
    let plain = |name: &str| {
        let name = name.to_ascii_lowercase();
        match name.as_str() {
            "x-gzip" => GZIP.to_owned(),
            "x-compress" => "compress".to_owned(),
            _ => name,
        }
    };
    plain(one) == plain(other)
}

/// Each coding `field` names with its weight in thousandths, in order.
fn read(field: &str) -> Vec<(String, u16)> {
    let entries = field.split(',').take(MOST_CODINGS);
    entries.filter_map(entry).collect()
}

/// The coding `text` names, one entry of the list, and its weight.
fn entry(text: &str) -> Option<(String, u16)> {
    let mut reading = Reading(text.trim_matches([' ', '\t']));
    let coding = reading.token()?.to_owned();
    reading.space();
    if reading.done() {
        return Some((coding, WHOLE));
    }
    if !reading.eat(';') {
        return None;
    }
    reading.space();
    let named = reading.eat('q') || reading.eat('Q');
    if !named || !reading.eat('=') {
        return None;
    }
    Some((coding, weight(reading.0)?))
}

/// A weight in thousandths (section 12.4.2): from 0 to 1, with at most
/// three digits after the point.
fn weight(text: &str) -> Option<u16> {
    let (whole, part) = text.split_once('.').unwrap_or((text, ""));
    if part.len() > 3 || !part.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let part: u16 = format!("{part:0<3}").parse().ok()?;
    match (whole, part) {
        ("0", part) => Some(part),
        ("1", 0) => Some(WHOLE),
        _ => None,
    }
}

/// The `Vary` of an answer that was chosen by the request's header `name`,
/// beside what it says already, `present`, several lines of it joined by
/// commas.
///
/// The header is named once, whatever its case, and a `*`, which says that
/// anything about the request may have chosen, stays that alone. It is on
/// every answer the header might have changed, one it left as it is among
/// them: a cache learns from the answer it holds, whichever that is.
///
/// ```
/// use lunarlight_http::coding::{ACCEPT_ENCODING, vary};
///
/// assert_eq!(vary(None, ACCEPT_ENCODING), "Accept-Encoding");
/// assert_eq!(vary(Some("Origin"), ACCEPT_ENCODING), "Origin, Accept-Encoding");
/// ```
#[must_use]
pub fn vary(present: Option<&str>, name: &str) -> String {
    let named: Vec<&str> = present
        .unwrap_or_default()
        .split(',')
        .map(|member| member.trim_matches([' ', '\t']))
        .filter(|member| !member.is_empty())
        .collect();
    if name == ANY || named.contains(&ANY) {
        return ANY.to_owned();
    }
    let there = named.iter().any(|member| member.eq_ignore_ascii_case(name));
    let added = (!there).then_some(name);
    let named: Vec<&str> = named.into_iter().chain(added).collect();
    named.join(", ")
}

/// The `ETag` of an answer whose bytes are not the ones `tag` was made of,
/// packed on the way out for one: the same tag, weak. Nothing where `tag` is
/// not an entity tag in printable ASCII, and the answer then has none.
///
/// A strong tag says two answers are the same to the byte, which a packed
/// one and the plain one are not (section 8.8.3.3). A weak one says that one
/// is as good as the other: a client that asks with `If-None-Match` is still
/// told `304`, and no part of one is joined to the other, as `If-Range`
/// takes a strong tag alone.
///
/// ```
/// use lunarlight_http::coding::weakened;
///
/// assert_eq!(weakened("\"v1\"").as_deref(), Some("W/\"v1\""));
/// assert_eq!(weakened("W/\"v1\"").as_deref(), Some("W/\"v1\""));
/// assert_eq!(weakened("v1"), None);
/// ```
#[must_use]
pub fn weakened(tag: &str) -> Option<String> {
    let quoted = tag.strip_prefix("W/").unwrap_or(tag);
    let opaque = quoted.strip_prefix('"')?.strip_suffix('"')?;
    let held = |byte: u8| byte.is_ascii_graphic() && byte != b'"';
    opaque.bytes().all(held).then(|| format!("W/{quoted}"))
}

#[cfg(test)]
mod tests;
