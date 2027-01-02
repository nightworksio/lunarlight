//! `egress`'s address check: where a connection may be made, judged by a
//! policy before it is made, with the host's resolver asked through the
//! question loop.
//!
//! A policy is written as JSON:
//!
//! ```text
//! { "outward": "only", "hosts": ["api.example", "192.0.2.7"], "special_use": "refused",
//!   "one_label": ["db"], "own": ["203.0.113.9"] }
//! ```
//!
//! `outward` is where a connection may lead, by the [`name`](Outward::name)
//! of an [`Outward`], the one setting `Policy::outward` sets: `only` (a host
//! that stands for any internal address is refused), `names_unchecked`
//! (only what the host is written as is judged, for a host that looks names
//! up itself) or `internal_allowed` (anywhere, for a stack that calls its
//! own services); `hosts`
//! the only hosts a connection may lead to, left out for any and never null;
//! and `special_use`, by the [`name`](SpecialUse::name) of a
//! [`SpecialUse`], `refused` or `looked_up`, whether a special-use name
//! such as `printer.local` is refused unasked; `one_label` the hosts of one
//! label a connection may lead to wherever they are, each other one being
//! refused unasked; and `own` this host's own addresses, which no connection
//! leads back to however the rest is judged. Each may be left out for the
//! policy's default: `only`, any host, `refused`, none, none. A policy's timeouts, its connect, its idle and
//! any total, are not written: they hold a connection or a request that is
//! made, which the host makes, and the check judges only where it may be.
//!
//! A connection is judged as a dial, `{ "host", "port", "tls", "cleartext",
//! "held" }`, beside the secrets its protocol writes once it is open, or as a
//! WebSocket's handshake, `{ "url", "headers", "cleartext", "held" }`, whose
//! URL is a text and whose headers are `[name, text]` pairs, each text plain
//! or in pieces, a credential among them, such as the `?token=` of a URL, a
//! secret handle; `held` is the addresses it is held to already, left out
//! where it is held to none. What passed answers `{ "host" | "url",
//! "addresses" }`: the host or the URL as the connection is made to it, so
//! every client reads the same host in it, and the addresses it may be made
//! to and nothing else, or `null` where the policy holds it to none. A URL
//! is answered as it was handed in: plain where it holds no secret, and
//! otherwise in pieces, each secret by its place, so none crosses back as
//! text.
//!
//! Each secret a connection carries is held to the hosts it is bound to before
//! any name is looked up, so a host that makes the connection itself has
//! nothing of that left to ask. A dial that opens plain writes its secrets
//! once it is secured, unless `cleartext`, which may be left out for `false`,
//! says that it writes them before. A host that writes one before TLS starts
//! without saying so is not caught: refusing every plain dial would refuse
//! `STARTTLS` with it.
//!
//! Where a name is looked up, the host's resolver is asked:
//!
//! ```text
//! { "port": "resolver", "call": "addresses", "host": "api.example" }
//! ```
//!
//! and answers `{ "ok": ["192.0.2.7", "2001:db8::7"] }`, every address the
//! name stands for, none where it stands for nothing, or
//! `{ "error": "<kind>" }` where it could not be looked up. A refusal is a
//! [`Failure`] of the dial's own kind, `host` or `port`, or of what the
//! policy refuses it for: `nameless`, `addressed`, `unresolved`, `nowhere`,
//! `internal`, `special_use`, `one_label`, `unlisted`, `cleartext`, `own` or
//! `misdirected`, whose detail says which secret, as [`crate::secret`] writes
//! it.
//!
//! [`internal_ranges`] answers the ranges a policy refuses as internal, a
//! JSON list of them in CIDR notation, for a host to show or to write into
//! a firewall.

use std::net::IpAddr;
use std::sync::Arc;

use lunarlight_egress::{
    Egress as Judge, Hosts, NotAHost, OneLabel, Outward, Resolver, ResolverError, SpecialUse,
    outward::{self, InwardError},
};
use lunarlight_secret::{SecretText, Segment};
use lunarlight_socket::{Dial, Handshake};
use serde::{Deserialize, Deserializer, de};
use serde_json::{Value, json};

use crate::failure::{Failure, read, written};
use crate::given::never_null;
use crate::object::read_object;
use crate::secret::{Secret, Written, misdirected, text};
use crate::task::{Desk, Step, suspended};

