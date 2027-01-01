//! An authority of the caller's own: a certificate that says its key may
//! sign others, signed by that key itself, as [`SelfSignedAuthority`]
//! says, for an [`Authority`](super::Authority) to issue under.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

use lunarlight_idna::host::{Rules, check};

use super::made::{
    Dates, NAME_CONSTRAINTS, Part, Purpose, common_name, extension, identified, key_purposes,
    subject, under,
};
use super::{Certificate, LAST_SECOND, MOST_NAMES, MadeError};
use crate::algorithm::Algorithm;
use crate::der::{self, Tag};
use crate::port::Signer;
use crate::private::PrivateKey;

/// The key usage of an authority's key: `keyCertSign` and `cRLSign`, the
/// last bit unused.
const SIGNS_CERTIFICATES: &[u8] = &[0x03, 0x02, 0x01, 0x06];

/// The `BOOLEAN` true of an authority's basic constraints.
const AN_AUTHORITY: &[u8] = &[0x01, 0x01, 0xff];

/// A network an authority may vouch for the addresses of: an address, and
/// how many of its first bits every address in it starts with.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Network {
    address: IpAddr,
    bits: u8,
}

impl Network {
    /// The network of the addresses whose first `bits` bits are
    /// `address`'s, as `192.168.1.0/24` writes one.
    ///
    /// # Errors
    ///
    /// [`MadeError::Network`] where `address` has fewer bits than `bits`, or
    /// one set past them, which would name one address and permit others.
    pub fn new(address: IpAddr, bits: u8) -> Result<Self, MadeError> {
        let held = Self { address, bits };
        let octets = octets(address);
        let mask = held.mask().ok_or(MadeError::Network)?;
        let past = octets.iter().zip(&mask).any(|(one, held)| one & !held != 0);
        if past {
            return Err(MadeError::Network);
        }
        Ok(held)
    }

    /// The network of `address` alone.
    #[must_use]
    pub const fn of(address: IpAddr) -> Self {
        let bits = match address {
            IpAddr::V4(_) => 32,
            IpAddr::V6(_) => 128,
        };
        Self { address, bits }
    }

    /// The mask as long as the address, its first bits ones and the rest of
    /// them zeros, or nothing where the address has fewer.
    fn mask(&self) -> Option<Vec<u8>> {
        let length = octets(self.address).len();
        let (whole, rest) = (usize::from(self.bits / 8), self.bits % 8);
        let mut mask = vec![0xff; whole];
        if rest > 0 {
            mask.push(!(0xff_u8 >> rest));
        }
        mask.resize(mask.len().max(length), 0);
        (mask.len() == length).then_some(mask)
    }

    /// It as the `iPAddress` of a name constraint: the address and its mask.
    fn base(&self) -> Vec<u8> {
        let mut base = octets(self.address);
        base.extend(self.mask().unwrap_or_default());
        der::write(Tag::implicit(7), &[&base])
    }
}

/// The four or sixteen bytes of `address`.
fn octets(address: IpAddr) -> Vec<u8> {
    match address {
        IpAddr::V4(address) => address.octets().to_vec(),
        IpAddr::V6(address) => address.octets().to_vec(),
    }
}

