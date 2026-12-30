//! The address of a Postgres server, held to TLS unless it says otherwise.
//!
//! The host reads an address as Postgres's own clients do, as a URL or as
//! `key=value` pairs, and Postgres's default `sslmode`, `prefer`, speaks
//! plain text to anyone who answers that they know no TLS. So an address
//! that says no mode, or that one, is given `sslmode=require`, which the
//! host reads in its place: of a setting given twice, the host keeps the
//! last.
//!
//! An address is judged as the host reads it, quirks and all, since a
//! setting this side reads that the host does not, or one the host reads
//! that this side does not, would leave the connection in plain text:
//!
//! - A URL's login runs to its first `@`, wherever it is, and its query
//!   begins at the first `?` after that. Each key and value of the query
//!   is percent-decoded, so `sslmode=pr%65fer` is `prefer` here too.
//! - Pairs end at a key that is empty, as at a lone `=`: the host reads no
//!   further, so a setting is written after the last pair it reads, not
//!   after the end of the address.
//! - A backslash takes the character after it as it is, and one at the end
//!   of the address takes none, so it is left out where a setting is
//!   written after it, which it would otherwise take into its value.
//! - A value out of quotes that is empty is refused, as is a quote that is
//!   not closed.
//!
//! An address the host refuses is given back as it is, for the host to
//! refuse: a setting written after it could make it one the host reads,
//! with that setting taken into another's value.
//!
//! A connect timeout and a statement timeout are written into it the same
//! way, after what it says, where the caller gives them, as the host takes
//! no timeout but in the address.

use lunarlight_encoding::percent;

/// `address` with `sslmode=require` after it, where it says no `sslmode`
/// or says `prefer`.
pub(crate) fn secured(address: &str) -> String {
    let Some(read) = Read::of(address) else {
        return address.to_owned();
    };
    if read.last("sslmode").is_some_and(|mode| mode != "prefer") {
        return address.to_owned();
    }
    read.appended(&[("sslmode", "require".to_owned())])
}

/// `address` with a connect timeout of `connect_seconds` and a statement
/// timeout of `statement_millis` after it, as a caller would write them:
/// `connect_timeout`, which the host reads in whole seconds, and
/// `options=-c statement_timeout=…`.
///
/// What the address sets itself wins, as it is the operator's: a
/// `connect_timeout` it has is kept, and the statement timeout is written
/// before the `options` it has, which the one written after holds whole,
/// so a `statement_timeout` among them is set after this one, and every
/// other option is kept.
pub(crate) fn within(address: &str, connect_seconds: u128, statement_millis: u128) -> String {
    let Some(read) = Read::of(address) else {
        return address.to_owned();
    };
    let mut settings = Vec::new();
    if read.last("connect_timeout").is_none() {
        settings.push(("connect_timeout", connect_seconds.to_string()));
    }
    let statement = format!("-c statement_timeout={statement_millis}");
    let options = match read.last("options") {
        Some(own) => format!("{statement} {own}"),
        None => statement,
    };
    settings.push(("options", options));
    read.appended(&settings)
}

/// An address as the host reads it.
struct Read<'a> {
    /// Whether it is a URL, and not `key=value` pairs.
    url: bool,
    /// Each setting it gives, key and value, in the order it gives them.
    settings: Vec<(String, String)>,
    /// What of it the host reads, after which a setting is written.
    text: &'a str,
}

impl<'a> Read<'a> {
    /// `address` as the host reads it, or none where the host refuses it
    /// for its form.
    fn of(address: &'a str) -> Option<Self> {
        if scheme_stripped(address).is_some() {
            url(address)
        } else {
            pairs(address)
        }
    }

    /// The last value the address gives `key`: of a setting given twice,
    /// the host keeps the last.
    fn last(&self, key: &str) -> Option<&str> {
        self.settings
            .iter()
            .rfind(|(named, _)| named == key)
            .map(|(_, value)| value.as_str())
    }