/// A policy as a host writes one.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Given {
    #[serde(default = "standard", deserialize_with = "leading")]
    outward: Outward,
    #[serde(default, deserialize_with = "never_null")]
    hosts: Option<Vec<String>>,
    #[serde(default, deserialize_with = "taking")]
    special_use: SpecialUse,
    #[serde(default)]
    one_label: Vec<String>,
    #[serde(default)]
    own: Vec<IpAddr>,
}

/// The ranges a policy refuses as internal, in the order of their addresses
/// and none within a wider one, as a JSON list of texts in CIDR notation.
///
/// An address is judged by [`Egress::dialing`] and not by this list, as an
/// IPv6 address that carries an IPv4 one is judged by the IPv4 one.
#[must_use]
pub fn internal_ranges() -> String {
    let ranges = outward::internal_ranges();
    let ranges: Vec<String> = ranges.iter().map(ToString::to_string).collect();
    written(&ranges)
}

/// Where a connection leads where a policy does not say: where the
/// standard policy lets it.
fn standard() -> Outward {
    lunarlight_egress::Policy::STANDARD.outward
}

/// Where a connection may lead, read by the name the crate gives it, which
/// every language spells it with.
fn leading<'de, D: Deserializer<'de>>(given: D) -> Result<Outward, D::Error> {
    let name = String::deserialize(given)?;
    Outward::named(&name).ok_or_else(|| de::Error::custom("no policy lets a connection lead there"))
}

/// Whether a special-use name is refused or looked up, read by the name
/// the crate gives it, which every language spells it with. Left out, it is
/// the default, as the standard policy's is.
fn taking<'de, D: Deserializer<'de>>(given: D) -> Result<SpecialUse, D::Error> {
    let name = String::deserialize(given)?;
    SpecialUse::named(&name)
        .ok_or_else(|| de::Error::custom("no policy takes a special-use name so"))
}

/// A dial as a host writes one.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Dialed {
    host: String,
    port: u16,
    tls: bool,
    #[serde(default)]
    cleartext: bool,
    #[serde(default, deserialize_with = "never_null")]
    held: Option<Vec<IpAddr>>,
}

/// A WebSocket's handshake as a host writes one.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Opened {
    url: Written,
    #[serde(default)]
    headers: Vec<(String, Written)>,
    #[serde(default)]
    cleartext: bool,
    #[serde(default, deserialize_with = "never_null")]
    held: Option<Vec<IpAddr>>,
}

/// A policy, made once from what it says and asked of each connection.
#[derive(Debug, Clone)]
pub struct Egress(lunarlight_egress::Policy);

impl Egress {
    /// The policy `policy` writes, as JSON of the shape above.
    ///
    /// # Errors
    ///
    /// A [`Failure`] of kind `not_a_host` where an entry of `hosts` is no
    /// host, or one of `one_label` no host of one label, with where it
    /// stands (`place`, the first being 1), what is wrong with it (`reason`)
    /// and the byte it is at (`at`) in its detail and nothing of what it
    /// says; and of kind `request` where `policy` is not JSON of the shape
    /// above.
    pub fn new(policy: &str) -> Result<Self, Failure> {
        let given: Given = read_object(policy)?;
        let hosts = given.hosts.map(Hosts::new).transpose().map_err(misnamed)?;
        let one_label = OneLabel::new(given.one_label).map_err(misnamed)?;
        Ok(Self(lunarlight_egress::Policy {
            outward: given.outward,
            hosts,
            special_use: given.special_use,
            one_label,
            own: given.own,
            ..lunarlight_egress::Policy::STANDARD
        }))
    }

