//! The proxies in front of a native process, as its settings name them.

use lunarlight_http::proxy::Forwarding;
use lunarlight_ip::Range;
use lunarlight_moth::TrustedProxies;
use lunarlight_said::Message;
use lunarlight_secret::{Secret, Secrets};
use lunarlight_settings::{Fault, Reader, Setting};

use crate::messages;

/// The setting [`trusted_proxies`] reads the proxies from, each an address
/// or a network, parted by commas, such as `10.0.0.0/8, 192.0.2.1`.
pub const TRUSTED_PROXIES: &str = "TRUSTED_PROXIES";

/// The setting [`trusted_proxies`] reads the header they write from:
/// `Forwarded` (RFC 7239) or `X-Forwarded-For`, in any case.
pub const FORWARDED_HEADER: &str = "FORWARDED_HEADER";

/// The proxies of a list, by the header they may write.
struct Listed {
    forwarded: TrustedProxies,
    x_forwarded_for: TrustedProxies,
}

impl Setting for Listed {
    fn expects() -> Message<'static> {
        messages::expects_networks()
    }

    fn read(text: Secret<String>) -> Option<Self> {
        let ranges = text.expose().split(',').map(|range| range.trim().parse());
        let ranges: Vec<Range> = ranges.collect::<Result<_, _>>().ok()?;
        let writing = |forwarding| TrustedProxies::new(forwarding, ranges.iter().copied()).ok();
        Some(Self {
            forwarded: writing(Forwarding::Forwarded)?,
            x_forwarded_for: writing(Forwarding::XForwardedFor)?,
        })
    }
}

/// The header proxies write.
struct Header(Forwarding);

impl Setting for Header {
    fn expects() -> Message<'static> {
        messages::expects_header()
    }

    fn read(text: Secret<String>) -> Option<Self> {
        let mut known = [Forwarding::Forwarded, Forwarding::XForwardedFor].into_iter();
        let written = text.expose().trim();
        known
            .find(|forwarding| written.eq_ignore_ascii_case(forwarding.name()))
            .map(Self)
    }
}

/// The proxies a process trusts to name a request's client, asked of
/// `from`, the reader of its settings, for `App::trusting`.
///
/// None where neither setting is there. Where one is, so must the other be:
/// proxies whose header nobody named, or a header nobody was trusted to
/// write, would each leave every client the proxy with nothing said.
///
/// `Config::read` reads them for a `Host`. An application served by a
/// [`Server`](crate::Server) is told of them with `App::trusting`.
///
/// # Errors
///
/// The [`Fault`] where one of the two is set alone, naming the other, where
/// [`FORWARDED_HEADER`] names neither header, and where [`TRUSTED_PROXIES`]
/// is no list of ranges or one `lunarlight_moth`'s `TrustedProxies` refuses.
/// The reader keeps each.
pub async fn trusted_proxies<S: Secrets + ?Sized>(
    from: &mut Reader<'_, S>,
) -> Result<Option<TrustedProxies>, Fault> {
    let listed = from.optional::<Listed>(TRUSTED_PROXIES).await;
    let header = from.optional::<Header>(FORWARDED_HEADER).await;
    match (listed?, header?) {
        (None, None) => Ok(None),
        (Some(listed), Some(Header(Forwarding::Forwarded))) => Ok(Some(listed.forwarded)),
        (Some(listed), Some(_)) => Ok(Some(listed.x_forwarded_for)),
        (Some(_), None) => Err(from.missing(FORWARDED_HEADER)),
        (None, Some(_)) => Err(from.missing(TRUSTED_PROXIES)),
    }
}

#[cfg(test)]
mod tests {
    use lunarlight_testkit::answered;

    use super::*;
    use crate::testing::set;

    /// The proxies of an environment of `variables`, or why it names none.
    fn proxies(variables: &[(&str, &str)]) -> Result<Option<TrustedProxies>, String> {
        let secrets = set(variables);
        let mut from = Reader::new(&secrets);
        let proxies = answered(trusted_proxies(&mut from)).unwrap();
        from.finish(|| proxies)
            .map_err(|refused| refused.to_string())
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
    fn one_without_the_other_or_what_cannot_be_read_names_its_setting() {
        let trusted = (TRUSTED_PROXIES, "10.0.0.0/8");
        let header = (FORWARDED_HEADER, "forwarded");
        let list = format!("TRUSTED_PROXIES is not {}", Listed::expects());
        for (variables, refused) in [
            (vec![trusted], "FORWARDED_HEADER is missing"),
            (vec![header], "TRUSTED_PROXIES is missing"),
            (
                vec![trusted, (FORWARDED_HEADER, "x-real-ip")],
                "FORWARDED_HEADER is not Forwarded or X-Forwarded-For",
            ),
            (vec![(TRUSTED_PROXIES, "*"), header], &list),
            (
                vec![(TRUSTED_PROXIES, "10.0.0.1, 0.0.0.0/0"), header],
                &list,
            ),
        ] {
            let refused = format!("1 setting cannot be used: {refused}");
            assert_eq!(proxies(&variables), Err(refused));
        }
    }
}
