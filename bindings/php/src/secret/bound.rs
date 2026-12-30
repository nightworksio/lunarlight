//! `Lunarlight\Secret\Bound`, `Carried`, `Misdirected` and `BoundError`:
//! the hosts a secret may be sent to, and why a request would take it
//! elsewhere.
//!
//! None of them holds a value. A binding holds hosts, a carried secret its
//! name and its binding, and a refusal the secret's name and the host, so
//! each shows what it holds as read-only properties. A host that is refused
//! may be a whole URL with a credential in it, so a list of hosts is kept
//! out of a trace, and a `BoundError` says where the fault is and not what
//! the text says.

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ZendHashTable, Zval};

use crate::entries::runtime_exception;
use crate::thrown::{Made, made_by_factories, thrown_by_factories, unmade_object};
use crate::{enumeration, failure, number, php};

/// What is wrong with a text that is no host on a list, by the name it has
/// in every language: a host name's fault, as the host name's own check
/// names it, or one of the two a list of hosts adds. A last label that is
/// a number is refused as an address is, so a name's fault of its own for
/// it is none a list is refused for, and has no case. An object PHP makes
/// with no constructor holds the first, which PHP never makes of a final
/// class of an extension.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum HostFault {
    /// The text is empty.
    #[default]
    Empty,
    /// The name is longer than 253 bytes.
    TooLong,
    /// A label is empty.
    EmptyLabel,
    /// A label is longer than 63 bytes.
    LabelTooLong,
    /// A byte is no letter, digit or hyphen.
    Character,
    /// A label starts or ends with a hyphen.
    Hyphen,
    /// It is bracketed or ends in a number, as an address does, and is not
    /// written as an address is.
    Address,
    /// It is a host name with an A-label that writes no name UTS #46 takes,
    /// so no request reaches it.
    Unreached,
}

impl HostFault {
    /// Every case, in the order they are declared.
    const ALL: [Self; 8] = [
        Self::Empty,
        Self::TooLong,
        Self::EmptyLabel,
        Self::LabelTooLong,
        Self::Character,
        Self::Hyphen,
        Self::Address,
        Self::Unreached,
    ];

    /// The name of the fault, in `snake_case`: the crate's name for it, the
    /// same in every language.
    const fn kind(self) -> &'static str {
        match self {
            Self::Empty => "empty",
            Self::TooLong => "too_long",
            Self::EmptyLabel => "empty_label",
            Self::LabelTooLong => "label_too_long",
            Self::Character => "character",
            Self::Hyphen => "hyphen",
            Self::Address => "address",
            Self::Unreached => "unreached",
        }
    }

    /// The case of the crate's `fault`, or none where the crate refuses for
    /// a fault PHP has no case for yet.
    fn of(fault: lunarlight_secret::HostFault) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|case| case.kind() == fault.name())
    }
}

enumeration::enumeration!(HostFault, "Lunarlight\\Secret\\HostFault", [
    Empty = "Empty": "empty",
    TooLong = "TooLong": "too_long",
    EmptyLabel = "EmptyLabel": "empty_label",
    LabelTooLong = "LabelTooLong": "label_too_long",
    Character = "Character": "character",
    Hyphen = "Hyphen": "hyphen",
    Address = "Address": "address",
    Unreached = "Unreached": "unreached",
]);

/// A list of hosts one of which is no host: which one, counted from one,
/// what is wrong with it and the byte of it the fault is at. It holds
/// nothing of the text, which may be a URL with a credential in it.
#[php_class]
#[cfg_attr(
    feature = "problem",
    php(implements(crate::problem::PhpInterfaceRefusal))
)]
#[php(name = "Lunarlight\\Secret\\BoundError")]
#[php(extends(ce = runtime_exception, stub = "\\RuntimeException"))]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = thrown_by_factories)]
#[derive(Default)]
pub struct BoundError {
    kind: &'static str,
    place: i64,
    reason: HostFault,
    at: i64,
}

#[php_impl]
impl BoundError {
    /// Where the host stands in the list, the first being 1.
    #[php(getter)]
    pub fn get_place(&self) -> i64 {
        self.place
    }

    /// What is wrong with it.
    #[php(getter)]
    pub fn get_reason(&self) -> HostFault {
        self.reason
    }

    /// The byte of the host the fault is at, the first being 0.
    #[php(getter)]
    pub fn get_at(&self) -> i64 {
        self.at
    }

    /// What is wrong with it.
    pub fn reason(&self) -> HostFault {
        self.reason
    }

    /// The kind of the error, in `snake_case`: the name it has in every
    /// language. It has one; its reason says what is wrong.
    pub fn kind(&self) -> &'static str {
        self.kind
    }
}

