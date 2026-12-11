//! What a Worker can be asked to connect to, and what its answers say.

use lunarlight_egress::held_to_addresses;
use lunarlight_socket::{Dial, Handshake};
use zeroize::Zeroizing;

/// Why `dial` cannot be made here, or nothing where it can.
pub(crate) fn undialable(dial: &Dial) -> Option<&'static str> {
    held_to_addresses(dial.addresses.as_deref())
}

/// How `connect()` is asked to secure what `dial` opens: TLS from its first
/// byte, or plain and able to turn to TLS in place. A plain dial is always
/// the second, since whether it turns is its protocol's to say.
pub(crate) const fn transport(dial: &Dial) -> &'static str {
    if dial.opens_secured() {
        "on"
    } else {
        "starttls"
    }
}

/// The URL `fetch` is asked to upgrade for `handshake`, the web URL its
/// URL shares a host and a port with, read as every adapter reads it, in a
/// buffer that is wiped, or why it cannot be.
pub(crate) fn asked(handshake: &Handshake) -> Result<Zeroizing<String>, String> {
    if let Some(why) = held_to_addresses(handshake.addresses.as_deref()) {
        return Err(why.to_owned());
    }
    if let Some(why) = handshake.unsendable() {
        return Err(why);
    }
    let web = handshake.web().map_err(|why| why.to_string())?;
    Ok(web.expose())
}

/// Why a handshake answered with `status` opened no socket, or nothing
/// where `status` is the one that opens one.
pub(crate) fn unanswered(status: u16) -> Option<String> {
    match status {
        101 => None,
        300..=399 => Some(format!(
            "it answered the handshake with {status}, a redirect, which is not followed"
        )),
        status => Some(format!("it answered the handshake with {status}")),
    }
}

/// What a close with `code` says, as the platform reports one: the code
/// the other side closed with, none where its close carried none (`1005`),
/// or that it ended without a close (`1006`). Neither of the two is ever
/// sent: RFC 6455 keeps them for saying so.
pub(crate) fn ended(code: u16) -> Result<Option<u16>, &'static str> {
    match code {
        1005 => Ok(None),
        1006 => Err("it ended without a close"),
        code => Ok(Some(code)),
    }
}

#[cfg(test)]
mod tests {
    use std::net::{IpAddr, Ipv4Addr};

    use lunarlight_secret::{Secret, SecretText};

    use super::*;

    const HELD: &str = "it is held to addresses, and this host looks names up itself";

    #[test]
    fn a_dial_held_to_addresses_is_refused_and_a_free_one_is_not() {
        let free = Dial::tls("smtp.example", 465).unwrap();
        assert_eq!(undialable(&free), None);
        for addresses in [Vec::new(), vec![IpAddr::V4(Ipv4Addr::LOCALHOST)]] {
            let mut held = free.clone();
            held.addresses = Some(addresses);
            assert_eq!(undialable(&held), Some(HELD));
        }
    }

    #[test]
    fn a_plain_dial_opens_able_to_turn_to_tls() {
        assert_eq!(transport(&Dial::tls("smtp.example", 465).unwrap()), "on");
        assert_eq!(
            transport(&Dial::plain("smtp.example", 587).unwrap()),
            "starttls"
        );
        let cleartext = Dial::plain("localhost", 25).unwrap().cleartext_allowed();
        assert_eq!(transport(&cleartext), "starttls");
    }

    fn asking(url: impl Into<SecretText>) -> Result<String, String> {
        asked(&Handshake::new(url)).map(|web| web.as_str().to_owned())
    }

