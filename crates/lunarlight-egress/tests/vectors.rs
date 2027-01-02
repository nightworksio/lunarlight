//! The shared vectors of `vectors/egress/`, run through this crate.
//!
//! They hold how a policy judges a connection before it is made: a stream's
//! dial, a WebSocket's handshake and a tunnel a proxy is asked for with
//! `CONNECT`, each held to the addresses its host was checked against or
//! refused, and why; how long a request's connection is given to open once
//! its name was looked up; when a request and all it is led to are given up
//! on; which cookies each request carries through a client that keeps them;
//! where a request that carries a secret bound to hosts is sent and led; how
//! a proxy's URL is reached, and whether who asks is told it; the pins a list
//! writes; and the ranges refused as internal.
//!
//! # The shapes
//!
//! A policy is `{ "outward", "hosts", "special_use", "one_label", "own" }`:
//! `outward` is `only`, `names_unchecked` or `internal_allowed`; `hosts` is
//! the only hosts a connection may lead to, or `null` for any; `special_use`
//! is `refused` or `looked_up`; `one_label`, which may be left out for none,
//! is the hosts of one label it may lead to wherever they are; and `own`,
//! which may be left out for none, is the host's own addresses, which
//! nothing may lead to. `names` is what the resolver answers, each name with
//! the addresses it stands for, or with a text where it cannot be looked up; a
//! name it does not hold stands for nothing. `held` is the addresses a
//! connection is held to before the policy sees it, or `null`. A refusal is
//! `{ "error": <kind> }`: a dial's own `host` or `port`, or what the policy
//! refuses it for, `nameless`, `addressed`, `unresolved`, `nowhere`,
//! `internal`, `special_use`, `one_label`, `unlisted`, `cleartext`, `own` or
//! `misdirected`. The last also says why, `{ "error": "misdirected",
//! "reason": <reason> }`, `hostless`, `unlisted` or `plain`: a secret would
//! go where its binding does not let it, and the refusal names the secret by
//! the name the case gives it. It is refused before any name is looked up.
//!
//! `bound`, which may be left out, is what the secret a connection carries is
//! bound to, `{ "name", "hosts", "plain" }`: its name, its hosts, and whether
//! it may go over plain `http`.
//!
//! - `dial/…`: `input` is `{ "host", "port", "tls", "held", "policy",
//!   "names", "bound", "cleartext" }`: with `bound`, the dial writes such a
//!   secret once it is open, before it is secured where `cleartext` says so,
//!   which may be left out for `false`. `expect` is `{ "ok": { "host",
//!   "addresses" } }`: the host as the dial writes it, and the addresses the connection is held to, in
//!   the order the resolver gave them, or `null` where the policy holds it
//!   to none.
//! - `handshake/…`: `input` is `{ "url", "signed", "cleartext", "held",
//!   "policy", "names", "bound" }`, `signed` whether the handshake carries a
//!   secret header, bound as `bound` says. `expect` is `{ "ok": { "url", "addresses" } }`: the URL as it
//!   is sent, and the addresses as a dial's.
//! - `tunnel/…`: `input` is `{ "head", "ports", "most", "logins",
//!   "host_optional", "policy", "names" }`: the bytes a proxy received, as text, the ports a tunnel may
//!   go to, the most bytes of a head read, which may be left out for 8192,
//!   the logins that are let in, each `{ "user", "password" }`, which may
//!   be left out where nobody is asked who they are, and whether a request
//!   of HTTP/1.1 may have no `Host`, which may be left out for `false`.
//!   `expect` is `{ "ok": { "host", "port", "head", "addresses" } }`: the
//!   host and the port the tunnel goes to, the bytes of the head, and the
//!   addresses as a dial's; or `{ "ok": null }` where the head has not
//!   ended and more is to be read. A refusal also names the `status` it is
//!   answered with: `{ "error": <kind>, "status": <status> }`, the kind
//!   one of a dial's or `head`, `too_long`, `version`, `method`, `login`,
//!   `target`, `port`, `host`, `host_header`, `content` or `unlisted_port`.
//!   One refused for its `login` had no name looked up. A tunnel opened for
//!   a login holds no `Proxy-Authorization`.
//! - `request/…`: `input` is `{ "url", "connect", "lookup", "policy",
//!   "names" }`: a `GET` of `url`, sent through a policy whose `connect`
//!   is the standard 10000 ms; `connect` the time in milliseconds its
//!   caller gives its connection to open, or `null` for none of its own;
//!   and `lookup` the milliseconds each name takes to be looked up, which
//!   may be left out for 0. `expect` is `{ "ok": { "url", "addresses",
//!   "connect" } }`: the URL, the addresses and the milliseconds the
//!   request is handed on with, what the lookup left of the policy's
//!   `connect` or the caller's where that is shorter. A request held to
//!   no address is handed on with the caller's alone, or `null` where it
//!   gave none, since its client looks its name up. A request with no
//!   time left is not sent, and is `{ "error": "unconnected" }`; one the
//!   policy refuses is `{ "error": "refused" }`.
//! - `deadline/…`: `input` is `{ "url", "deadline", "redirects", "lookup",
//!   "answers", "names" }`: a `GET` of `url` sent through the standard
//!   policy with a `deadline` in milliseconds, or `null` for none, following
//!   at most `redirects`; `lookup` the milliseconds each lookup takes, held
//!   to the standard `connect` each time; and `answers` what the client
//!   answers in turn, `{ "after", "location" }`: the milliseconds until the
//!   answer is read to its end, and where it redirects to, or `null` for a
//!   `200`. `expect` is `{ "ok": { "status", "sent" } }`, the status of the
//!   answer and how many requests left; or `{ "error": "timed_out", "sent" }`
//!   where the deadline passed first.
//! - `cookies/…`: `input` is `{ "scope", "suffixes", "redirects",
//!   "requests", "answers", "names" }`: each of `requests`, `{ "url",
//!   "cookie" }`, a `GET` with the `Cookie` header its caller gave it or
//!   `null` for none, sent in turn through one client that keeps cookies by
//!   `scope`, `origin` or `host`, told the public `suffixes`, under the
//!   standard policy following at most `redirects`; and `answers` what the
//!   client answers in turn, `{ "set", "location" }`: each `Set-Cookie`, and
//!   where it redirects to or `null` for a `200`. `expect` is `{ "ok": {
//!   "sent", "held" } }`: each request that left, `{ "url", "cookie" }`, with
//!   the one `Cookie` header it carried or `null`, and how many cookies are
//!   held at the end.
//! - `bound/…`: `input` is `{ "url", "value", "name", "hosts", "plain",
//!   "in", "redirects", "moved", "names" }`: a `GET` of `url` carrying a
//!   secret of that `value` and `name`, bound to `hosts`, or to nothing
//!   where they are `null`, by a binding that takes plain `http` where
//!   `plain` is set; held `in` the request as its `bearer` token or in its
//!   `query`, after `?key=`; sent through the standard policy following
//!   at most `redirects` of them, to a client that checks nothing and
//!   answers with a redirect to each URL of `moved` in turn and then with
//!   `200`. `expect` is `{ "ok": { "sent", "asked", "status", "refused",
//!   "printed" } }`: `sent` is each request that left, `{ "url",
//!   "carried" }`, its URL and whether the value was in it or in a header
//!   of it; `asked` is each name the resolver was asked for, in order,
//!   which a host the secret may not go to is never among; `status` is the status of the answer, or `null` where there
//!   is none; `refused` is `null`, or `{ "kind", "secret", "host" }` where
//!   the request or a redirect of it was refused for the secret, as
//!   `HttpError::misdirected` tells it, the kind `hostless`, `unlisted` or
//!   `plain`; and `printed` is whether the value stands in any rendering
//!   of the answer, which it never does.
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
//! - `ranges/…`: `input` is `{}`. `expect` is `{ "ok": [<range>] }`: the
//!   ranges whose addresses are refused as internal, each in CIDR
//!   notation, IPv4's first and in the order of their addresses, with none
//!   that a wider one holds.