/// An authority to be made, signed by its own key: its name, the hosts and
/// the addresses it may vouch for, how many authorities may stand below it,
/// the dates it holds between, the purposes of the keys below it and the
/// algorithm it is signed under.
///
/// Whoever trusts an authority takes every certificate it signs, so one
/// that a household or a test puts on a phone is, unless it says otherwise,
/// one that can vouch for a bank. Two things it writes itself keep it to
/// its own, each critical, so that a reader that does not know one refuses
/// the authority rather than pass over it:
///
/// - what it may vouch for (RFC 5280, section 4.2.1.10): a host's name is
///   within `home.example` where it is that name or has labels before it,
///   and an address within a [`Network`]. An authority that may vouch for
///   anything is asked for as such, [`of_any_name`](Self::of_any_name).
/// - how many authorities may stand between it and a certificate for a key
///   (section 4.2.1.9): none, unless
///   [`with_path_length`](Self::with_path_length) says more.
///
/// # What it is not given is excluded
///
/// RFC 5280 constrains each kind of name by itself, so an authority that
/// permitted names in DNS and said no more could vouch for any address. A
/// kind it is given none of is therefore excluded whole, each family of
/// addresses by itself: every name in DNS by the empty name, IPv4 by
/// `0.0.0.0/0` and IPv6 by `::/0`, which is how the CA/Browser Forum's
/// Baseline Requirements have a constrained authority write it (section
/// 7.1.2.5.2).
///
/// Those are the two kinds a TLS client looks for its server among (RFC
/// 9525, section 6). The others stay open: no client takes a mailbox or a
/// URI for the host it connects to, and RFC 5280 gives neither a base that
/// means every one, so a reader may refuse an authority that wrote one. A
/// mailbox is read where mail is signed and a URI where services name each
/// other by it, so an authority trusted for TLS is not to be trusted for
/// either. A common name is no host's name (section 2 there), and
/// [`Authority`](super::Authority) makes a certificate out to hosts and
/// addresses alone.
///
/// # What each reader holds it to
///
/// - A [`Check`](super::Check) holds a chain to the names, the addresses and
///   the path length, the authority being the root it is checked to or
///   standing in the chain. It reads no purpose.
/// - OpenSSL holds a chain to all three, and to the purposes where it is
///   asked about one.
/// - `rustls-webpki` keeps of a root its name, its key and its name
///   constraints. It holds a chain to the names and the addresses, whoever
///   stands between, and never sees a root's path length or its purposes.
/// - Java's PKIX validator holds a chain to **none** of them where the
///   authority is the root: it reads nothing of a root's certificate but its
///   name and its key, and refuses to be handed the name constraints of one
///   (`TrustAnchor`, whose constraints it does not support). An application
///   on the JVM that trusts an authority takes whatever its key signed.
///
/// # What is written
///
/// It is fixed by what is asked, so every implementation writes the same
/// bytes for the same key, name and dates: version 3; the serial number,
/// the dates, the key's identifier and the signature as
/// [`SelfSigned`](super::SelfSigned) writes them; the issuer and the subject
/// the same name, its common name alone; and the extensions, in this order:
/// basic constraints, critical, that it is an authority, and its path
/// length; key usage, critical, that it signs certificates and revocation
/// lists and nothing else; the extended key usage, where it names a
/// purpose; the name constraints, critical, where it may not vouch for
/// anything, the hosts permitted and then the networks, each in the
/// caller's order, and then what is excluded, hosts, IPv4 and IPv6; and the
/// key's identifier.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SelfSignedAuthority {
    common_name: String,
    permitted: Vec<String>,
    networks: Vec<Network>,
    path_length: u32,
    dates: Dates,
    server: bool,
    client: bool,
    algorithm: Option<Algorithm>,
}

