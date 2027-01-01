//! `Lunarlight\Egress\Policy` and `ProxyAt`: what every connection an
//! application makes is held to, and a proxy as a policy reaches it.
//!
//! A proxy's URL may carry a password and an identity's key is a secret,
//! so each is held as the crate holds it, and a dump of a policy shows a
//! proxy's URL withheld and an identity by its being there alone.

use std::time::Duration;

use ext_php_rs::boxed::ZBox;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ZendHashTable, Zval};
use lunarlight_egress::outward::internal_ranges;
use lunarlight_egress::{Hosts, Identity, OneLabel, Pin, Proxy, Roots, Timeout};

use super::dialing::dialing;
use super::{NotAHost, NotAPinList, NotAProxy, Outward};
use crate::failure;
use crate::http::{changed, held, secret_text, text_of, url_of};
use crate::ip::Range;
use crate::number::whole;
use crate::refusal::Kind;
use crate::secret::{Secret, SecretText};
use crate::socket::{Dial, listed};
use crate::thrown::made_by_factories;

/// What every connection an application makes is held to: where it may
/// lead, how long it may take to open and to go quiet, the proxy it goes
/// through, the authorities and pins its TLS trusts, and the identity it
/// shows. Each setting answers a new policy.
///
/// The standard, `new Policy()`, is the internet alone, directly, on the
/// word of the public authorities: a URL anybody else may choose is opened
/// under it, and an internal address is refused.
#[php_class]
#[php(name = "Lunarlight\\Egress\\Policy")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[derive(Default)]
pub struct Policy(pub(crate) Option<lunarlight_egress::Policy>);

#[php_impl]
impl Policy {
    /// The standard policy.
    pub fn __construct() -> Self {
        Self(Some(lunarlight_egress::Policy::STANDARD))
    }

    /// Where a connection may lead.
    ///
    /// # Errors
    ///
    /// An `Error` where PHP made it with no constructor, which it never
    /// does.
    #[php(getter)]
    pub fn get_outward(&self) -> Result<Outward, PhpException> {
        Ok(Outward::of_read(self.held()?.outward))
    }

    /// How long a connection may take to open, its lookup, its proxy, TLS
    /// and a WebSocket's handshake together, in milliseconds.
    ///
    /// # Errors
    ///
    /// As `outward`.
    #[php(getter)]
    pub fn get_connect(&self) -> Result<i64, PhpException> {
        Ok(millis(self.held()?.connect))
    }

    /// How long a connection may go with nothing coming back, in
    /// milliseconds.
    ///
    /// # Errors
    ///
    /// As `outward`.
    #[php(getter)]
    pub fn get_idle(&self) -> Result<i64, PhpException> {
        Ok(millis(self.held()?.idle))
    }

    /// The certificates pinned, each as 64 lower-case hexadecimal digits
    /// of its key in the order the list writes them, or `null` where
    /// nothing is pinned and the authorities are trusted.
    ///
    /// # Errors
    ///
    /// As `outward`.
    #[php(getter)]
    pub fn get_pins(&self) -> Result<Option<Vec<String>>, PhpException> {
        let pins = self.held()?.pins.as_ref();
        Ok(pins.map(|pins| pins.iter().map(ToString::to_string).collect()))
    }

    /// The same policy, letting a connection lead where `outward` says.
    ///
    /// # Errors
    ///
    /// As `outward`.
    pub fn outward(&self, outward: Outward) -> Result<Self, PhpException> {
        self.changed(|policy| policy.outward(outward.read()))
    }

    /// The same policy, letting a connection lead to `hosts` alone, each a
    /// host name or an address. It narrows where a connection may lead and
    /// never widens it.
    ///
    /// # Errors
    ///
    /// A `TypeError` where an entry is no text, and a `NotAHost` where it
    /// is no host on its own.
    pub fn only(&self, hosts: &ZendHashTable) -> Result<Self, PhpException> {
        let hosts = hosts.values().map(text_of).collect::<Result<Vec<_>, _>>()?;
        let hosts = Hosts::new(hosts).map_err(NotAHost::thrown)?;
        self.changed(|policy| policy.only(hosts))
    }