    /// The address with each of `settings` after what the host reads of
    /// it, written as the address writes its own: in a URL's query, each
    /// value percent-encoded, or as pairs, each value in quotes with a
    /// backslash before a quote and a backslash in it.
    fn appended(&self, settings: &[(&str, String)]) -> String {
        if self.url {
            let joined = match url_query(self.text) {
                None => "?",
                Some(query) if query.is_empty() || query.ends_with('&') => "",
                Some(_) => "&",
            };
            let written: Vec<String> = settings
                .iter()
                .map(|(key, value)| {
                    let value = percent::encode(value.as_bytes(), percent::Kept::UNRESERVED);
                    format!("{key}={value}")
                })
                .collect();
            format!("{}{joined}{}", self.text, written.join("&"))
        } else {
            let written: Vec<String> = settings
                .iter()
                .map(|(key, value)| format!(" {key}={}", quoted(value)))
                .collect();
            format!("{}{}", self.text, written.concat())
        }
    }
}

/// `value` as a pair writes it: as it is where it is a word of letters,
/// digits and the marks no reader takes for more, and otherwise in quotes.
fn quoted(value: &str) -> String {
    let plain = !value.is_empty()
        && value
            .chars()
            .all(|char| char.is_ascii_alphanumeric() || matches!(char, '-' | '_' | '.'));
    if plain {
        return value.to_owned();
    }
    let mut written = String::from("'");
    for char in value.chars() {
        if matches!(char, '\\' | '\'') {
            written.push('\\');
        }
        written.push(char);
    }
    written.push('\'');
    written
}

/// What follows the scheme of the URL `address`, or none where it is no
/// URL the host reads as one.
fn scheme_stripped(address: &str) -> Option<&str> {
    ["postgres://", "postgresql://"]
        .iter()
        .find_map(|scheme| address.strip_prefix(scheme))
}

/// The query of the URL `address`, as the host finds it: its login runs
/// to the first `@`, wherever that is, so a `?` before it is the login's,
/// and the query begins at the first `?` after it.
fn url_query(address: &str) -> Option<&str> {
    let rest = scheme_stripped(address)?;
    let rest = rest.split_once('@').map_or(rest, |(_, after)| after);
    rest.split_once('?').map(|(_, query)| query)
}

/// The URL `address` as the host reads it: each key of its query runs to
/// the next `=` and its value to the next `&`, each percent-decoded. A key
/// with no `=` after it, or a key or a value that decodes to no UTF-8, is
/// refused. A `host` is decoded by rules of its own, and as no `host` is
/// asked for here, it is not read.
fn url(address: &str) -> Option<Read<'_>> {
    let mut settings = Vec::new();
    let mut rest = url_query(address).unwrap_or("");
    while !rest.is_empty() {
        let (key, after) = rest.split_once('=')?;
        let (value, after) = after.split_once('&').unwrap_or((after, ""));
        let key = decoded(key)?;
        if key != "host" {
            let value = decoded(value)?;
            settings.push((key, value));
        }
        rest = after;
    }
    Some(Read {
        url: true,
        settings,
        text: address,
    })
}

/// `text` with its percent-escapes read, or none where what they write is
/// no UTF-8.
fn decoded(text: &str) -> Option<String> {
    String::from_utf8(percent::decode(text)).ok()
}

/// The `key=value` pairs of `address` as the host reads them: up to the
/// first key that is empty, which ends them, each key running to a space
/// or an `=`. A key with no `=` after it, or a value that cannot be read,
/// is refused.
fn pairs(address: &str) -> Option<Read<'_>> {
    let mut settings = Vec::new();
    let mut text = "";
    let mut rest = address;
    loop {
        rest = rest.trim_start();
        let end = rest.find(|char: char| char == '=' || char.is_whitespace());
        let (key, after) = rest.split_at(end.unwrap_or(rest.len()));
        if key.is_empty() {
            return Some(Read {
                url: false,
                settings,
                text,
            });
        }
        let after = after.trim_start().strip_prefix('=')?.trim_start();
        let (value, after, dangling) = value(after)?;
        settings.push((key.to_owned(), value));
        let through = address.strip_suffix(after).unwrap_or(address);
        text = if dangling {
            through.strip_suffix('\\').unwrap_or(through)
        } else {
            through
        };
        rest = after;
    }
}