#[cfg(test)]
mod runner {
    use std::collections::{BTreeMap, VecDeque};
    use std::fmt::Write as _;
    use std::future::ready;
    use std::net::IpAddr;
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::Duration;

    use lunarlight_clock::Timer as _;
    use lunarlight_egress::outward::{InwardError, internal_ranges};
    use lunarlight_egress::{
        Admits, Egress, Hosts, Login, OneLabel, Outward, Pin, Policy, Proxy, SpecialUse, Timeout,
        Tunnels,
    };
    use lunarlight_http::{
        Credential, Headers, Http, HttpError, Jar, Method, Request, Response, Scope,
    };
    use lunarlight_secret::{Bound, Secret, SecretText};
    use lunarlight_socket::{Dial, Handshake};
    use lunarlight_testkit::vectors::{Vector, error_on_line};
    use lunarlight_testkit::{FakeResolver, StoppedClock, StoppedTimer, answered};
    use serde::Deserialize;
    use serde_json::{Value as Json, json};

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Judged {
        outward: String,
        hosts: Option<Vec<String>>,
        special_use: String,
        #[serde(default)]
        one_label: Vec<String>,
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
        #[serde(default)]
        bound: Option<Binding>,
        #[serde(default)]
        cleartext: bool,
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
        #[serde(default)]
        bound: Option<Binding>,
    }