impl BoundError {
    /// The crate's refusal, to be thrown. One of a fault PHP has no case for
    /// yet is an `Error` that names it, which no build of the extension's own
    /// crate makes.
    pub(crate) fn thrown(error: lunarlight_secret::BoundError) -> PhpException {
        let unknown = error.reason().name();
        let made = HostFault::of(error.reason()).map(|reason| {
            let fields = Self {
                kind: error.kind(),
                place: number::whole(error.place()),
                reason,
                at: number::whole(error.at()),
            };
            Made::of(fields, &error)
        });
        made.map(Made::thrown)
            .ok_or(unknown)
            .unwrap_or_else(failure::uncased)
    }
}

/// The only hosts a secret may be sent to, and whether it may go to them
/// over plain `http`. An empty list lets the secret go nowhere: a list that
/// came out empty is a mistake, and reading it as no list would let the
/// secret go anywhere.
#[php_class]
#[php(name = "Lunarlight\\Secret\\Bound")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Bound(pub(crate) lunarlight_secret::Bound);

#[php_impl]
impl Bound {
    /// The binding to `hosts`, each a host name or an IP address on its
    /// own, with no scheme, port, path or wildcard, over `https` alone.
    ///
    /// # Errors
    ///
    /// A `BoundError` for the first that is no host, and a `TypeError`
    /// where one is no string.
    #[php(sensitive(hosts))]
    pub fn __construct(hosts: &ZendHashTable) -> Result<Self, PhpException> {
        Self::read(hosts)
    }

    /// The binding to `hosts`, as the constructor makes it.
    ///
    /// # Errors
    ///
    /// As the constructor's.
    #[php(sensitive(hosts))]
    pub fn of(hosts: &ZendHashTable) -> Result<Self, PhpException> {
        Self::read(hosts)
    }

    /// The hosts, each once in the form it is matched in: the names in
    /// lower case without a root's dot, then the addresses.
    #[php(getter)]
    pub fn get_hosts(&self) -> Vec<String> {
        self.0.hosts().map(ToString::to_string).collect()
    }

    /// Whether the secret may go to its hosts over plain `http` too.
    #[php(getter)]
    pub fn get_takes_plain(&self) -> bool {
        self.0.takes_plain()
    }

    /// The same hosts, taking plain `http` too: for a service that is
    /// reached in the clear on purpose, such as one on this machine.
    pub fn over_plain(&self) -> Self {
        Self(self.0.clone().over_plain())
    }

    /// The hosts both this binding and `other` hold, over plain `http`
    /// only where both take it: what a secret bound twice is bound to.
    pub fn narrowed(&self, other: &Bound) -> Self {
        Self(self.0.narrowed(&other.0))
    }

    /// Whether a secret so bound may be sent to `host` over `https`, where
    /// `secure` says so, or over plain `http`. No host is admitted where
    /// `host` is `null` or is not written as a name or an address is.
    pub fn admits(&self, host: Option<&str>, secure: bool) -> bool {
        self.0.admits(host, secure)
    }

    /// Whether `other` holds the same hosts and takes plain `http` alike.
    pub fn same_as(&self, other: &Bound) -> bool {
        self.0 == other.0
    }
}

impl Bound {
    /// The binding to the hosts of `hosts`, a list PHP handed over.
    ///
    /// # Errors
    ///
    /// As the constructor's.
    pub(crate) fn read(hosts: &ZendHashTable) -> Result<Self, PhpException> {
        let hosts = hosts.values().map(host).collect::<Result<Vec<_>, _>>()?;
        lunarlight_secret::Bound::new(hosts)
            .map(Self)
            .map_err(BoundError::thrown)
    }
}

/// `value` as the text of a host. PHP's strings are bytes: each piece that
/// is no UTF-8 is read as U+FFFD, which no host holds, so such a text is
/// refused as the crate refuses it, at the byte the piece starts at.
///
/// # Errors
///
/// A `TypeError` where it is no string, which says nothing of it.
fn host(value: &Zval) -> Result<String, PhpException> {
    let bytes = php::bytes(value)
        .ok_or_else(|| failure::type_error("a host a secret is bound to is a string"))?;
    Ok(String::from_utf8_lossy(bytes).into_owned())
}

/// The value an object PHP made with no constructor would hold, which PHP
/// never makes of a final class of an extension.
///
/// # Errors
///
/// An `Error` where it holds none.
fn held<T>(value: Option<&T>) -> Result<&T, PhpException> {
    value.ok_or_else(unmade_object)
}