    /// The same policy, letting a connection lead to the hosts of one label
    /// `hosts` names, such as `db` or `localhost`, wherever they are, this
    /// machine and its network included. Every other host of one label is
    /// refused before it is looked up, but where the policy allows internal
    /// addresses.
    ///
    /// # Errors
    ///
    /// A `TypeError` where an entry is no text, and a `NotAHost` where it
    /// is no host of one label.
    pub fn one_label(&self, hosts: &ZendHashTable) -> Result<Self, PhpException> {
        let hosts = hosts.values().map(text_of).collect::<Result<Vec<_>, _>>()?;
        let hosts = OneLabel::new(hosts).map_err(NotAHost::thrown)?;
        self.changed(|policy| policy.one_label(hosts))
    }

    /// The ranges a policy that keeps connections out of internal addresses
    /// refuses, in the order of their addresses, for a firewall's rules or a
    /// list an application shows. An IPv6 address that carries an IPv4 one
    /// is judged by the IPv4 one, which no range says.
    pub fn internal_ranges() -> Vec<Range> {
        internal_ranges().into_iter().map(Range).collect()
    }

    /// The same policy, refusing a connection to any of `addresses`, this
    /// host's own, each a `Lunarlight\Ip\Address`.
    ///
    /// # Errors
    ///
    /// A `TypeError` where an entry is no address.
    pub fn own(&self, addresses: &ZendHashTable) -> Result<Self, PhpException> {
        let own = listed(addresses)?;
        self.changed(|policy| policy.own(own))
    }

    /// The same policy, looking a special-use name up as any other name is,
    /// and judging it by the addresses it stands for.
    ///
    /// # Errors
    ///
    /// As `outward`.
    pub fn special_use_looked_up(&self) -> Result<Self, PhpException> {
        self.changed(lunarlight_egress::Policy::special_use_looked_up)
    }

    /// The same policy, letting a connection take `milliseconds` to open.
    ///
    /// # Errors
    ///
    /// A `ValueError` where it is not above 0, and as `outward`.
    pub fn connect(&self, milliseconds: i64) -> Result<Self, PhpException> {
        let connect = timeout(milliseconds)?;
        self.changed(|policy| lunarlight_egress::Policy { connect, ..policy })
    }

    /// The same policy, letting a connection go `milliseconds` with nothing
    /// coming back.
    ///
    /// # Errors
    ///
    /// As `connect()`.
    pub fn idle(&self, milliseconds: i64) -> Result<Self, PhpException> {
        let idle = timeout(milliseconds)?;
        self.changed(|policy| policy.idle(idle))
    }

    /// The same policy, reaching every host through the proxy at `url`, an
    /// `http` or `https` one that may carry a user and a password. The
    /// policy reaches it as `proxyAt()` says, which a socket asks as it
    /// opens.
    ///
    /// # Errors
    ///
    /// A `TypeError` where `url` is no text, `Secret` or `SecretText`, and
    /// as `outward`.
    #[php(sensitive(url))]
    pub fn proxy(&self, url: &Zval) -> Result<Self, PhpException> {
        let url = url_of(url)?;
        self.changed(|policy| lunarlight_egress::Policy {
            proxy: Proxy::At(url),
            ..policy
        })
    }

    /// The same policy, reaching every host through the proxy the
    /// environment names, `HTTPS_PROXY` and `NO_PROXY` as a client reads
    /// them, and a `ws:` socket's through `HTTP_PROXY`.
    ///
    /// # Errors
    ///
    /// As `outward`.
    pub fn proxy_from_environment(&self) -> Result<Self, PhpException> {
        self.changed(|policy| lunarlight_egress::Policy {
            proxy: Proxy::Environment,
            ..policy
        })
    }

    /// The same policy, telling a proxy at an `http` URL who asks, in the
    /// clear: whoever reads the network on the way to the proxy reads it.
    ///
    /// # Errors
    ///
    /// As `outward`.
    pub fn proxy_credentials_in_the_clear(&self) -> Result<Self, PhpException> {
        self.changed(lunarlight_egress::Policy::proxy_credentials_in_the_clear)
    }

