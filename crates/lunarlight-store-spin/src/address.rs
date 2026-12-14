//! The address of a Postgres server, held to TLS unless it says otherwise.
//!
//! The host reads an address as Postgres's own clients do, as a URL or as
//! `key=value` pairs, and Postgres's default `sslmode`, `prefer`, speaks
//! plain text to anyone who answers that they know no TLS. So an address
//! that says no mode, or that one, is given `sslmode=require`, which the
//! host reads in its place: of a setting given twice, the host keeps the
//! last. A URL's query is read as the host reads it, each key and value
//! percent-decoded, so `sslmode=pr%65fer` is `prefer` here too.

use lunarlight_http::percent;

/// `address` with `sslmode=require` after it, where it says no `sslmode`
/// or says `prefer`.
pub(crate) fn secured(address: &str) -> String {
    let url = ["postgres://", "postgresql://"]
        .iter()
        .any(|scheme| address.starts_with(scheme));
    let mode = if url {
        url_mode(address)
    } else {
        pairs_mode(address)
    };
    if mode.is_some_and(|mode| mode != "prefer") {
        return address.to_owned();
    }
    let joined = if url {
        match address.split_once('?') {
            None => "?",
            Some((_, query)) if query.is_empty() || query.ends_with('&') => "",
            Some(_) => "&",
        }
    } else {
        " "
    };
    format!("{address}{joined}sslmode=require")
}

/// The last `sslmode` the query of the URL `address` sets, its key and its
/// value percent-decoded as the host's driver decodes them. A value that
/// decodes to no UTF-8 is no mode: the host refuses the address it is in.
fn url_mode(address: &str) -> Option<String> {
    let (_, query) = address.split_once('?')?;
    query
        .split('&')
        .filter_map(|pair| pair.split_once('='))
        .filter(|(key, _)| decoded(key).as_deref() == Some("sslmode"))
        .next_back()
        .and_then(|(_, mode)| decoded(mode))
}

/// `text` with its percent-escapes read, or none where what they write is
/// no UTF-8.
fn decoded(text: &str) -> Option<String> {
    String::from_utf8(percent::decode(text)).ok()
}

/// The last `sslmode` the `key=value` pairs of `address` set, or none
/// where they cannot be read, which the host refuses.
fn pairs_mode(address: &str) -> Option<String> {
    let mut rest = address;
    let mut mode = None;
    loop {
        rest = rest.trim_start();
        if rest.is_empty() {
            return mode;
        }
        let end = rest.find(|char: char| char == '=' || char.is_whitespace());
        let (key, after) = rest.split_at(end.unwrap_or(rest.len()));
        let after = after.trim_start().strip_prefix('=')?.trim_start();
        let (value, after) = value(after)?;
        if key == "sslmode" {
            mode = Some(value);
        }
        rest = after;
    }
}

/// The value that `text` begins with, and what follows it: one in quotes,
/// or one that ends where space begins, in either of which a backslash
/// takes the character after it as it is.
fn value(text: &str) -> Option<(String, &str)> {
    let (quoted, mut chars) = match text.strip_prefix('\'') {
        Some(inside) => (true, inside.chars()),
        None => (false, text.chars()),
    };
    let mut value = String::new();
    loop {
        let before = chars.as_str();
        match chars.next() {
            None if quoted => return None,
            None => return Some((value, "")),
            Some('\'') if quoted => return Some((value, chars.as_str())),
            Some(char) if !quoted && char.is_whitespace() => return Some((value, before)),
            Some('\\') => value.push(chars.next()?),
            Some(char) => value.push(char),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_that_says_no_mode_or_prefer_is_held_to_tls() {
        for (address, secured_as) in [
            (
                "postgres://ada@db.example/notes",
                "postgres://ada@db.example/notes?sslmode=require",
            ),
            (
                "postgresql://db.example/notes?connect_timeout=5",
                "postgresql://db.example/notes?connect_timeout=5&sslmode=require",
            ),
            (
                "postgres://db.example/notes?sslmode=prefer",
                "postgres://db.example/notes?sslmode=prefer&sslmode=require",
            ),
            (
                "postgres://db.example/notes?",
                "postgres://db.example/notes?sslmode=require",
            ),
            (
                "postgres://db.example/notes?a=1&",
                "postgres://db.example/notes?a=1&sslmode=require",
            ),
            (
                "postgres://db.example/notes?sslmode=disable&sslmode=prefer",
                "postgres://db.example/notes?sslmode=disable&sslmode=prefer&sslmode=require",
            ),
            (
                "host=db.example dbname=notes",
                "host=db.example dbname=notes sslmode=require",
            ),
            (
                "host=db.example sslmode = prefer",
                "host=db.example sslmode = prefer sslmode=require",
            ),
            (
                "host=db.example password='sslmode=disable'",
                "host=db.example password='sslmode=disable' sslmode=require",
            ),
            ("", " sslmode=require"),
            // The host decodes a key and a value before it reads them.
            (
                "postgres://db.example/n?sslmode=pr%65fer",
                "postgres://db.example/n?sslmode=pr%65fer&sslmode=require",
            ),
            (
                "postgres://db.example/n?ssl%6Dode=prefer",
                "postgres://db.example/n?ssl%6Dode=prefer&sslmode=require",
            ),
            (
                "postgres://db.example/n?sslmode=disable&sslmode=%FF",
                "postgres://db.example/n?sslmode=disable&sslmode=%FF&sslmode=require",
            ),
        ] {
            assert_eq!(secured(address), secured_as, "{address}");
        }
    }

    #[test]
    fn an_address_that_says_its_mode_keeps_it() {
        for address in [
            "postgres://localhost/postgres?sslmode=disable",
            "postgres://db.example/notes?sslmode=require",
            "postgres://db.example/notes?sslmode=prefer&sslmode=disable",
            "host=localhost sslmode=disable",
            "host=db.example sslmode='require' password='a b\\'c'",
            "host=db.example password=a\\ b sslmode=require",
            "postgres://db.example/n?ssl%6dode=disabl%65",
            "postgres://db.example/n?sslmode=%72equire",
        ] {
            assert_eq!(secured(address), address, "{address}");
        }
    }

    #[test]
    fn pairs_that_cannot_be_read_are_held_to_tls() {
        for address in ["host", "host=db.example password='unclosed", "host=\\"] {
            assert_eq!(pairs_mode(address), None, "{address}");
            assert_eq!(secured(address), format!("{address} sslmode=require"));
        }
    }
}
