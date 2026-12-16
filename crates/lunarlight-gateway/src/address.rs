//! The WebSocket addresses a session connects to, read as a WebSocket client
//! reads them.

use lunarlight_http::HostName;
use lunarlight_http::base::has_login;
use lunarlight_url::{Host, Position, Url};

use crate::error::{Error, Reason};

/// `text`, where it is a `wss` URL with a host and no login before it, not
/// even an empty one, as `lunarlight-http` finds a login in either reading
/// of a URL: a WebSocket client sends a login it finds as a credential.
///
/// # Errors
///
/// [`Reason::Url`] where it is not.
pub(crate) fn wss(text: &str) -> Result<Url, Error> {
    Url::parse(text)
        .ok()
        .filter(|url| url.scheme() == "wss" && url.host().is_some() && !has_login(text))
        .ok_or_else(|| Error::new(Reason::Url))
}

/// The text of `url` with the query `query`, or with none, and the rest of
/// it as it is. The query is one a URL was read with, so it is written as
/// it is: nothing in it is escaped again.
pub(crate) fn queried(url: &Url, query: Option<&str>) -> String {
    let before = url.expose_slice(..Position::AfterPath).unwrap_or_default();
    let after = url.expose_slice(Position::AfterQuery..).unwrap_or_default();
    match query {
        Some(query) => format!("{before}?{query}{after}"),
        None => format!("{before}{after}"),
    }
}

/// Whether `url` is on a host that is one of `domains` or under one: a
/// name, not an address, whose last labels are the domain's.
///
/// A platform names where the next connection opens, and a session sends
/// its token there. So a frame that names a host elsewhere is not followed:
/// the platform's own word is no proof that the frame came from it.
pub(crate) fn under(url: &Url, domains: &[HostName]) -> bool {
    let Some(Host::Domain(host)) = url.host() else {
        return false;
    };
    let host = host.trim_end_matches('.');
    domains.iter().any(|domain| {
        let folded = domain.folded();
        let domain = folded.trim_end_matches('.');
        host == domain
            || host
                .strip_suffix(domain)
                .is_some_and(|rest| rest.ends_with('.'))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn domains(names: &[&str]) -> Vec<HostName> {
        names
            .iter()
            .map(|name| HostName::new(name).unwrap())
            .collect()
    }

    #[test]
    fn a_wss_url_names_a_host_and_no_login() {
        assert!(wss("wss://gateway.discord.gg/?v=10").is_ok());
        for refused in [
            "https://gateway.discord.gg/",
            "ws://gateway.discord.gg/",
            "wss://user:pass@gateway.discord.gg/",
            "wss://user@gateway.discord.gg/",
            "wss://:pass@gateway.discord.gg/",
            "wss://@gateway.discord.gg/",
            "not a url",
        ] {
            assert_eq!(
                wss(refused).map_err(|error| error.kind()),
                Err("bad_url"),
                "{refused}"
            );
        }
    }

    #[test]
    fn a_query_is_written_in_place_of_any_other_and_the_rest_kept() {
        let url = wss("wss://gateway.discord.gg/a?old#f").unwrap();
        assert_eq!(
            queried(&url, Some("v=10&encoding=json")),
            "wss://gateway.discord.gg/a?v=10&encoding=json#f"
        );
        assert_eq!(queried(&url, None), "wss://gateway.discord.gg/a#f");
        let bare = wss("wss://gateway.discord.gg").unwrap();
        assert_eq!(queried(&bare, Some("")), "wss://gateway.discord.gg/?");
        assert_eq!(queried(&bare, None), "wss://gateway.discord.gg/");
    }

    #[test]
    fn a_host_is_under_a_domain_by_whole_labels() {
        let discord = domains(&["discord.gg"]);
        let under_discord = |text: &str| under(&wss(text).unwrap(), &discord);
        assert!(under_discord("wss://discord.gg/"));
        assert!(under_discord("wss://gateway-us-east1-b.discord.gg/"));
        assert!(under_discord("wss://GATEWAY.Discord.GG./"));
        assert!(!under_discord("wss://evildiscord.gg/"));
        assert!(!under_discord("wss://discord.gg.evil.example/"));
        assert!(!under_discord("wss://192.0.2.1/"));
        assert!(!under_discord("wss://[2001:db8::1]/"));
        let rooted = domains(&["Slack.com."]);
        assert!(under(
            &wss("wss://wss-primary.slack.com/link").unwrap(),
            &rooted
        ));
        assert!(!under(&wss("wss://wss-primary.slack.com/").unwrap(), &[]));
    }
}