    /// The same policy, trusting the certificate authorities in `pem`
    /// beside the public ones. `origin` says where they were read from, as
    /// a refusal of them names it.
    ///
    /// # Errors
    ///
    /// As `outward`.
    pub fn roots(&self, origin: String, pem: String) -> Result<Self, PhpException> {
        self.changed(|policy| lunarlight_egress::Policy {
            roots: Some(Roots { origin, pem }),
            ..policy
        })
    }

    /// The same policy, accepting the certificates `list` pins in place of
    /// any an authority signed: one pin on each line, as 64 lower-case
    /// hexadecimal digits of a certificate's key, with `#` comments. A
    /// pinned policy reaches TLS alone and takes no proxy from the
    /// environment.
    ///
    /// # Errors
    ///
    /// A `NotAPinList` where the list cannot be read.
    pub fn pins(&self, list: &str) -> Result<Self, PhpException> {
        let pins = Pin::list(list).map_err(NotAPinList::thrown)?;
        self.changed(|policy| lunarlight_egress::Policy {
            pins: Some(pins),
            ..policy
        })
    }

    /// The same policy, showing the certificates `chain`, in PEM, with
    /// their key, a `Secret` of PEM, to a service that asks who connects.
    ///
    /// # Errors
    ///
    /// As `outward`.
    #[php(sensitive(key))]
    pub fn identity(&self, chain: String, key: &Secret) -> Result<Self, PhpException> {
        let identity = Identity::new(chain, key.text()?);
        self.changed(|policy| lunarlight_egress::Policy {
            identity: Some(identity),
            ..policy
        })
    }

    /// `dial`, as this policy lets it be made, for the application's own
    /// client to make: held to the `addresses` its host was judged by,
    /// which the client connects to and looks nothing up again. Where the
    /// policy allows internal addresses or leaves names unchecked, it is
    /// held to what it was held to, or to none.
    ///
    /// A name is looked up once, by `lookup`, a callable handed the name
    /// that answers its addresses, each as a text, or `false`; PHP's
    /// `gethostbynamel()`, which finds IPv4 addresses alone, where none is
    /// given. It waits as long as `lookup` does, whatever `connect` says.
    ///
    /// # Errors
    ///
    /// An `Inward` where the policy does not let it be made, with what
    /// `lookup` threw before it, and a `TypeError` where `lookup` is no
    /// callable or answers anything else.
    pub fn dialing(&self, dial: &Dial, lookup: Option<&Zval>) -> Result<Dial, PhpException> {
        dialing(self.held()?.clone(), dial.at()?.clone(), lookup).map(Dial::of)
    }

    /// The proxy at `url`, as this policy reaches it: where it is, whether
    /// over TLS, and who asks.
    ///
    /// # Errors
    ///
    /// A `TypeError` where `url` is no text, `Secret` or `SecretText`, and
    /// a `NotAProxy` where this policy reaches no proxy there.
    #[php(sensitive(url))]
    pub fn proxy_at(&self, url: &Zval) -> Result<ProxyAt, PhpException> {
        let url = url_of(url)?;
        let at = self.held()?.proxy_at(&url).map_err(NotAProxy::thrown)?;
        Ok(ProxyAt(Some(at)))
    }

    /// What a dump shows: where a connection may lead and how long it may
    /// take, the proxy with its URL withheld, the hosts and addresses
    /// listed, the authorities' origin, the pins and whether an identity is
    /// shown.
    ///
    /// # Errors
    ///
    /// As `outward`, and memory for the array.
    pub fn __debug_info(&self) -> Result<ZBox<ZendHashTable>, PhpException> {
        let policy = self.held()?;
        let mut shown = ZendHashTable::new();
        shown.insert("outward", Outward::of_read(policy.outward).value())?;
        shown.insert("connect", millis(policy.connect))?;
        shown.insert("idle", millis(policy.idle))?;
        let proxy = match &policy.proxy {
            Proxy::At(url) => url.without_credentials(),
            Proxy::Environment => "environment".to_owned(),
            Proxy::Direct => "direct".to_owned(),
        };
        shown.insert("proxy", proxy)?;
        let hosts = policy.hosts.as_ref();
        let hosts = hosts.map(|hosts| hosts.iter().map(str::to_owned).collect::<Vec<_>>());
        shown.insert("only", hosts)?;
        let one_label = policy.one_label.iter().map(str::to_owned);
        shown.insert("oneLabel", one_label.collect::<Vec<_>>())?;
        let own = policy.own.iter().map(ToString::to_string);
        shown.insert("own", own.collect::<Vec<_>>())?;
        let roots = policy.roots.as_ref().map(|roots| roots.origin.clone());
        shown.insert("roots", roots)?;
        shown.insert("pins", self.get_pins()?)?;
        shown.insert("identity", policy.identity.is_some())?;
        Ok(shown)
    }
}