    /// The dial `dial` writes, as the policy lets it be made: `{ "host",
    /// "addresses" }`, its protocol writing each of `secrets` once it is open.
    /// A name is looked up by the host's resolver, which is asked as a
    /// question.
    ///
    /// It is done with a [`Failure`] of kind `host` or `port` where the dial
    /// is none a connection is made to, of the kind the policy refuses it
    /// for, `misdirected` among them where a secret is bound to other hosts,
    /// and of kind `request` where `dial` is not JSON of its shape or the
    /// resolver's answer cannot be read.
    #[must_use]
    pub fn dialing(&self, dial: &str, secrets: &[&Secret]) -> Step<String> {
        let given: Dialed = match read(dial) {
            Ok(given) => given,
            Err(failure) => return Step::Done(Err(failure)),
        };
        let made = if given.tls {
            Dial::tls(&given.host, given.port)
        } else {
            Dial::plain(&given.host, given.port)
        };
        let mut dial = match made {
            Ok(dial) => dial,
            Err(refused) => {
                return Step::Done(Err(Failure::new(refused.kind(), &refused).said_by(&refused)));
            }
        };
        dial.addresses = given.held;
        if given.cleartext {
            dial = dial.cleartext_allowed();
        }
        for secret in secrets {
            dial = dial.writing(secret.held());
        }
        let desk = Arc::new(Desk::default());
        let judge = Judge::new((), Asked(Arc::clone(&desk)), self.0.clone());
        suspended(desk, async move {
            // The host is told the kind, and words that name no address,
            // and no host but the one a secret would have gone to.
            let dial = judge.dialing(dial).await.map_err(|why| refused(&why))?;
            Ok(written(
                &json!({ "host": dial.host(), "addresses": shown(dial.addresses.as_deref()) }),
            ))
        })
    }

    /// The handshake `handshake` writes, as the policy lets it be sent,
    /// each secret of its URL and its headers the one at its place in
    /// `secrets`: `{ "url", "addresses" }`, the URL written as it was
    /// given, plain or in pieces with each secret by its place. A name is
    /// looked up as [`dialing`] looks one up.
    ///
    /// It is done with a [`Failure`] of the kind the policy refuses it for,
    /// `cleartext` among them where a socket that is not secured would send
    /// a secret in its handshake and `misdirected` where one is bound to
    /// other hosts, and of kind `request` where `handshake` is not JSON of
    /// its shape, names a secret it was not handed, or the resolver's answer
    /// cannot be read.
    ///
    /// [`dialing`]: Self::dialing
    #[must_use]
    pub fn opening(&self, handshake: &str, secrets: &[&Secret]) -> Step<String> {
        let handshake = match opened(handshake, secrets) {
            Ok(handshake) => handshake,
            Err(failure) => return Step::Done(Err(failure)),
        };
        let handed: Vec<Secret> = secrets.iter().map(|&secret| secret.clone()).collect();
        let desk = Arc::new(Desk::default());
        let judge = Judge::new((), Asked(Arc::clone(&desk)), self.0.clone());
        suspended(desk, async move {
            let sent = judge
                .opening(handshake)
                .await
                .map_err(|why| refused(&why))?;
            Ok(written(&json!({
                "url": pieces(&sent.url, &handed),
                "addresses": shown(sent.addresses.as_deref()),
            })))
        })
    }
}

/// Why the policy lets no connection be made, as a host is told it.
fn refused(why: &InwardError) -> Failure {
    match why {
        InwardError::Misdirected(refusal) => misdirected(refusal),
        _ => Failure::new(why.kind(), why).said_by(why),
    }
}

/// An entry of a list of hosts that is refused, as a host is told it: where
/// it stands, what is wrong with it and the byte it is at.
fn misnamed(refused: NotAHost) -> Failure {
    Failure::new(refused.kind(), refused)
        .said_by(&refused)
        .with("place", refused.place())
        .with("reason", refused.reason().name())
        .with("at", refused.at())
}

/// The handshake `handshake` writes, each secret of its URL and its headers
/// taken from `secrets`.
///
/// # Errors
///
/// A [`Failure`] of kind `request` where it is not JSON of its shape, or
/// its URL or a header names a secret it was not handed.
fn opened(handshake: &str, secrets: &[&Secret]) -> Result<Handshake, Failure> {
    let given: Opened = read(handshake)?;
    let mut handshake = Handshake::new(text(given.url, secrets)?);
    for (name, value) in given.headers {
        handshake = handshake.header(&name, text(value, secrets)?);
    }
    if given.cleartext {
        handshake = handshake.cleartext_allowed();
    }
    handshake.addresses = given.held;
    Ok(handshake)
}

/// `text` as a request writes a text: plain where it holds no secret, and
/// otherwise its pieces, each secret by its place among `handed`. A secret
/// none of them is, which no handshake holds, is written as its redaction.
fn pieces(text: &SecretText, handed: &[Secret]) -> Value {
    if !text.holds_secret() {
        return Value::String(text.expose().as_str().to_owned());
    }
    let pieces = text.segments().iter().map(|segment| match segment {
        Segment::Plain(plain) => json!({ "plain": plain }),
        Segment::Secret(held) => handed
            .iter()
            .position(|secret| secret.text().is_ok_and(|own| &own == held))
            .map_or_else(
                || json!({ "plain": held.redacted() }),
                |place| json!({ "secret": place }),
            ),
    });
    Value::Array(pieces.collect())
}