impl SelfSignedAuthority {
    /// An authority of the common name `name` that may vouch for the hosts
    /// of `hosts` and those below them, and for the addresses in
    /// `networks`, and for no other host or address, holding from the Unix
    /// epoch to [`LAST_SECOND`], with no authority below it.
    ///
    /// # Errors
    ///
    /// [`MadeError::CommonName`] where `name` is empty, longer than
    /// [`MOST_COMMON_NAME`](super::MOST_COMMON_NAME) characters, or holds a
    /// control character; [`MadeError::Name`] where one of `hosts` is no
    /// host's name, a wildcard and a name that starts with a dot among them,
    /// as each name permits those below it; and
    /// [`MadeError::UnreadableConstraints`] where there is neither a host
    /// nor a network, which would leave nothing to vouch for, or more than
    /// [`MOST_NAMES`] of both together.
    pub fn permitting<'n>(
        name: &str,
        hosts: impl IntoIterator<Item = &'n str>,
        networks: &[Network],
    ) -> Result<Self, MadeError> {
        let mut asked = Self::of_any_name(name)?;
        let most = MOST_NAMES.saturating_sub(networks.len());
        for host in hosts {
            if check(host, Rules::new()).is_err() {
                return Err(MadeError::Name);
            }
            if asked.permitted.len() == most {
                return Err(MadeError::UnreadableConstraints);
            }
            asked.permitted.push(host.to_owned());
        }
        let none = asked.permitted.is_empty() && networks.is_empty();
        if none || networks.len() > MOST_NAMES {
            return Err(MadeError::UnreadableConstraints);
        }
        asked.networks = networks.to_vec();
        Ok(asked)
    }

    /// An authority of the common name `name` that may vouch for any name
    /// and any address there is: whoever holds its key is every host there is to whoever
    /// trusts it.
    ///
    /// # Errors
    ///
    /// [`MadeError::CommonName`], as [`SelfSignedAuthority::permitting`]
    /// has it.
    pub fn of_any_name(name: &str) -> Result<Self, MadeError> {
        Ok(Self {
            common_name: common_name(name)?,
            permitted: Vec::new(),
            networks: Vec::new(),
            path_length: 0,
            dates: Dates::new(0, LAST_SECOND)?,
            server: false,
            client: false,
            algorithm: None,
        })
    }

    /// The same authority, with at most `longest` authorities between it
    /// and a certificate for a key.
    #[must_use]
    pub const fn with_path_length(mut self, longest: u32) -> Self {
        self.path_length = longest;
        self
    }

    /// The same authority, holding from the second `not_before` to the
    /// second `not_after`, both included, each in seconds since the Unix
    /// epoch.
    ///
    /// # Errors
    ///
    /// [`MadeError::Dates`], as [`SelfSigned::holding`](super::SelfSigned::holding)
    /// has it.
    pub fn holding(mut self, not_before: i64, not_after: i64) -> Result<Self, MadeError> {
        self.dates = Dates::new(not_before, not_after)?;
        Ok(self)
    }

    /// The same authority, with the keys below it for `purposes` alone: an
    /// extended key usage of its own, and none where they are none, which is
    /// how it is made.
    ///
    /// RFC 5280 (section 4.2.1.12) writes the usage for the certificate of a
    /// key that is used, and says nothing of what it means in an
    /// authority's. Readers took it there for a bound on every certificate
    /// below: OpenSSL holds each certificate of a chain to it, the root
    /// among them, where it is asked about a purpose. The CA/Browser Forum's
    /// Baseline Requirements ask it of an authority below a root (section
    /// 7.1.2.10.6) and forbid it in a root's own certificate (section
    /// 7.1.2.1.2), which an authority here is, so it is left out unless it
    /// is named. A [`Check`](super::Check) does not read it, and
    /// `rustls-webpki` never sees a root's, so where a chain is checked by
    /// either it bounds nothing: the names and the addresses do.
    #[must_use]
    pub fn for_purposes(mut self, purposes: &[Purpose]) -> Self {
        self.server = purposes.contains(&Purpose::Server);
        self.client = purposes.contains(&Purpose::Client);
        self
    }

    /// The same authority, signed under `algorithm`, as
    /// [`SelfSigned::signed_under`](super::SelfSigned::signed_under) has it.
    #[must_use]
    pub const fn signed_under(mut self, algorithm: Algorithm) -> Self {
        self.algorithm = Some(algorithm);
        self
    }

    /// The authority's certificate, signed by `signer` with `key`, which it
    /// is made for: its public half is the one `signer` works out.
    ///
    /// # Errors
    ///
    /// Those of [`SelfSigned::sign`](super::SelfSigned::sign).
    pub fn sign<'a, S: Signer + ?Sized>(
        &'a self,
        signer: &'a S,
        key: &'a PrivateKey,
    ) -> impl Future<Output = Result<Certificate, MadeError>> + Send + 'a {
        self.signed(signer, key)
    }

    /// What [`SelfSignedAuthority::sign`] answers, as a future of a type
    /// nobody names, which `sign` promises is `Send`.
    async fn signed<S: Signer + ?Sized>(
        &self,
        signer: &S,
        key: &PrivateKey,
    ) -> Result<Certificate, MadeError> {
        let under = under(self.algorithm, key.kind())?;
        let public = signer.public(key).await.map_err(MadeError::Signing)?;
        let spki = public.to_spki();
        let part = Part {
            subject: &subject(Some(&self.common_name)),
            dates: self.dates,
            extensions: &self.extensions(&spki),
            issuer: None,
        };
        let tbs = part.to_be_signed(&under.identifier, &spki)?;
        under.certificate(signer, key, &tbs).await
    }

    /// The `SEQUENCE` of the extensions of the authority whose key's
    /// `SubjectPublicKeyInfo` is `spki`.
    fn extensions(&self, spki: &[u8]) -> Vec<u8> {
        let length = der::integer(&self.path_length.to_be_bytes());
        let constraints = der::write(Tag::SEQUENCE, &[AN_AUTHORITY, &length]);
        let mut written = vec![
            extension(super::made::BASIC_CONSTRAINTS, true, &constraints),
            extension(super::made::KEY_USAGE, true, SIGNS_CERTIFICATES),
        ];
        written.extend(key_purposes(self.server, self.client));
        if let Some(constraints) = self.constraints() {
            written.push(extension(NAME_CONSTRAINTS, true, &constraints));
        }
        written.push(identified(spki));
        let written: Vec<&[u8]> = written.iter().map(Vec::as_slice).collect();
        der::write(Tag::SEQUENCE, &written)
    }

    /// The name constraints of the authority, or nothing where it may vouch
    /// for anything.
    fn constraints(&self) -> Option<Vec<u8>> {
        if self.permitted.is_empty() && self.networks.is_empty() {
            return None;
        }
        let host = |name: &str| der::write(Tag::implicit(2), &[name.as_bytes()]);
        let hosts = self.permitted.iter().map(|name| host(name));
        let permitted = hosts.chain(self.networks.iter().map(Network::base));
        let mut excluded = Vec::new();
        if self.permitted.is_empty() {
            excluded.push(host(""));
        }
        let (four, six) = (Ipv4Addr::UNSPECIFIED.into(), Ipv6Addr::UNSPECIFIED.into());
        let of_four = self.networks.iter().filter(|held| held.address.is_ipv4());
        let fours = of_four.count();
        for (every, given) in [
            (four, fours),
            (six, self.networks.len().saturating_sub(fours)),
        ] {
            if given == 0 {
                let whole = Network {
                    address: every,
                    bits: 0,
                };
                excluded.push(whole.base());
            }
        }
        let permitted = subtrees(0, permitted);
        let excluded = subtrees(1, excluded);
        let lists: Vec<&[u8]> = [&permitted, &excluded]
            .into_iter()
            .flatten()
            .map(Vec::as_slice)
            .collect();
        Some(der::write(Tag::SEQUENCE, &lists))
    }
}

/// The `GeneralSubtrees` tagged `[number]` whose bases are `bases`, or
/// nothing where there is none, as RFC 5280 has no list written empty.
fn subtrees(number: u32, bases: impl IntoIterator<Item = Vec<u8>>) -> Option<Vec<u8>> {
    let written: Vec<Vec<u8>> = bases
        .into_iter()
        .map(|base| der::write(Tag::SEQUENCE, &[&base]))
        .collect();
    let written: Vec<&[u8]> = written.iter().map(Vec::as_slice).collect();
    (!written.is_empty()).then(|| der::write(Tag::explicit(number), &written))
}
