//! Whether a link leads where a chat target reads a mention, however its
//! address is spelled.
//!
//! A target that reads `https://chat.example/@someone` as a mention opens
//! the address first, as a browser does, and then sees where it leads. So
//! `https://CHAT.example/@someone`, the same with its port or a dot after
//! its host, and the same with a `%40` for its `@` are all that mention. A
//! target's address is told from another by what a browser makes of both,
//! which `lunarlight-url` says.

use lunarlight_encoding::percent::decode;
use lunarlight_url::{Position, Url};

use crate::escape::safe_url;

/// Whether `url` leads to an address that starts with any of `prefixes`.
///
/// One that starts with a prefix as it is written does, which holds a
/// prefix that is no address of its own, such as a host cut short. Every
/// other is judged by the address a browser opens, as it is written into
/// the message. One a browser opens nowhere, or that is longer than is
/// read, leads nowhere that can be told, and is taken for a mention, as its
/// text says as much as a link to it.
pub(crate) fn mentions(url: &str, prefixes: &[&str]) -> bool {
    if prefixes.is_empty() {
        return false;
    }
    if prefixes.iter().any(|prefix| url.starts_with(prefix)) {
        return true;
    }
    let Ok(target) = Url::parse(&safe_url(url)) else {
        return true;
    };
    prefixes
        .iter()
        .filter_map(|prefix| Url::parse(prefix).ok())
        .any(|prefix| leads(&target, &prefix))
}

/// Whether `target` is at the host of `prefix`, and what follows the host
/// starts as that of `prefix` does, each percent-escape read. A login
/// before the host changes neither.
fn leads(target: &Url, prefix: &Url) -> bool {
    target.scheme() == prefix.scheme()
        && host(target) == host(prefix)
        && target.port() == prefix.port()
        && after(target).starts_with(&after(prefix))
}

/// The host of `url` without the dot that may end a whole domain.
fn host(url: &Url) -> Option<&str> {
    url.host_str()
        .map(|host| host.strip_suffix('.').unwrap_or(host))
}

/// What follows the host of `url`, its path, its query and its fragment,
/// with each percent-escape read.
fn after(url: &Url) -> Vec<u8> {
    decode(url.slice(Position::BeforePath..).unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;

    const PREFIXES: [&str; 2] = ["https://chat.example/@", "mailto:bot@"];

    #[test]
    fn another_spelling_of_an_address_is_the_same_mention() {
        for url in [
            "https://chat.example/@a",
            "https://CHAT.example/@a",
            "https://chat.example:443/@a",
            "https://chat.example./@a",
            "https://chat.example/%40a",
            "https://chat%2Eexample/@a",
            "https://b:c@chat.example/@a",
            "https://chat.example/./@a",
            "https://chat.example/b/../@a",
            "https:///chat.example/@a",
            "https://\u{FF43}hat.example/@a",
            "mailto:bot@b.example",
            "mailto:bot%40b.example",
        ] {
            assert!(mentions(url, &PREFIXES), "{url}");
        }
    }

    #[test]
    fn another_address_is_none() {
        for url in [
            "http://chat.example/@a",
            "https://chat.example:8443/@a",
            "https://a.chat.example/@a",
            "https://chat.example/a",
            "https://chat.example/",
            "https://chat.example@b.example/@a",
            "mailto:a@b.example",
        ] {
            assert!(!mentions(url, &PREFIXES), "{url}");
        }
    }

    #[test]
    fn an_address_no_browser_opens_is_a_mention_where_any_is() {
        let long = format!(
            "https://chat.example/{}",
            "a".repeat(lunarlight_url::MOST_URL_BYTES)
        );
        for url in ["https://[a/@b", long.as_str()] {
            assert!(mentions(url, &PREFIXES), "{}", url.len());
            assert!(!mentions(url, &[]), "{}", url.len());
        }
    }

    #[test]
    fn a_prefix_that_is_no_address_is_compared_as_it_is_written() {
        assert!(mentions("https://chat.example/a", &["https://chat.ex"]));
        assert!(mentions("https://chat.example/a", &["https://"]));
        assert!(!mentions("http://chat.example/a", &["https://"]));
    }
}