/// `addresses` as JSON: each as it is written, or `null` where there are
/// none to hold to.
fn shown(addresses: Option<&[IpAddr]>) -> Value {
    addresses.map_or(Value::Null, |addresses| {
        addresses.iter().map(ToString::to_string).collect()
    })
}

/// The host's resolver, asked through the question loop.
struct Asked(Arc<Desk>);

impl Resolver for Asked {
    fn addresses(
        &self,
        host: &str,
    ) -> impl Future<Output = Result<Vec<IpAddr>, ResolverError>> + Send {
        let question = json!({ "port": "resolver", "call": "addresses", "host": host });
        let asking = self
            .0
            .call::<Vec<IpAddr>>(&question, "a resolver answers a list of addresses");
        async move {
            asking.await.map_err(|declined| {
                declined.either(
                    || ResolverError::new("the resolver's answer cannot be read"),
                    |kind| ResolverError::new(format_args!("the host's resolver answered {kind}")),
                )
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{asked, done};

    /// What `step` comes to where the resolver answers each name with
    /// `answer`.
    fn looked_up(mut step: Step<String>, answer: &str) -> Result<Value, Failure> {
        loop {
            match step {
                Step::Done(done) => {
                    return done.map(|text| serde_json::from_str(&text).unwrap());
                }
                Step::Asks(task) => {
                    let question: Value = serde_json::from_str(task.question()).unwrap();
                    assert_eq!(question["port"], "resolver");
                    assert_eq!(question["call"], "addresses");
                    step = task.answer(answer);
                }
            }
        }
    }

    fn policy(given: &Value) -> Egress {
        Egress::new(&given.to_string()).unwrap()
    }

    #[test]
    fn a_dial_is_held_to_the_addresses_its_name_stands_for() {
        let standard = policy(&json!({}));
        let dial = json!({ "host": "api.out-there", "port": 443, "tls": true });
        let task = asked(standard.dialing(&dial.to_string(), &[]));
        assert_eq!(
            task.question(),
            r#"{"call":"addresses","host":"api.out-there","port":"resolver"}"#
        );
        let resolved = task.answer(r#"{ "ok": ["192.88.99.10", "2000::7"] }"#);
        let addresses = looked_up(resolved, "").map(|answer| answer["addresses"].clone());
        assert_eq!(addresses, Ok(json!(["192.88.99.10", "2000::7"])));
        let dialed = |answer: &str| looked_up(standard.dialing(&dial.to_string(), &[]), answer);
        assert_eq!(
            dialed(r#"{ "ok": ["10.0.0.7"] }"#).unwrap_err().kind,
            "internal"
        );
        assert_eq!(dialed(r#"{ "ok": [] }"#).unwrap_err().kind, "nowhere");
        let failed = dialed(r#"{ "error": "servfail" }"#).unwrap_err();
        assert_eq!(failed.kind, "unresolved");
        assert!(
            failed
                .message
                .ends_with("the host's resolver answered servfail"),
            "{failed}"
        );
        let unread = dialed(r#"{ "ok": ["here"] }"#);
        assert_eq!(
            unread.unwrap_err().message,
            "the answer cannot be read: a resolver answers a list of addresses"
        );
    }

    #[test]
    fn a_dial_the_policy_need_not_look_up_asks_nothing() {
        let internal = json!({ "host": "10.0.0.7", "port": 25, "tls": false });
        let refused = done(policy(&json!({})).dialing(&internal.to_string(), &[])).unwrap_err();
        assert_eq!(refused.kind, "internal");
        let anywhere = policy(&json!({ "outward": "internal_allowed" }));
        assert_eq!(
            done(anywhere.dialing(&internal.to_string(), &[])),
            Ok(r#"{"addresses":null,"host":"10.0.0.7"}"#.to_owned())
        );
        let unchecked = policy(&json!({ "outward": "names_unchecked" }));
        let named = json!({ "host": "api.out-there", "port": 25, "tls": false });
        assert!(done(unchecked.dialing(&named.to_string(), &[])).is_ok());
        let special = json!({ "host": "printer.local", "port": 631, "tls": false });
        let refused = done(policy(&json!({})).dialing(&special.to_string(), &[])).unwrap_err();
        assert_eq!(refused.kind, "special_use");
        let looked = policy(&json!({ "special_use": "looked_up" }));
        let asks = looked.dialing(&special.to_string(), &[]);
        assert!(matches!(asks, Step::Asks(_)));
        let near = json!({ "host": "db", "port": 5432, "tls": false });
        let refused = done(policy(&json!({})).dialing(&near.to_string(), &[])).unwrap_err();
        assert_eq!(refused.kind, "one_label");
        let labelled = policy(&json!({ "one_label": ["db"] }));
        let dialed = looked_up(
            labelled.dialing(&near.to_string(), &[]),
            r#"{ "ok": ["10.0.0.7"] }"#,
        );
        assert_eq!(dialed.unwrap()["addresses"], json!(["10.0.0.7"]));
        let own = policy(&json!({ "outward": "internal_allowed", "own": ["10.0.0.7"] }));
        let refused = done(own.dialing(&internal.to_string(), &[])).unwrap_err();
        assert_eq!(refused.kind, "own");
        let listed = policy(&json!({ "hosts": ["api.example"] }));
        let refused = done(listed.dialing(&named.to_string(), &[])).unwrap_err();
        assert_eq!(refused.kind, "unlisted");
        let port = json!({ "host": "api.example", "port": 0, "tls": false });
        let refused = done(listed.dialing(&port.to_string(), &[])).unwrap_err();
        assert_eq!(refused.kind, "port");
        let host = json!({ "host": "a b", "port": 1, "tls": true });
        let refused = done(listed.dialing(&host.to_string(), &[])).unwrap_err();
        assert_eq!(refused.kind, "host");
        assert_eq!(done(listed.dialing("{}", &[])).unwrap_err().kind, "request");
    }

    #[test]
    fn a_handshake_that_would_send_a_secret_in_the_clear_is_refused() {
        let token = Secret::new(b"tok-4f9a", None);
        let anywhere = policy(&json!({ "outward": "internal_allowed" }));
        let signed = |url: &str, cleartext: bool| {
            let handshake = json!({
                "url": url,
                "headers": [["authorization", [{ "plain": "Bearer " }, { "secret": 0 }]]],
                "cleartext": cleartext,
            });
            done(anywhere.opening(&handshake.to_string(), &[&token]))
        };
        let refused = signed("ws://10.0.0.1/", false).unwrap_err();
        assert_eq!(refused.kind, "cleartext");
        assert_eq!(
            signed("ws://10.0.0.1/", true),
            Ok(r#"{"addresses":null,"url":"ws://10.0.0.1/"}"#.to_owned())
        );
        assert_eq!(
            signed("wss://10.0.0.1/", false),
            Ok(r#"{"addresses":null,"url":"wss://10.0.0.1/"}"#.to_owned())
        );
        let unhanded = json!({ "url": "wss://a.example/", "headers": [["x", [{ "secret": 0 }]]] });
        let refused = done(anywhere.opening(&unhanded.to_string(), &[])).unwrap_err();
        assert_eq!(refused.kind, "request");
        let user = json!({ "url": "wss://someone@a.example/" });
        let refused = done(anywhere.opening(&user.to_string(), &[])).unwrap_err();
        assert_eq!(refused.kind, "addressed");
        let keyed = json!({ "url": [{ "plain": "wss://10.0.0.1/?token=" }, { "secret": 1 }] });
        let other = Secret::new(b"other", None);
        let answer = done(anywhere.opening(&keyed.to_string(), &[&other, &token])).unwrap();
        assert_eq!(
            serde_json::from_str::<Value>(&answer).unwrap(),
            json!({ "addresses": null, "url": [{ "plain": "wss://10.0.0.1/?token=" }, { "secret": 1 }] })
        );
        let stray =
            SecretText::plain("wss://a/?t=").and_secret(lunarlight_secret::Secret::named("T", "x"));
        assert_eq!(
            pieces(&stray, &[other]),
            json!([{ "plain": "wss://a/?t=" }, { "plain": "[REDACTED:T]" }])
        );
        let refused = done(anywhere.opening(&keyed.to_string(), &[])).unwrap_err();
        assert_eq!(refused.kind, "request");
        let looked = json!({ "url": "wss://api.out-there/chat" });
        let standard = policy(&json!({}));
        let answer = looked_up(
            standard.opening(&looked.to_string(), &[]),
            r#"{ "ok": ["192.88.99.10"] }"#,
        );
        assert_eq!(
            answer,
            Ok(json!({ "url": "wss://api.out-there/chat", "addresses": ["192.88.99.10"] }))
        );
    }

    #[test]
    fn a_secret_bound_elsewhere_is_refused_and_named_before_a_name_is_looked_up() {
        let standard = policy(&json!({}));
        let token = |hosts: &[&str]| {
            let token = Secret::new(b"tok-4f9a", Some("GATEWAY_TOKEN"));
            token.bound_to(hosts, false).unwrap()
        };
        let here = json!({ "host": "api.out-there", "port": 465, "tls": true }).to_string();
        let handshake = json!({
            "url": "wss://api.out-there/",
            "headers": [["authorization", [{ "secret": 0 }]]],
        })
        .to_string();
        let listed = token(&["api.out-there"]);
        assert!(matches!(standard.dialing(&here, &[&listed]), Step::Asks(_)));
        assert!(matches!(
            standard.opening(&handshake, &[&listed]),
            Step::Asks(_)
        ));
        let other = token(&["cdn.out-there"]);
        for step in [
            standard.dialing(&here, &[&listed, &other]),
            standard.opening(&handshake, &[&other]),
        ] {
            let refused = done(step).unwrap_err();
            assert_eq!(refused.kind, "misdirected");
            assert_eq!(
                Value::Object(refused.detail.clone()),
                json!({ "reason": "unlisted", "secret": "GATEWAY_TOKEN", "host": "api.out-there" })
            );
            assert!(!format!("{refused:?}").contains("tok-4f9a"), "{refused:?}");
        }
        let plain = |cleartext: bool| json!({ "host": "api.out-there", "port": 25, "tls": false, "cleartext": cleartext });
        let later = standard.dialing(&plain(false).to_string(), &[&listed]);
        assert!(matches!(later, Step::Asks(_)));
        let refused = done(standard.dialing(&plain(true).to_string(), &[&listed])).unwrap_err();
        assert_eq!(refused.detail["reason"], "plain");
    }

    #[test]
    fn the_ranges_refused_are_the_crate_s_in_its_order() {
        let ranges: Vec<String> = serde_json::from_str(&internal_ranges()).unwrap();
        let crates = outward::internal_ranges();
        assert_eq!(
            ranges,
            crates.iter().map(ToString::to_string).collect::<Vec<_>>()
        );
        assert!(ranges.contains(&"10.0.0.0/8".to_owned()), "{ranges:?}");
    }

    #[test]
    fn a_policy_leads_where_the_name_of_an_outward_says() {
        for outward in Outward::ALL {
            let given = json!({ "outward": outward.name() }).to_string();
            assert_eq!(Egress::new(&given).unwrap().0.outward, outward);
        }
        assert_eq!(Egress::new("{}").unwrap().0.outward, Outward::Only);
    }

    #[test]
    fn a_policy_takes_a_special_use_name_as_the_name_of_a_special_use_says() {
        for special_use in SpecialUse::ALL {
            let given = json!({ "special_use": special_use.name() }).to_string();
            assert_eq!(Egress::new(&given).unwrap().0.special_use, special_use);
        }
        assert_eq!(
            Egress::new("{}").unwrap().0.special_use,
            lunarlight_egress::Policy::STANDARD.special_use
        );
    }

    #[test]
    fn a_host_list_entry_that_is_no_host_says_where_and_not_what() {
        let refused = Egress::new(r#"{ "hosts": ["api.example", "127.1"] }"#).unwrap_err();
        assert_eq!(refused.kind, "not_a_host");
        assert_eq!(refused.detail["place"], 2);
        assert_eq!(refused.detail["reason"], "address");
        assert_eq!(refused.detail["at"], 0);
        assert!(!refused.message.contains("127.1"), "{refused}");
        let refused = Egress::new(r#"{ "one_label": ["db", "api.example"] }"#).unwrap_err();
        assert_eq!(refused.kind, "not_a_host");
        assert_eq!(refused.detail["place"], 2);
        assert_eq!(refused.detail["reason"], "labels");
        assert_eq!(refused.detail["at"], 3);
        for wrong in [
            r#"{ "outward": "out" }"#,
            r#"{ "special_use": "maybe" }"#,
            "[]",
        ] {
            assert_eq!(Egress::new(wrong).unwrap_err().kind, "request", "{wrong}");
        }
    }
}