impl Policy {
    /// The crate's policy.
    ///
    /// # Errors
    ///
    /// An `Error` where PHP made it with no constructor.
    pub(crate) fn held(&self) -> Result<&lunarlight_egress::Policy, PhpException> {
        held(self.0.as_ref())
    }

    /// The policy `change` makes of a copy of this one.
    fn changed(
        &self,
        change: impl FnOnce(lunarlight_egress::Policy) -> lunarlight_egress::Policy,
    ) -> Result<Self, PhpException> {
        changed(self.0.as_ref(), change).map(Self)
    }
}

/// `timeout` in whole milliseconds, as PHP is told it.
fn millis(timeout: Timeout) -> i64 {
    whole(timeout.ceil_millis())
}

/// `milliseconds` PHP set, as a timeout.
///
/// # Errors
///
/// A `ValueError` where it is not above 0.
fn timeout(milliseconds: i64) -> Result<Timeout, PhpException> {
    let timeout = u64::try_from(milliseconds).ok().map(Duration::from_millis);
    timeout
        .and_then(|timeout| Timeout::new(timeout).ok())
        .ok_or("a timeout is a count of milliseconds from 1")
        .map_err(failure::value_error)
}

/// A proxy as a policy reaches it: where it is, whether over TLS, and who
/// asks, a `Proxy-Authorization` value of HTTP Basic that a dump never
/// shows. Only the extension makes one.
#[php_class]
#[php(name = "Lunarlight\\Egress\\ProxyAt")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct ProxyAt(Option<lunarlight_egress::ProxyAt>);

#[php_impl]
impl ProxyAt {
    /// Its host, an IPv6 address without its brackets.
    ///
    /// # Errors
    ///
    /// An `Error` where PHP made it with no constructor, which it never
    /// does.
    #[php(getter)]
    pub fn get_host(&self) -> Result<String, PhpException> {
        Ok(self.at()?.host().to_owned())
    }

    /// Its port: the URL's, or 443 for `https` and 80 for `http`.
    ///
    /// # Errors
    ///
    /// As `host`.
    #[php(getter)]
    pub fn get_port(&self) -> Result<i64, PhpException> {
        Ok(i64::from(self.at()?.port()))
    }

    /// Whether it is reached over TLS: whether its URL is an `https` one.
    ///
    /// # Errors
    ///
    /// As `host`.
    #[php(getter)]
    pub fn get_secured(&self) -> Result<bool, PhpException> {
        Ok(self.at()?.secured())
    }

    /// Who asks, as a `Proxy-Authorization` value of HTTP Basic, or `null`
    /// where the URL carries no user.
    ///
    /// # Errors
    ///
    /// As `host`.
    pub fn authorization(&self) -> Result<Option<SecretText>, PhpException> {
        let told = self.at()?.authorization().cloned();
        Ok(told.map(secret_text))
    }

    /// What a dump shows: where it is, whether over TLS, and whether who
    /// asks is told, never its value.
    ///
    /// # Errors
    ///
    /// As `host`, and memory for the array.
    pub fn __debug_info(&self) -> Result<ZBox<ZendHashTable>, PhpException> {
        let at = self.at()?;
        let mut shown = ZendHashTable::new();
        shown.insert("host", at.host())?;
        shown.insert("port", i64::from(at.port()))?;
        shown.insert("secured", at.secured())?;
        shown.insert("authorization", at.authorization().is_some())?;
        Ok(shown)
    }
}

impl ProxyAt {
    /// The crate's value it holds.
    ///
    /// # Errors
    ///
    /// An `Error` where PHP made it with no constructor.
    fn at(&self) -> Result<&lunarlight_egress::ProxyAt, PhpException> {
        held(self.0.as_ref())
    }
}