    /// What the secret a connection carries is bound to.
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Binding {
        name: String,
        hosts: Vec<String>,
        plain: bool,
    }

    /// A login a proxy lets in.
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Known {
        user: String,
        password: String,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Tunnelled {
        head: String,
        ports: Vec<u16>,
        #[serde(default)]
        most: Option<usize>,
        #[serde(default)]
        logins: Option<Vec<Known>>,
        #[serde(default)]
        host_optional: bool,
        policy: Judged,
        names: BTreeMap<String, Answer>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Sent {
        url: String,
        connect: Option<u64>,
        #[serde(default)]
        lookup: u64,
        policy: Judged,
        names: BTreeMap<String, Answer>,
    }

    /// A client that keeps each request it is handed and answers it.
    #[derive(Default)]
    struct Kept(Mutex<Vec<Request>>);

    impl Http for Kept {
        fn send(
            &self,
            request: Request,
        ) -> impl Future<Output = Result<Response, HttpError>> + Send {
            self.0.lock().unwrap().push(request);
            ready(Ok(Response::new(200, Headers::new(), "")))
        }
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Carrying {
        url: String,
        value: String,
        name: String,
        hosts: Option<Vec<String>>,
        plain: bool,
        #[serde(rename = "in")]
        place: String,
        redirects: u8,
        moved: Vec<String>,
        names: BTreeMap<String, Answer>,
    }

    /// A client that keeps each request it is handed, checks none, and
    /// answers with a redirect to each URL it was given in turn and then
    /// with `200`.
    struct Led {
        sent: Mutex<Vec<Request>>,
        moved: Mutex<VecDeque<String>>,
    }

    impl Http for Led {
        fn send(
            &self,
            request: Request,
        ) -> impl Future<Output = Result<Response, HttpError>> + Send {
            self.sent.lock().unwrap().push(request);
            let location = self.moved.lock().unwrap().pop_front();
            ready(Ok(led_to(location.as_deref())))
        }
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Timed {
        url: String,
        deadline: Option<u64>,
        redirects: u8,
        lookup: u64,
        answers: VecDeque<Late>,
        names: BTreeMap<String, Answer>,
    }

    /// An answer read to its end some milliseconds after it was asked for.
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Late {
        after: u64,
        location: Option<String>,
    }

    /// A client that gives each answer in turn once its time has passed, and
    /// counts the requests it was handed.
    struct Slow {
        timer: StoppedTimer,
        answers: Mutex<VecDeque<Late>>,
        sent: AtomicUsize,
    }

    impl Http for Slow {
        async fn send(&self, _: Request) -> Result<Response, HttpError> {
            self.sent.fetch_add(1, Ordering::SeqCst);
            let late = self.answers.lock().unwrap().pop_front().unwrap();
            self.timer.sleep(Duration::from_millis(late.after)).await;
            Ok(led_to(late.location.as_deref()))
        }
    }

    /// A redirect to `location`, or a `200` where there is none.
    fn led_to(location: Option<&str>) -> Response {
        match location {
            Some(location) => Response::new(302, Headers::received([("Location", location)]), ""),
            None => Response::new(200, Headers::new(), ""),
        }
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Browsed {
        scope: String,
        suffixes: Vec<String>,
        redirects: u8,
        requests: Vec<Asked>,
        answers: VecDeque<Setting>,
        names: BTreeMap<String, Answer>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Asked {
        url: String,
        cookie: Option<String>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Setting {
        set: Vec<String>,
        location: Option<String>,
    }

    /// A client that keeps each request it is handed, and gives each answer
    /// in turn.
    struct Site {
        sent: Mutex<Vec<Request>>,
        answers: Mutex<VecDeque<Setting>>,
    }

    impl Http for Site {
        fn send(
            &self,
            request: Request,
        ) -> impl Future<Output = Result<Response, HttpError>> + Send {
            self.sent.lock().unwrap().push(request);
            let given = self.answers.lock().unwrap().pop_front().unwrap();
            let status = given.location.as_ref().map_or(200, |_| 302);
            let location = given.location.iter().map(|to| ("Location", to.as_str()));
            let set = given.set.iter().map(|set| ("Set-Cookie", set.as_str()));
            let headers = Headers::received(location.chain(set));
            ready(Ok(Response::new(status, headers, "")))
        }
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

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Nothing {}

    fn policy(judged: Judged) -> Policy {
        let outward = Outward::named(&judged.outward)
            .unwrap_or_else(|| panic!("no policy lets {:?} out", judged.outward));
        let special_use = SpecialUse::named(&judged.special_use).unwrap_or_else(|| {
            panic!("no policy takes special-use names {:?}", judged.special_use)
        });
        Policy {
            outward,
            special_use,
            one_label: OneLabel::new(judged.one_label).unwrap(),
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

    /// The secret a connection carries, bound as `bound` says.
    fn token(bound: Option<&Binding>) -> Secret<String> {
        let value = "tok-4f9a";
        let Some(Binding { name, hosts, plain }) = bound else {
            return Secret::new(value);
        };
        let hosts = Bound::new(hosts).unwrap();
        let bound = if *plain { hosts.over_plain() } else { hosts };
        Secret::named(name.as_str(), value).bound_to(bound)
    }

    /// Why the policy refuses a connection, as a vector writes it, which
    /// shows no value and names the secret `bound` names.
    fn refused(why: &InwardError, bound: Option<&Binding>) -> Json {
        assert!(!format!("{why} {why:?}").contains("tok-4f9a"), "{why}");
        match why {
            InwardError::Misdirected(refused) => {
                let named = bound.map(|bound| bound.name.as_str());
                assert_eq!(refused.secret(), named, "{why}");
                json!({ "error": why.kind(), "reason": refused.kind() })
            }
            _ => json!({ "error": why.kind() }),
        }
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
                if given.cleartext {
                    dial = dial.cleartext_allowed();
                }
                match &given.bound {
                    Some(bound) => dial.writing(&token(Some(bound))),
                    None => dial,
                }
            }
            Err(refused) => return json!({ "error": refused.kind() }),
        };
        let names = resolver(given.names);
        let egress = Egress::new((), &names, policy(given.policy));
        match answered(egress.dialing(dial)).unwrap() {
            Ok(dial) => {
                json!({ "ok": { "host": dial.host(), "addresses": shown(dial.addresses) } })
            }
            Err(why) => {
                let early = matches!(why, InwardError::Misdirected(_));
                assert!(!early || names.asked().is_empty(), "{:?}", names.asked());
                refused(&why, given.bound.as_ref())
            }
        }
    }

    fn handshake(given: Json) -> Json {
        let given: Opened = serde_json::from_value(given).unwrap();
        let mut handshake = Handshake::new(given.url.as_str());
        assert!(given.signed || given.bound.is_none(), "nothing is bound");
        if given.signed {
            let token = SecretText::secret(token(given.bound.as_ref()));
            handshake = handshake.header("authorization", token);
        }
        if given.cleartext {
            handshake = handshake.cleartext_allowed();
        }
        handshake.addresses = given.held;
        let names = resolver(given.names);
        let egress = Egress::new((), &names, policy(given.policy));
        match answered(egress.opening(handshake)).unwrap() {
            Ok(sent) => json!({ "ok": {
                "url": sent.url.expose().as_str(),
                "addresses": shown(sent.addresses),
            } }),
            Err(why) => {
                let early = matches!(why, InwardError::Misdirected(_));
                assert!(!early || names.asked().is_empty(), "{:?}", names.asked());
                refused(&why, given.bound.as_ref())
            }
        }
    }

    fn tunnel(given: Json) -> Json {
        let given: Tunnelled = serde_json::from_value(given).unwrap();
        let asked = given.logins.is_some();
        let admits = given.logins.map_or(Admits::Anyone, |logins| {
            let login = |known: Known| {
                Login::new(Secret::new(known.user), Secret::new(known.password)).unwrap()
            };
            Admits::Logins(logins.into_iter().map(login).collect())
        });
        let mut tunnels = Tunnels::to(given.ports, admits);
        if let Some(most) = given.most {
            tunnels = tunnels.within(most);
        }
        if given.host_optional {
            tunnels = tunnels.without_host();
        }
        let egress = Egress::new((), resolver(given.names), policy(given.policy));
        let judged = match tunnels.read(given.head.as_bytes()) {
            Ok(None) => return json!({ "ok": null }),
            Ok(Some(tunnel)) => answered(egress.tunnelling(tunnel)).unwrap(),
            Err(refused) => Err(refused),
        };
        match judged {
            Ok(tunnel) => {
                let carried = tunnel.headers().get("proxy-authorization");
                assert!(!asked || carried.is_none(), "a login goes no further");
                json!({ "ok": {
                    "host": tunnel.dial().host(),
                    "port": tunnel.dial().port(),
                    "head": tunnel.head(),
                    "addresses": shown(tunnel.dial().addresses.clone()),
                } })
            }
            Err(why) => json!({ "error": why.kind(), "status": why.status() }),
        }
    }

    /// The resolver `names` describe, each name `lookup` milliseconds in the
    /// looking up on `timer`.
    fn slow(names: BTreeMap<String, Answer>, lookup: u64, timer: &StoppedTimer) -> FakeResolver {
        let lookup = Duration::from_millis(lookup);
        names.into_iter().fold(
            FakeResolver::default().timing(timer),
            |resolver, (name, answer)| match answer {
                Answer::Addresses(addresses) => resolver.late(&name, addresses, lookup, timer),
                Answer::Failing(why) => resolver.failing(&name, &why),
            },
        )
    }

    fn deadline(given: Json) -> Json {
        let given: Timed = serde_json::from_value(given).unwrap();
        let timer = StoppedTimer::new(&StoppedClock::default());
        let within = given.deadline.map(Duration::from_millis);
        let policy = Policy {
            redirects: given.redirects,
            deadline: within.map(|within| Timeout::new(within).unwrap()),
            ..Policy::STANDARD
        };
        let client = Slow {
            timer: timer.clone(),
            answers: Mutex::new(given.answers),
            sent: AtomicUsize::new(0),
        };
        let names = slow(given.names, given.lookup, &timer);
        let egress = Egress::new(&client, names, policy);
        let request = Request::new(Method::Get, SecretText::plain(given.url));
        let answer = timer.ran(egress.send(request)).unwrap();
        let sent = client.sent.load(Ordering::SeqCst);
        match answer {
            Ok(answer) => json!({ "ok": { "status": answer.status, "sent": sent } }),
            Err(why) => {
                assert_eq!(why.reason(), Policy::DEADLINE_PASSED);
                json!({ "error": why.kind(), "sent": sent })
            }
        }
    }

    fn request(given: Json) -> Json {
        let given: Sent = serde_json::from_value(given).unwrap();
        let clock = StoppedClock::default();
        let timer = StoppedTimer::new(&clock);
        let resolver = slow(given.names, given.lookup, &timer);
        let kept = Kept::default();
        let egress = Egress::new(&kept, resolver, policy(given.policy));
        let request = Request {
            connect: given.connect.map(Duration::from_millis),
            ..Request::new(Method::Get, SecretText::plain(given.url))
        };
        if let Err(why) = timer.ran(egress.send(request)).unwrap() {
            assert!(kept.0.lock().unwrap().is_empty(), "{why} and sent");
            return json!({ "error": why.kind() });
        }
        let sent = kept.0.into_inner().unwrap().pop().unwrap();
        let connect = sent.connect.map(|connect| connect.as_millis());
        json!({ "ok": {
            "url": sent.url.expose().as_str(),
            "addresses": shown(sent.addresses),
            "connect": connect,
        } })
    }

    fn cookies(given: Json) -> Json {
        let given: Browsed = serde_json::from_value(given).unwrap();
        let scope = [Scope::Origin, Scope::Host]
            .into_iter()
            .find(|scope| scope.name() == given.scope)
            .unwrap_or_else(|| panic!("no jar keeps cookies by {:?}", given.scope));
        let jar = Jar::new(StoppedClock::default())
            .scope(scope)
            .public_suffixes(given.suffixes);
        let site = Site {
            sent: Mutex::default(),
            answers: Mutex::new(given.answers),
        };
        let policy = Policy {
            redirects: given.redirects,
            ..Policy::STANDARD
        };
        let client = Egress::new(&site, resolver(given.names), policy).keeping(jar);
        for asked in given.requests {
            let request = Request::new(Method::Get, SecretText::plain(asked.url));
            let request = match asked.cookie {
                Some(cookie) => request.header("Cookie", SecretText::plain(cookie)),
                None => request,
            };
            answered(client.send(request)).unwrap().unwrap();
        }
        let held = client.jar().len();
        let sent = site.sent.into_inner().unwrap();
        assert!(
            site.answers.into_inner().unwrap().is_empty(),
            "an answer nobody asked for"
        );
        let sent: Vec<Json> = sent
            .iter()
            .map(|request| {
                let carried = request.headers.all("cookie");
                let mut carried = carried.map(|held| held.expose().to_string());
                let cookie = carried.next();
                assert_eq!(carried.next(), None, "more than one header of cookies");
                json!({ "url": request.url.expose().as_str(), "cookie": cookie })
            })
            .collect();
        json!({ "ok": { "sent": sent, "held": held } })
    }

    fn bound(given: Json) -> Json {
        let given: Carrying = serde_json::from_value(given).unwrap();
        let value = given.value.as_str();
        let secret: Secret<String> = Secret::named(given.name.as_str(), value);
        let secret = match &given.hosts {
            Some(hosts) => {
                let bound = Bound::new(hosts).unwrap();
                secret.bound_to(if given.plain {
                    bound.over_plain()
                } else {
                    bound
                })
            }
            None => secret,
        };
        let url = SecretText::plain(given.url.as_str());
        let request = match given.place.as_str() {
            "bearer" => Request::new(Method::Get, url).bearer(&Credential::new(secret).unwrap()),
            "query" => Request::new(Method::Get, url.and("?key=").and_secret(secret)),
            other => panic!("{other} is no place a vector's secret is held in"),
        };
        let led = Led {
            sent: Mutex::default(),
            moved: Mutex::new(given.moved.into()),
        };
        let policy = Policy {
            redirects: given.redirects,
            ..Policy::STANDARD
        };
        let names = resolver(given.names);
        let egress = Egress::new(&led, &names, policy);
        let answer = answered(egress.send(request)).unwrap();
        let mut shown = format!("{answer:?} {answer:#?}");
        let refused = answer.as_ref().err().map(|why| {
            shown.push_str(&why.to_string());
            let refused = why.misdirected().unwrap_or_else(|| panic!("{why}"));
            let _ = write!(shown, "{refused} {refused:?}");
            json!({
                "kind": refused.kind(),
                "secret": refused.secret(),
                "host": refused.host(),
            })
        });
        let sent: Vec<Json> = led
            .sent
            .into_inner()
            .unwrap()
            .iter()
            .map(|request| {
                let url = request.url.expose().as_str().to_owned();
                let headers = request.headers.iter();
                let carried = headers
                    .map(|(_, held)| held.expose().as_str().to_owned())
                    .chain([url.clone()])
                    .any(|text| text.contains(value));
                json!({ "url": url, "carried": carried })
            })
            .collect();
        json!({ "ok": {
            "sent": sent,
            "asked": names.asked(),
            "status": answer.ok().map(|answer| answer.status),
            "refused": refused,
            "printed": shown.contains(value),
        } })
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

    fn ranges(given: Json) -> Json {
        let Nothing {} = serde_json::from_value(given).unwrap();
        let ranges: Vec<String> = internal_ranges().iter().map(ToString::to_string).collect();
        json!({ "ok": ranges })
    }

    fn answer_case(case: &str, input: Json) -> Json {
        match case.split_once('/') {
            Some(("dial", _)) => dial(input),
            Some(("handshake", _)) => handshake(input),
            Some(("tunnel", _)) => tunnel(input),
            Some(("request", _)) => request(input),
            Some(("deadline", _)) => deadline(input),
            Some(("cookies", _)) => cookies(input),
            Some(("bound", _)) => bound(input),
            Some(("proxy", _)) => proxy(input),
            Some(("pins", _)) => pins(input),
            Some(("ranges", _)) => ranges(input),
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