/// A bound secret that something carries, by its name and its hosts alone:
/// what a request keeps of a secret written into its body, which is bytes.
/// It holds no value. Only the extension makes one.
#[php_class]
#[php(name = "Lunarlight\\Secret\\Carried")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct Carried(pub(crate) Option<lunarlight_secret::Carried>);

#[php_impl]
impl Carried {
    /// The name the secret's configuration gives it, or nothing where it
    /// has none.
    ///
    /// # Errors
    ///
    /// An `Error` where PHP made it with no constructor, which it never
    /// does.
    #[php(getter)]
    pub fn get_name(&self) -> Result<Option<String>, PhpException> {
        Ok(held(self.0.as_ref())?.name().map(str::to_owned))
    }

    /// The hosts the secret may be sent to.
    ///
    /// # Errors
    ///
    /// As `name`.
    pub fn bound(&self) -> Result<Bound, PhpException> {
        Ok(Bound(held(self.0.as_ref())?.bound().clone()))
    }

    /// Why the secret may not be sent to `host`, as `Secret::misdirected()`
    /// answers for the secret itself, or `null` where it may.
    ///
    /// # Errors
    ///
    /// As `name`.
    pub fn misdirected(
        &self,
        host: Option<&str>,
        secure: bool,
    ) -> Result<Option<Misdirected>, PhpException> {
        let refused = held(self.0.as_ref())?.misdirected(host, secure);
        Ok(refused.map(Misdirected::of))
    }
}

/// Why a bound secret is not sent where a request would take it, by the
/// name each has in every language.
#[php_enum]
#[php(name = "Lunarlight\\Secret\\MisdirectedKind")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MisdirectedKind {
    /// The request's URL has no host that every reader of it finds, or one
    /// that is not written as a name or an address is.
    #[php(value = "hostless")]
    Hostless,
    /// The host is not one the secret is bound to.
    #[php(value = "unlisted")]
    Unlisted,
    /// The host is one the secret is bound to, and the request is plain
    /// `http`, which the binding does not take.
    #[php(value = "plain")]
    Plain,
}

/// A request that would send a bound secret to a host it is not bound to,
/// or in the clear, and so is not sent. It names the secret by the name
/// its configuration gives it and the host by the form it is matched in,
/// and holds no value. Only the extension makes one.
#[php_class]
#[php(name = "Lunarlight\\Secret\\Misdirected")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct Misdirected(Option<lunarlight_secret::Misdirected>);

#[php_impl]
impl Misdirected {
    /// Why the secret is not sent.
    ///
    /// # Errors
    ///
    /// An `Error` where PHP made it with no constructor, which it never
    /// does, and where the crate names a kind PHP has no case for, which
    /// no build of the extension's own crate does.
    #[php(getter)]
    pub fn get_reason(&self) -> Result<MisdirectedKind, PhpException> {
        let kind = held(self.0.as_ref())?.kind();
        let unknown = kind;
        MisdirectedKind::try_from(kind)
            .or(Err(unknown))
            .map_err(failure::uncased)
    }

    /// The name of the secret, or nothing where it has none.
    ///
    /// # Errors
    ///
    /// As `reason`, for an object not made.
    #[php(getter)]
    pub fn get_secret(&self) -> Result<Option<String>, PhpException> {
        Ok(held(self.0.as_ref())?.secret().map(str::to_owned))
    }

    /// The host the request would have taken the secret to, in the form it
    /// is matched in, or nothing where the URL has none that can be read:
    /// what stands in a host's place there is not shown.
    ///
    /// # Errors
    ///
    /// As `secret`.
    #[php(getter)]
    pub fn get_host(&self) -> Result<Option<String>, PhpException> {
        Ok(held(self.0.as_ref())?.host().map(str::to_owned))
    }

    /// Why the secret is not sent, in `snake_case`: the name of the reason,
    /// the same in every language.
    ///
    /// # Errors
    ///
    /// As `secret`.
    pub fn kind(&self) -> Result<&'static str, PhpException> {
        Ok(held(self.0.as_ref())?.kind())
    }

    /// The refusal as a sentence, in the crate's words: it names the
    /// secret and the host, and nothing else.
    pub fn __to_string(&self) -> String {
        let said = self.0.as_ref().map(ToString::to_string);
        said.unwrap_or_default()
    }
}

impl Misdirected {
    /// The crate's refusal, as PHP holds one.
    pub(crate) const fn of(refusal: lunarlight_secret::Misdirected) -> Self {
        Self(Some(refusal))
    }
}

impl Carried {
    /// What the crate keeps of a bound secret, as PHP holds it.
    pub(crate) const fn of(carried: lunarlight_secret::Carried) -> Self {
        Self(Some(carried))
    }
}
