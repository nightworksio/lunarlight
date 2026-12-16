//! The shared vectors of `vectors/egress/`, run through this crate.
//!
//! They hold how a policy judges a connection before it is made: a stream's
//! dial, a WebSocket's handshake and a tunnel a proxy is asked for with
//! `CONNECT`, each held to the addresses its host was checked against or
//! refused, and why; how a proxy's URL is reached, and whether who asks
//! is told it; and the pins a list writes.
//!
//! # The shapes
//!
//! A policy is `{ "outward", "hosts", "special_use", "own" }`: `outward` is
//! `only`, `names_unchecked` or `internal_allowed`; `hosts` is the only
//! hosts a connection may lead to, or `null` for any; `special_use` is
//! `refused` or `looked_up`; and `own`, which may be left out for none, is
//! the host's own addresses, which nothing may lead to. `names` is what the resolver answers, each name with the
//! addresses it stands for, or with a text where it cannot be looked up; a
//! name it does not hold stands for nothing. `held` is the addresses a
//! connection is held to before the policy sees it, or `null`. A refusal is
//! `{ "error": <kind> }`: a dial's own `host` or `port`, or what the policy
//! refuses it for, `nameless`, `addressed`, `unresolved`, `nowhere`,
//! `internal`, `special_use`, `unlisted`, `cleartext` or `own`.
//!
//! - `dial/…`: `input` is `{ "host", "port", "tls", "held", "policy",
//!   "names" }`. `expect` is `{ "ok": { "host", "addresses" } }`: the host
//!   as the dial writes it, and the addresses the connection is held to, in
//!   the order the resolver gave them, or `null` where the policy holds it
//!   to none.
//! - `handshake/…`: `input` is `{ "url", "signed", "cleartext", "held",
//!   "policy", "names" }`, `signed` whether the handshake carries a secret
//!   header. `expect` is `{ "ok": { "url", "addresses" } }`: the URL as it
//!   is sent, and the addresses as a dial's.
//! - `tunnel/…`: `input` is `{ "head", "ports", "most", "policy", "names" }`:
//!   the bytes a proxy received, as text, the ports a tunnel may go to,
//!   and the most bytes of a head read, which may be left out for 8192.
//!   `expect` is `{ "ok": { "host", "port", "head", "addresses" } }`: the
//!   host and the port the tunnel goes to, the bytes of the head, and the
//!   addresses as a dial's; or `{ "ok": null }` where the head has not
//!   ended and more is to be read. A refusal also names the `status` it is
//!   answered with: `{ "error": <kind>, "status": <status> }`, the kind
//!   one of a dial's or `head`, `too_long`, `version`, `method`, `target`,
//!   `port`, `host`, `host_header`, `content` or `unlisted_port`.
//! - `proxy/…`: `input` is `{ "url", "proxy_basic" }`: a proxy's URL, which
//!   may carry a user and a password, and where the policy lets them be
//!   sent, `over_tls`, the standard, or `in_the_clear`. `expect` is
//!   `{ "ok": { "host", "port", "tls", "authorization" } }`: where the proxy
//!   is, whether it is reached over TLS, and the `Proxy-Authorization` value
//!   of HTTP Basic it is told, or `null` where the URL carries no user; or
//!   `{ "error": <fault> }`, the fault `unreadable`, `scheme`,
//!   `in_the_clear` or `user`. Whatever is answered, its `Debug` shows
//!   neither the password nor the value it is told.
//! - `pins/…`: `input` is `{ "list" }`, the text of a list of pins, one on
//!   each line. `expect` is `{ "ok": [<pin>] }`, each pin as 64 lower-case
//!   hexadecimal digits in the order the list writes them; or
//!   `{ "error": <kind>, "line": <line> }`, the kind `too_large`,
//!   `not_a_pin`, `duplicate`, `too_many` or `empty`, and the line it is
//!   on, counted from 1, for every kind but `too_large`, a refusal of the
//!   whole list. Whatever is refused, the refusal shows nothing of the
//!   list.

