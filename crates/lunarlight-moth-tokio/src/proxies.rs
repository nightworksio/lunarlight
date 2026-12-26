//! The proxies in front of a native process, as its environment names
//! them.

use lunarlight_http::proxy::{Forwarding, Range};
use lunarlight_moth::TrustedProxies;

use crate::error::ConfigError;

/// The variable [`proxies_from_environment`] reads the trusted proxies
/// from, each an address or a network, parted by commas, such as
/// `10.0.0.0/8, 192.0.2.1`.
pub const TRUSTED_PROXIES: &str = "TRUSTED_PROXIES";

/// The variable [`proxies_from_environment`] reads the header they write
/// from: `Forwarded` (RFC 7239) or `X-Forwarded-For`, in any case.
pub const FORWARDED_HEADER: &str = "FORWARDED_HEADER";

/// The proxies a process trusts to name a request's client, each variable
/// read through `read`, which answers a variable's value where it is set:
/// `|name| std::env::var(name).ok()`.
///
/// None where neither variable is set. Where one is, so must the other be:
/// proxies whose header nobody named, or a header nobody was trusted to
/// write, would each leave every client the proxy with nothing said.
///
/// `Config::from_environment` reads them for a `Host`. An application served
/// by a [`Server`](crate::Server) is told of them with `App::trusting`.
///
/// # Errors
///
/// [`ConfigError::Missing`] where one of the two is set alone, naming the
/// other, and [`ConfigError::Unreadable`] where [`FORWARDED_HEADER`] names
/// neither header, or [`TRUSTED_PROXIES`] is no list of ranges, or one
/// `lunarlight_moth`'s `TrustedProxies` refuses.
pub fn proxies_from_environment(
    read: impl Fn(&str) -> Option<String>,
) -> Result<Option<TrustedProxies>, ConfigError> {
    let (trusted, header) = match (read(TRUSTED_PROXIES), read(FORWARDED_HEADER)) {
        (None, None) => return Ok(None),
        (Some(trusted), Some(header)) => (trusted, header),
        (Some(_), None) => return Err(ConfigError::Missing(FORWARDED_HEADER)),
        (None, Some(_)) => return Err(ConfigError::Missing(TRUSTED_PROXIES)),
    };
    let forwarding = [Forwarding::Forwarded, Forwarding::XForwardedFor]
        .into_iter()
        .find(|forwarding| header.trim().eq_ignore_ascii_case(forwarding.name()))
        .ok_or(ConfigError::Unreadable(FORWARDED_HEADER))?;
    let ranges = trusted
        .split(',')
        .map(|range| range.trim().parse::<Range>());
    let ranges = ranges
        .collect::<Result<Vec<_>, _>>()
        .map_err(|_| ConfigError::Unreadable(TRUSTED_PROXIES))?;
    TrustedProxies::new(forwarding, ranges)
        .map(Some)
        .map_err(|_| ConfigError::Unreadable(TRUSTED_PROXIES))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The proxies of an environment of `variables`.
    fn proxies(variables: &[(&str, &str)]) -> Result<Option<TrustedProxies>, ConfigError> {
        proxies_from_environment(|name| {
            let set = variables.iter().find(|(set, _)| *set == name);
            set.map(|(_, value)| (*value).to_owned())
        })
    }

    /// The proxies at `ranges`, which write `forwarding`.
    fn named(forwarding: Forwarding, ranges: &[&str]) -> TrustedProxies {
        let ranges = ranges.iter().map(|range| range.parse().unwrap());
        TrustedProxies::new(forwarding, ranges).unwrap()
    }

    #[test]
    fn an_environment_names_its_proxies_and_their_header_or_neither() {
        assert_eq!(proxies(&[]), Ok(None));
        let both = [
            (TRUSTED_PROXIES, " 10.0.0.0/8, 192.0.2.1 "),
            (FORWARDED_HEADER, "x-forwarded-for"),
        ];
        let listed = named(Forwarding::XForwardedFor, &["10.0.0.0/8", "192.0.2.1"]);
        assert_eq!(proxies(&both), Ok(Some(listed)));
        let standard = [
            (TRUSTED_PROXIES, "10.0.0.0/8"),
            (FORWARDED_HEADER, " Forwarded "),
        ];
        let one = named(Forwarding::Forwarded, &["10.0.0.0/8"]);
        assert_eq!(proxies(&standard), Ok(Some(one)));
    }

    #[test]
    fn one_without_the_other_or_what_cannot_be_read_names_its_variable() {
        let trusted = (TRUSTED_PROXIES, "10.0.0.0/8");
        let header = (FORWARDED_HEADER, "forwarded");
        for (variables, refused) in [
            (vec![trusted], ConfigError::Missing(FORWARDED_HEADER)),
            (vec![header], ConfigError::Missing(TRUSTED_PROXIES)),
            (
                vec![trusted, (FORWARDED_HEADER, "x-real-ip")],
                ConfigError::Unreadable(FORWARDED_HEADER),
            ),
            (
                vec![(TRUSTED_PROXIES, "*"), header],
                ConfigError::Unreadable(TRUSTED_PROXIES),
            ),
            (
                vec![(TRUSTED_PROXIES, "10.0.0.1, 0.0.0.0/0"), header],
                ConfigError::Unreadable(TRUSTED_PROXIES),
            ),
            (
                vec![(TRUSTED_PROXIES, ""), header],
                ConfigError::Unreadable(TRUSTED_PROXIES),
            ),
        ] {
            assert_eq!(proxies(&variables), Err(refused));
        }
    }
}