    #[test]
    fn a_socket_s_url_is_asked_for_as_the_web_url_it_shares_a_host_with() {
        for (url, web) in [
            (
                "wss://gateway.example/?v=10",
                "https://gateway.example/?v=10",
            ),
            ("WSS://gateway.example", "https://gateway.example"),
            ("ws://localhost:8080/live", "http://localhost:8080/live"),
            ("Ws://[::1]:80/#part", "http://[::1]:80/#part"),
            (
                "wss://gateway.example/at@sign?user=a@b",
                "https://gateway.example/at@sign?user=a@b",
            ),
        ] {
            assert_eq!(asking(url).as_deref(), Ok(web), "{url}");
        }
        let ticket =
            SecretText::plain("wss://push.example/?ticket=").then_secret(Secret::new("t-1"));
        assert_eq!(
            asking(ticket).as_deref(),
            Ok("https://push.example/?ticket=t-1")
        );
    }

    #[test]
    fn a_url_that_is_no_socket_s_or_names_a_user_is_refused() {
        let no_socket = "it is no ws: or wss: URL";
        let user = "it names a user, and a credential goes in a header";
        for (url, why) in [
            ("https://gateway.example/", no_socket),
            ("wss:gateway.example", no_socket),
            ("wss", no_socket),
            ("", no_socket),
            ("wsss://gateway.example/", no_socket),
            ("wss://user:pass@gateway.example/", user),
            ("ws://user@gateway.example", user),
            // What `fetch` reads as a URL of `gateway.example`, and the
            // policy and every other adapter refuse, is refused here too.
            ("wss://gateway.example\\@elsewhere.example/", user),
            ("wss:///gateway.example/", "its host cannot be read"),
            ("wss://gateway.example:/", "its port cannot be read"),
            (
                "wss://gateway.example/a b",
                "its path or query cannot be sent as it is written",
            ),
        ] {
            assert_eq!(asking(url), Err(why.to_owned()), "{url}");
        }
    }

    #[test]
    fn a_secret_is_not_asked_for_over_a_socket_that_is_not_secured() {
        let token = || SecretText::plain("Bot ").then_secret(Secret::new("t-1"));
        let signed = Handshake::new("ws://gateway.example/").header("authorization", token());
        assert_eq!(
            asked(&signed).map(|_| ()),
            Err("it is not secured, so no secret is sent in its handshake".to_owned())
        );
        let allowed = signed.cleartext_allowed();
        assert_eq!(
            asked(&allowed).map(|web| web.as_str().to_owned()),
            Ok("http://gateway.example/".to_owned())
        );
        let secured = Handshake::new("wss://gateway.example/").header("authorization", token());
        assert!(asked(&secured).is_ok());
    }

    #[test]
    fn a_handshake_held_to_addresses_or_unsendable_is_refused_first() {
        let mut held = Handshake::new("https://not.a.socket/").header("host", "elsewhere");
        held.addresses = Some(vec![IpAddr::V4(Ipv4Addr::LOCALHOST)]);
        assert_eq!(asked(&held).map(|_| ()), Err(HELD.to_owned()));
        let unsendable = Handshake::new("https://not.a.socket/").header("host", "elsewhere");
        assert_eq!(
            asked(&unsendable).map(|_| ()),
            Err("the header host is the handshake's own".to_owned())
        );
    }

    #[test]
    fn only_101_opens_a_socket_and_a_redirect_is_said_to_be_one() {
        assert_eq!(unanswered(101), None);
        for status in [300, 301, 308, 399] {
            assert_eq!(
                unanswered(status),
                Some(format!(
                    "it answered the handshake with {status}, a redirect, which is not followed"
                ))
            );
        }
        for status in [100, 200, 299, 400, 426, 500] {
            assert_eq!(
                unanswered(status),
                Some(format!("it answered the handshake with {status}"))
            );
        }
    }

    #[test]
    fn a_close_carries_its_code_none_or_says_it_was_no_close() {
        assert_eq!(ended(1000), Ok(Some(1000)));
        assert_eq!(ended(4200), Ok(Some(4200)));
        assert_eq!(ended(1009), Ok(Some(1009)));
        assert_eq!(ended(1005), Ok(None));
        assert_eq!(ended(1006), Err("it ended without a close"));
    }
}
