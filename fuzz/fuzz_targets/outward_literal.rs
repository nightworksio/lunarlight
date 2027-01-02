//! `lunarlight_egress::outward` judges any host without stopping the
//! process, and reads every spelling of an address as that address.
//!
//! The input is a host. It is read by `literal` and held to three things: an
//! address the standard library reads, it reads as the same; an address it
//! reads, it reads again from its standard spelling, and an IPv6 one from
//! that in brackets too; and `addresses` asks the resolver about no host that
//! is an address, and refuses a special-use name and a name of one label
//! unasked. Then the host is put in a URL, and where a browser reads that
//! URL's host as an internal address, `checked` refuses the request, whatever
//! the resolver says.

#![no_main]

use std::future::{Future, ready};
use std::net::{IpAddr, Ipv4Addr};

use libfuzzer_sys::fuzz_target;
use lunarlight_egress::outward::{InwardError, addresses, checked, internal, literal};
use lunarlight_egress::{Resolver, ResolverError};
use lunarlight_http::host::{customary, special_use, unrooted};
use lunarlight_http::{Method, Request};
use lunarlight_secret::SecretText;
use lunarlight_testkit::answered;
use lunarlight_url::{Host, Url};

/// Why a future that has not answered at once is a finding: nothing here
/// waits.
const WAITED: &str = "nothing here waits";

/// An address out on the internet, which every name stands for here.
const OUTSIDE: IpAddr = IpAddr::V4(Ipv4Addr::new(1, 1, 1, 1));

/// Answers every name with [`OUTSIDE`], so that only a host written as an
/// address can be refused.
struct Outside;

impl Resolver for Outside {
    fn addresses(
        &self,
        host: &str,
    ) -> impl Future<Output = Result<Vec<IpAddr>, ResolverError>> + Send {
        assert_eq!(literal(host), None, "the resolver is asked for an address");
        let special = special_use(host).or_else(|| customary(host));
        assert_eq!(
            special, None,
            "the resolver is asked for a special-use name"
        );
        ready(Ok(vec![OUTSIDE]))
    }
}

fuzz_target!(|data: &[u8]| {
    let Ok(host) = std::str::from_utf8(data) else {
        return;
    };
    let read = literal(host);
    if let Ok(strict) = host.parse::<IpAddr>() {
        assert_eq!(read, Some(strict), "a plain address is read otherwise");
    }
    let expected = match read {
        Some(address) => {
            assert_eq!(literal(&address.to_string()), Some(address));
            if address.is_ipv6() {
                assert_eq!(literal(&format!("[{address}]")), read);
            }
            if internal(address) {
                Err(InwardError::Internal(address))
            } else {
                Ok(vec![address])
            }
        }
        // A name with an empty label names no host, whatever else it is.
        None if host
            .strip_suffix('.')
            .unwrap_or(host)
            .split('.')
            .any(str::is_empty) =>
        {
            Err(InwardError::Nameless)
        }
        None => match special_use(host).or_else(|| customary(host)) {
            Some(listed) => Err(InwardError::SpecialUse(listed)),
            None if !unrooted(host).contains('.') => Err(InwardError::OneLabel),
            None => Ok(vec![OUTSIDE]),
        },
    };
    assert_eq!(answered(addresses(&Outside, host)).expect(WAITED), expected);

    let url = format!("http://{host}/");
    let request = Request::new(Method::Get, SecretText::plain(url.as_str()));
    let answer = answered(checked(&Outside, request)).expect(WAITED);
    let browsed = Url::parse(&url).ok().and_then(|url| match url.host()? {
        Host::Ipv4(address) => Some(IpAddr::V4(address)),
        Host::Ipv6(address) => Some(IpAddr::V6(address)),
        Host::Domain(_) | Host::Opaque(_) | Host::Empty => None,
    });
    if let Some(address) = browsed.filter(|address| internal(*address)) {
        assert!(answer.is_err(), "{address} is reached");
    }
    if let Ok(request) = answer {
        let held = request
            .addresses
            .expect("a checked request is held to addresses");
        assert!(!held.is_empty() && !held.iter().any(|address| internal(*address)));
    }
});