/// The value that `text` begins with, what follows it, and whether it
/// ends in a backslash that takes no character, at the end of `text`.
///
/// A value is one in quotes, or one that ends where space begins, in
/// either of which a backslash takes the character after it as it is. One
/// in quotes that is not closed, or one out of them that is empty, cannot
/// be read.
fn value(text: &str) -> Option<(String, &str, bool)> {
    let (quoted, mut chars) = match text.strip_prefix('\'') {
        Some(inside) => (true, inside.chars()),
        None => (false, text.chars()),
    };
    let mut value = String::new();
    let (after, dangling) = loop {
        let before = chars.as_str();
        match chars.next() {
            None if quoted => return None,
            None => break ("", false),
            Some('\'') if quoted => return Some((value, chars.as_str(), false)),
            Some(char) if !quoted && char.is_whitespace() => break (before, false),
            Some('\\') => match chars.next() {
                Some(char) => value.push(char),
                None if quoted => return None,
                None => break ("", true),
            },
            Some(char) => value.push(char),
        }
    };
    (!value.is_empty()).then_some((value, after, dangling))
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
            // A quote inside a value that does not open with one is a
            // character of it, so the value runs on past it.
            ("password=it's", "password=it's sslmode=require"),
            // A URL's `host` is read by rules of its own.
            (
                "postgres:///notes?host=/run/postgresql",
                "postgres:///notes?host=/run/postgresql&sslmode=require",
            ),
            // The host decodes a key and a value before it reads them.
            (
                "postgres://db.example/n?sslmode=pr%65fer",
                "postgres://db.example/n?sslmode=pr%65fer&sslmode=require",
            ),
            (
                "postgres://db.example/n?ssl%6Dode=prefer",
                "postgres://db.example/n?ssl%6Dode=prefer&sslmode=require",
            ),
            // A URL's login runs to its first `@`, and its query begins
            // after that.
            (
                "postgres://ada:pa?ss@db.example/n",
                "postgres://ada:pa?ss@db.example/n?sslmode=require",
            ),
            (
                "postgres://db.example/n?application_name=a@b&sslmode=disable",
                "postgres://db.example/n?application_name=a@b&sslmode=disable?sslmode=require",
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
            // A quote inside a value that does not open with one is a
            // character of it.
            "host=db.example password=it's sslmode=disable",
            "postgres://db.example/n?ssl%6dode=disabl%65",
            "postgres://db.example/n?sslmode=%72equire",
            "postgres://ada@db.example/n?sslmode=disable",
            "postgres://ada:a@b@db.example/n?sslmode=disable",
            "postgres://db.example/n?a=@b?sslmode=disable",
            // A `host` is not decoded as the other keys are, so one that
            // would decode to no UTF-8 is not refused.
            "postgres:///n?host=%FF&sslmode=disable",
            // A value in quotes may be empty.
            "host=db.example password='' sslmode=disable",
            // The pairs end at an empty key, so what follows it is not read.
            "host=db.example sslmode=disable = sslmode=prefer",
        ] {
            assert_eq!(secured(address), address, "{address}");
        }
    }

    #[test]
    fn an_address_the_host_refuses_is_given_back_for_it_to_refuse() {
        for address in [
            "host",
            "host=db.example password='unclosed",
            "sslmode='disable",
            "host=db.example password='a\\",
            "host=db.example password='a\\'",
            // A value out of quotes is not empty, and a backslash that
            // takes nothing adds nothing to it. Written after it, a
            // setting would be taken into its value.
            "host=db.example password=",
            "host=db.example password= ",
            "host=db.example password=\\",
            "host=\\",
            // A key with no `=` after it, or that decodes to no UTF-8, and
            // a value that decodes to none.
            "postgres://db.example/n?sslmode",
            "postgres://db.example/n?a=1&sslmode",
            "postgres://db.example/n?sslmode=%FF",
            "postgres://db.example/n?ssl%FFmode=disable",
            "postgres://db.example/n?sslmode=disable&sslmode=%FF",
        ] {
            assert!(Read::of(address).is_none(), "{address}");
            assert_eq!(secured(address), address);
            assert_eq!(within(address, 10, 500), address);
        }
    }

    #[test]
    fn a_backslash_that_ends_the_address_takes_nothing() {
        for (address, secured_as) in [
            (
                "host=db.example password=a\\",
                "host=db.example password=a sslmode=require",
            ),
            (
                "host=db.example password=a\\\\",
                "host=db.example password=a\\\\ sslmode=require",
            ),
            (
                "password=a\\ sslmode=disable",
                "password=a\\ sslmode=disable sslmode=require",
            ),
        ] {
            assert_eq!(secured(address), secured_as, "{address}");
        }
        let read = Read::of("host=db.example password=a\\").unwrap();
        assert_eq!(read.last("password"), Some("a"));
        assert_eq!(read.text, "host=db.example password=a");
        let read = Read::of("password=a\\\\").unwrap();
        assert_eq!(read.last("password"), Some("a\\"));
        let read = Read::of("password=a\\ sslmode=disable").unwrap();
        assert_eq!(read.last("password"), Some("a sslmode=disable"));
        assert_eq!(read.last("sslmode"), None);
    }

    #[test]
    fn pairs_end_at_an_empty_key_and_a_setting_is_written_where_they_end() {
        for (address, secured_as) in [
            (
                "host=db.example =x sslmode=disable",
                "host=db.example sslmode=require",
            ),
            ("= sslmode=disable", " sslmode=require"),
            (
                "host='db.example'=x sslmode=disable",
                "host='db.example' sslmode=require",
            ),
            ("host=db.example   ", "host=db.example sslmode=require"),
            ("   ", " sslmode=require"),
        ] {
            assert_eq!(secured(address), secured_as, "{address}");
        }
        assert_eq!(
            within("host=db.example =x connect_timeout=3", 10, 500),
            "host=db.example connect_timeout=10 options='-c statement_timeout=500'",
        );
    }

    #[test]
    fn an_address_is_given_the_timeouts_it_does_not_set_itself() {
        for (address, within_as) in [
            (
                "postgres://db.example/notes",
                "postgres://db.example/notes?connect_timeout=10&options=-c%20statement_timeout%3D500",
            ),
            (
                "postgres://db.example/notes?sslmode=require",
                "postgres://db.example/notes?sslmode=require&connect_timeout=10&options=-c%20statement_timeout%3D500",
            ),
            (
                "postgres://db.example/notes?",
                "postgres://db.example/notes?connect_timeout=10&options=-c%20statement_timeout%3D500",
            ),
            (
                "host=db.example dbname=notes",
                "host=db.example dbname=notes connect_timeout=10 options='-c statement_timeout=500'",
            ),
            // The address's own connect timeout is kept.
            (
                "postgres://db.example/notes?connect_timeout=3",
                "postgres://db.example/notes?connect_timeout=3&options=-c%20statement_timeout%3D500",
            ),
            (
                "postgres://db.example/notes?connect%5Ftimeout=3",
                "postgres://db.example/notes?connect%5Ftimeout=3&options=-c%20statement_timeout%3D500",
            ),
            (
                "host=db.example connect_timeout = 3",
                "host=db.example connect_timeout = 3 options='-c statement_timeout=500'",
            ),
            // Its own options are kept after the statement timeout, so a
            // statement timeout among them is set after this one.
            (
                "postgres://db.example/notes?options=-c%20search_path%3Dapp",
                "postgres://db.example/notes?options=-c%20search_path%3Dapp&connect_timeout=10&options=-c%20statement_timeout%3D500%20-c%20search_path%3Dapp",
            ),
            (
                "host=db.example options='-c statement_timeout=9 -c x=\\'y\\''",
                "host=db.example options='-c statement_timeout=9 -c x=\\'y\\'' connect_timeout=10 options='-c statement_timeout=500 -c statement_timeout=9 -c x=\\'y\\''",
            ),
        ] {
            assert_eq!(within(address, 10, 500), within_as, "{address}");
        }
    }

    #[test]
    fn a_value_is_written_as_the_host_reads_it_back() {
        for value in [
            "require",
            "-c a=b",
            "",
            "it's",
            "back\\slash",
            "\u{e9}t\u{e9}",
        ] {
            for address in ["postgres://db.example/n", "host=db.example"] {
                let written = Read::of(address)
                    .unwrap()
                    .appended(&[("options", value.to_owned())]);
                let read = Read::of(&written).unwrap();
                assert_eq!(read.last("options"), Some(value), "{written}");
            }
        }
        assert_eq!(quoted("require"), "require");
        assert_eq!(quoted("a b"), "'a b'");
    }
}