#[cfg(test)]
mod runner {
    use std::collections::BTreeMap;
    use std::net::IpAddr;

    use lunarlight_egress::{Egress, Hosts, Outward, Pin, Policy, Proxy, SpecialUse, Tunnels};
    use lunarlight_secret::{Secret, SecretText};
    use lunarlight_socket::{Dial, Handshake};
    use lunarlight_testkit::vectors::{Vector, error_on_line};
    use lunarlight_testkit::{FakeResolver, answered};
    use serde::Deserialize;
    use serde_json::{Value as Json, json};

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Judged {
        outward: String,
        hosts: Option<Vec<String>>,
        special_use: String,
        #[serde(default)]
        own: Vec<IpAddr>,
    }

    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Answer {
        Addresses(Vec<IpAddr>),
        Failing(String),
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Dialed {
        host: String,
        port: u16,
        tls: bool,
        held: Option<Vec<IpAddr>>,
        policy: Judged,
        names: BTreeMap<String, Answer>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Opened {
        url: String,
        signed: bool,
        cleartext: bool,
        held: Option<Vec<IpAddr>>,
        policy: Judged,
        names: BTreeMap<String, Answer>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Tunnelled {
        head: String,
        ports: Vec<u16>,
        #[serde(default)]
        most: Option<usize>,
        policy: Judged,
        names: BTreeMap<String, Answer>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Proxied {
        url: String,
        proxy_basic: String,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Listed {
        list: String,
    }

    fn policy(judged: Judged) -> Policy {
        let outward = Outward::named(&judged.outward)
            .unwrap_or_else(|| panic!("no policy lets {:?} out", judged.outward));
        let special_use = SpecialUse::named(&judged.special_use).unwrap_or_else(|| {
            panic!("no policy takes special-use names {:?}", judged.special_use)
        });
        Policy {
            outward,
            special_use,
            hosts: judged.hosts.map(|hosts| Hosts::new(hosts).unwrap()),
            own: judged.own,
            ..Policy::STANDARD
        }
    }

    fn resolver(names: BTreeMap<String, Answer>) -> FakeResolver {
        names.into_iter().fold(
            FakeResolver::default(),
            |resolver, (name, answer)| match answer {
                Answer::Addresses(addresses) => resolver.with(&name, addresses),
                Answer::Failing(why) => resolver.failing(&name, &why),
            },
        )
    }

    fn shown(addresses: Option<Vec<IpAddr>>) -> Json {
        addresses.map_or(Json::Null, |addresses| {
            addresses.iter().map(ToString::to_string).collect()
        })
    }

    fn dial(given: Json) -> Json {
        let given: Dialed = serde_json::from_value(given).unwrap();
        let made = if given.tls {
            Dial::tls(&given.host, given.port)
        } else {
            Dial::plain(&given.host, given.port)
        };
        let dial = match made {
            Ok(mut dial) => {
                dial.addresses = given.held;
                dial
            }
            Err(refused) => return json!({ "error": refused.kind() }),
        };
        let egress = Egress::new((), resolver(given.names), policy(given.policy));
        match answered(egress.dialing(dial)).unwrap() {
            Ok(dial) => {
                json!({ "ok": { "host": dial.host(), "addresses": shown(dial.addresses) } })
            }
            Err(why) => json!({ "error": why.kind() }),
        }
    }

    fn handshake(given: Json) -> Json {
        let given: Opened = serde_json::from_value(given).unwrap();
        let mut handshake = Handshake::new(given.url.as_str());
        if given.signed {
            let token = SecretText::secret(Secret::new("tok-4f9a"));
            handshake = handshake.header("authorization", token);
        }
        if given.cleartext {
            handshake = handshake.cleartext_allowed();
        }
        handshake.addresses = given.held;
        let egress = Egress::new((), resolver(given.names), policy(given.policy));
        match answered(egress.opening(handshake)).unwrap() {
            Ok(sent) => json!({ "ok": {
                "url": sent.url.expose().as_str(),
                "addresses": shown(sent.addresses),
            } }),
            Err(why) => json!({ "error": why.kind() }),
        }
    }

    fn tunnel(given: Json) -> Json {
        let given: Tunnelled = serde_json::from_value(given).unwrap();
        let mut tunnels = Tunnels::to(given.ports);
        if let Some(most) = given.most {
            tunnels = tunnels.within(most);
        }
        let egress = Egress::new((), resolver(given.names), policy(given.policy));
        let judged = match tunnels.read(given.head.as_bytes()) {
            Ok(None) => return json!({ "ok": null }),
            Ok(Some(tunnel)) => answered(egress.tunnelling(tunnel)).unwrap(),
            Err(refused) => Err(refused),
        };
        match judged {
            Ok(tunnel) => json!({ "ok": {
                "host": tunnel.dial().host(),
                "port": tunnel.dial().port(),
                "head": tunnel.head(),
                "addresses": shown(tunnel.dial().addresses.clone()),
            } }),
            Err(why) => json!({ "error": why.kind(), "status": why.status() }),
        }
    }

    fn proxy(given: Json) -> Json {
        let given: Proxied = serde_json::from_value(given).unwrap();
        let url = SecretText::secret(Secret::new(given.url.clone()));
        let policy = Policy {
            proxy: Proxy::At(url.clone()),
            ..Policy::STANDARD
        };
        let policy = match given.proxy_basic.as_str() {
            "over_tls" => policy,
            "in_the_clear" => policy.proxy_credentials_in_the_clear(),
            other => panic!("no policy sends a proxy's user {other:?}"),
        };
        let password = given
            .url
            .split_once("://")
            .and_then(|(_, rest)| rest.split_once('@'))
            .and_then(|(login, _)| login.split_once(':'))
            .map(|(_, password)| password.to_owned());
        let shown = format!("{policy:?}");
        let answer = policy.proxy_at(&url);
        let shown = format!("{shown} {answer:?}");
        if let Some(password) = password {
            assert!(!shown.contains(&password), "{shown} shows {password}");
        }
        match answer {
            Ok(at) => {
                let told = at.authorization().map(|told| told.expose().to_string());
                if let Some(told) = &told {
                    let value = told.trim_start_matches("Basic ");
                    assert!(!shown.contains(value), "{shown} shows who asks");
                }
                json!({ "ok": {
                    "host": at.host(),
                    "port": at.port(),
                    "tls": at.secured(),
                    "authorization": told,
                } })
            }
            Err(why) => json!({ "error": why.reason().name() }),
        }
    }

    fn pins(given: Json) -> Json {
        let given: Listed = serde_json::from_value(given).unwrap();
        match Pin::list(&given.list) {
            Ok(pins) => json!({ "ok": pins.iter().map(ToString::to_string).collect::<Vec<_>>() }),
            Err(refused) => {
                let shown = format!("{refused} {refused:?}");
                for line in given.list.lines().filter(|line| line.trim().len() > 1) {
                    assert!(!shown.contains(line.trim()), "{shown} shows {line}");
                }
                let whole = refused.kind() == "too_large";
                error_on_line(refused.kind(), (!whole).then(|| refused.line()))
            }
        }
    }

    fn answer_case(case: &str, input: Json) -> Json {
        match case.split_once('/') {
            Some(("dial", _)) => dial(input),
            Some(("handshake", _)) => handshake(input),
            Some(("tunnel", _)) => tunnel(input),
            Some(("proxy", _)) => proxy(input),
            Some(("pins", _)) => pins(input),
            _ => panic!("{case} is no kind of case egress answers"),
        }
    }

    #[test]
    fn every_vector_is_answered_as_it_expects() {
        lunarlight_testkit::vectors::answer_vectors(
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/egress"),
            "egress",
            |vector: Vector| {
                let answer = answer_case(&vector.case, vector.input);
                (vector.expect, answer)
            },
        )
        .unwrap();
    }
}
