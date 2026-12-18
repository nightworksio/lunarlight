//! The address of a Postgres server, held to TLS unless it says otherwise.
//!
//! The host reads an address as Postgres's own clients do, as a URL or as
//! `key=value` pairs, and Postgres's default `sslmode`, `prefer`, speaks
//! plain text to anyone who answers that they know no TLS. So an address
//! that says no mode, or that one, is given `sslmode=require`, which the
//! host reads in its place: of a setting given twice, the host keeps the
//! last. A URL's query is read as the host reads it, each key and value
//! percent-decoded, so `sslmode=pr%65fer` is `prefer` here too.
//!
//! A connect timeout and a statement timeout are written into it the same
//! way, after what it says, where the caller gives them, as the host takes
//! no timeout but in the address.

use lunarlight_http::percent;

/// `address` with `sslmode=require` after it, where it says no `sslmode`
/// or says `prefer`.
pub(crate) fn secured(address: &str) -> String {
    if last(address, "sslmode").is_some_and(|mode| mode != "prefer") {
        return address.to_owned();
    }
    appended(address, &[("sslmode", "require".to_owned())])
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
    let mut settings = Vec::new();
    if last(address, "connect_timeout").is_none() {
        settings.push(("connect_timeout", connect_seconds.to_string()));
    }
    let statement = format!("-c statement_timeout={statement_millis}");
    let options = match last(address, "options") {
        Some(own) => format!("{statement} {own}"),
        None => statement,
    };
    settings.push(("options", options));
    appended(address, &settings)
}

/// Whether `address` is a URL, and not `key=value` pairs.
fn is_url(address: &str) -> bool {
    ["postgres://", "postgresql://"]
        .iter()
        .any(|scheme| address.starts_with(scheme))
}

/// The last value `address` gives `key`, as the host reads it: of a
/// setting given twice, the host keeps the last.
fn last(address: &str, key: &str) -> Option<String> {
    if is_url(address) {
        url_last(address, key)
    } else {
        pairs_last(address, key)
    }
}

/// `address` with each of `settings` after it, written as the address
/// writes its own: in a URL's query, each value percent-encoded, or as
/// pairs, each value in quotes with a backslash before a quote and a
/// backslash in it.
fn appended(address: &str, settings: &[(&str, String)]) -> String {
    if is_url(address) {
        let joined = match address.split_once('?') {
            None => "?",
            Some((_, query)) if query.is_empty() || query.ends_with('&') => "",
            Some(_) => "&",
        };
        let written: Vec<String> = settings
            .iter()
            .map(|(key, value)| {
                let value = percent::encode(value.as_bytes(), percent::Kept::UNRESERVED);
                format!("{key}={value}")
            })
            .collect();
        format!("{address}{joined}{}", written.join("&"))
    } else {
        let written: Vec<String> = settings
            .iter()
            .map(|(key, value)| format!(" {key}={}", quoted(value)))
            .collect();
        format!("{address}{}", written.concat())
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

/// The last `key` the query of the URL `address` sets, its key and its
/// value percent-decoded as the host's driver decodes them. A value that
/// decodes to no UTF-8 is none: the host refuses the address it is in.
fn url_last(address: &str, key: &str) -> Option<String> {
    let (_, query) = address.split_once('?')?;
    query
        .split('&')
        .filter_map(|pair| pair.split_once('='))
        .rfind(|(named, _)| decoded(named).as_deref() == Some(key))
        .and_then(|(_, value)| decoded(value))
}

/// `text` with its percent-escapes read, or none where what they write is
/// no UTF-8.
fn decoded(text: &str) -> Option<String> {
    String::from_utf8(percent::decode(text)).ok()
}

/// The last value the `key=value` pairs of `address` give `key`, or none
/// where they cannot be read, which the host refuses.
fn pairs_last(address: &str, wanted: &str) -> Option<String> {
    let mut rest = address;
    let mut found = None;
    loop {
        rest = rest.trim_start();
        if rest.is_empty() {
            return found;
        }
        let end = rest.find(|char: char| char == '=' || char.is_whitespace());
        let (key, after) = rest.split_at(end.unwrap_or(rest.len()));
        let after = after.trim_start().strip_prefix('=')?.trim_start();
        let (value, after) = value(after)?;
        if key == wanted {
            found = Some(value);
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
            // A quote inside a value that does not open with one is a
            // character of it.
            "host=db.example password=it's sslmode=disable",
            "postgres://db.example/n?ssl%6dode=disabl%65",
            "postgres://db.example/n?sslmode=%72equire",
        ] {
            assert_eq!(secured(address), address, "{address}");
        }
    }

    #[test]
    fn pairs_that_cannot_be_read_are_held_to_tls() {
        for address in [
            "host",
            "host=db.example password='unclosed",
            "host=\\",
            "sslmode='disable",
        ] {
            assert_eq!(pairs_last(address, "sslmode"), None, "{address}");
            assert_eq!(secured(address), format!("{address} sslmode=require"));
        }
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
            let url = appended("postgres://db.example/n", &[("options", value.to_owned())]);
            assert_eq!(last(&url, "options").as_deref(), Some(value), "{url}");
            let pairs = appended("host=db.example", &[("options", value.to_owned())]);
            assert_eq!(last(&pairs, "options").as_deref(), Some(value), "{pairs}");
        }
        assert_eq!(quoted("require"), "require");
        assert_eq!(quoted("a b"), "'a b'");
    }
}
