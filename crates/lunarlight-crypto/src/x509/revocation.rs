//! The certificates an authority takes back: its certificate revocation
//! list (RFC 5280, section 5), read within bounds, and where a certificate
//! says its issuer publishes one (section 4.2.1.13).
//!
//! A list is read whole, in DER's one spelling: the algorithm it is signed
//! under named the same inside the signed part as outside it, the name of
//! the authority that wrote it, when it was written and when the next one
//! comes, which section 5.1.2.5 has every list say, and the serial number
//! of each certificate it takes back. Why each was taken back is read past:
//! one that is only held is taken back as long as the list says so.
//!
//! An extension the list or an entry of it marks critical is one that
//! changes what the list says: that it holds only the changes since another
//! one, only some of the authority's certificates, or another authority's
//! (sections 5.2.4, 5.2.5 and 5.3.3). None is read here, so such a list
//! answers for no certificate, and a chain it was given for is refused as
//! one nobody answered for. Those three change it whether they are marked or
//! not, and a list of a part that is not marked as one is no whole list: it
//! would answer that a certificate of another part is good.

use std::collections::BTreeSet;

use jiff::Timestamp;

use super::chain::Sealed;
use super::{
    AlternativeName, Certificate, Extension, Name, Reading, Signed, X509Error, extensions, moment,
    name, serial,
};
use crate::der::{self, Reader, Tag};

/// The most bytes a revocation list is read from: room for the ten
/// thousands of certificates a public authority takes back.
pub const MOST_LIST_BYTES: usize = 1024 * 1024;

/// The extension that says where an authority publishes its list.
pub(super) const DISTRIBUTION_POINTS: &str = "2.5.29.31";

/// The extensions that change what a list says, which RFC 5280 has every
/// authority mark critical: that it holds only the changes since another one,
/// that it holds a part of the certificates or another authority's, and whose
/// certificate an entry is of.
const CHANGING: [&str; 3] = ["2.5.29.27", "2.5.29.28", "2.5.29.29"];

/// The bit of a key usage that lets a key sign revocation lists.
const LIST_SIGN: u8 = 0x02;

/// The certificates one authority takes back, as it says so at one time.
///
/// It says nothing until its signature is checked, which
/// [`Check::against`](super::Check::against) does with the key of the
/// authority that signed the certificate it is asked about.
#[derive(Clone, PartialEq, Eq)]
pub struct RevocationList {
    /// What of it its authority signed.
    pub(super) sealed: Sealed,
    issuer: Name,
    this_update: i64,
    next_update: i64,
    revoked: BTreeSet<(Vec<u8>, bool)>,
    understood: bool,
}

impl RevocationList {
    /// The list `der` is, alone.
    ///
    /// # Errors
    ///
    /// [`X509Error::UnreadableList`] where it is longer than
    /// [`MOST_LIST_BYTES`], or is not one list in DER that says when the
    /// next one comes, with nothing after it.
    pub fn read(der: &[u8]) -> Result<Self, X509Error> {
        if der.len() > MOST_LIST_BYTES {
            return Err(X509Error::UnreadableList);
        }
        Self::written(der).ok_or(X509Error::UnreadableList)
    }

    fn written(der: &[u8]) -> Option<Self> {
        let mut outer = Reader::new(der::whole(der, Tag::SEQUENCE)?);
        let signed = outer.any().filter(|part| part.tag() == Tag::SEQUENCE)?;
        let algorithm = outer.any().filter(|part| part.tag() == Tag::SEQUENCE)?;
        let signature = der::bits(outer.element(Tag::BIT_STRING)?)?.to_vec();
        outer.end()?;
        let mut list = Reader::new(signed.content());
        // Version 1 writes no version and has no extensions; version 2
        // writes the `INTEGER` 1.
        let version = list.optional(Tag::INTEGER);
        if version.is_some_and(|version| version != [1]) {
            return None;
        }
        if list.any()?.encoded() != algorithm.encoded() {
            return None;
        }
        let sealed = Sealed {
            with: Signed::of(algorithm.content(), Reading::Lenient).ok()?,
            bytes: signed.encoded().to_vec(),
            signature,
        };
        let issuer = name(&mut list).ok()?;
        let this_update = moment(&mut list)?;
        let next_update = moment(&mut list)?;
        let mut understood = true;
        let mut revoked = BTreeSet::new();
        let mut entries = Reader::new(list.optional(Tag::SEQUENCE).unwrap_or_default());
        while !entries.is_empty() {
            let mut entry = Reader::new(entries.element(Tag::SEQUENCE)?);
            revoked.insert(serial(entry.element(Tag::INTEGER)?)?);
            moment(&mut entry)?;
            if !entry.is_empty() {
                understood &= passes(entry.any()?.encoded())?;
            }
            entry.end()?;
        }
        if let Some(written) = list.optional(Tag::explicit(0)) {
            version?;
            understood &= passes(written)?;
        }
        list.end()?;
        Some(Self {
            sealed,
            issuer,
            this_update,
            next_update,
            revoked,
            understood,
        })
    }

    /// The name of the authority that wrote it.
    #[must_use]
    pub const fn issuer(&self) -> &Name {
        &self.issuer
    }

    /// The second it was written at, in seconds since the Unix epoch.
    #[must_use]
    pub const fn this_update(&self) -> i64 {
        self.this_update
    }

    /// The second the next one is written by, in seconds since the Unix
    /// epoch: the last one it answers at.
    #[must_use]
    pub const fn next_update(&self) -> i64 {
        self.next_update
    }

    /// Whether it answers at `now`: from the second it was written at
    /// through the one the next is written by.
    #[must_use]
    pub fn holds_at(&self, now: Timestamp) -> bool {
        (self.this_update..=self.next_update).contains(&now.as_second())
    }

    /// Whether it holds nothing that changes what it says and is not read
    /// here, marked critical or not: a list that does answers for no
    /// certificate.
    #[must_use]
    pub const fn understood(&self) -> bool {
        self.understood
    }

    /// How many certificates it takes back.
    #[must_use]
    pub fn len(&self) -> usize {
        self.revoked.len()
    }

    /// Whether it takes none back.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.revoked.is_empty()
    }

    /// Whether it names `certificate`'s serial number, which says it is
    /// taken back where this is its issuer's list and its signature holds:
    /// neither is asked here.
    #[must_use]
    pub fn names(&self, certificate: &Certificate) -> bool {
        let serial = (certificate.serial.clone(), certificate.negative_serial);
        self.revoked.contains(&serial)
    }

    /// Whether it may answer at `now` for the certificates of `authority`,
    /// once its signature is the authority's.
    pub(super) fn answers_for(&self, authority: &Certificate, now: Timestamp) -> bool {
        self.understood
            && self.holds_at(now)
            && self.issuer.der == authority.subject.der
            && authority.may_sign_lists()
    }
}

/// Shows whose list it is and how many certificates it takes back: ten
/// thousands of serial numbers say nothing to a reader of a log.
impl std::fmt::Debug for RevocationList {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RevocationList")
            .field("issuer", &self.issuer)
            .field("this_update", &self.this_update)
            .field("next_update", &self.next_update)
            .field("revoked", &self.revoked.len())
            .field("understood", &self.understood)
            .finish_non_exhaustive()
    }
}

/// Whether the extensions `written` holds, a `SEQUENCE` of them, are ones a
/// reader that understands none may pass over: nothing where they are not
/// extensions.
fn passes(written: &[u8]) -> Option<bool> {
    let held = extensions(written).ok()?;
    let passed = |extension: &Extension| {
        !extension.critical() && !CHANGING.contains(&extension.oid.as_str())
    };
    Some(held.iter().all(passed))
}

impl Certificate {
    /// Whether its key may sign revocation lists: where it says what its
    /// key may do, it says this.
    #[must_use]
    pub fn may_sign_lists(&self) -> bool {
        self.usage
            .as_ref()
            .is_none_or(|usage| usage.first().is_some_and(|bits| bits & LIST_SIGN != 0))
    }

    /// The URIs its issuer publishes its whole revocation list at, in the
    /// order the certificate names them.
    ///
    /// A point that holds the list for some reasons alone, or another
    /// authority's list, is passed over, and so is one named by anything
    /// but a URI: neither is a list [`RevocationList`] answers with. An
    /// extension that is not written as RFC 5280 writes it names none, so a
    /// chain checked against lists is refused for the one that was never
    /// found, rather than taken.
    #[must_use]
    pub fn revocation_points(&self) -> Vec<String> {
        self.extension(DISTRIBUTION_POINTS)
            .and_then(|held| points(held.value()))
            .unwrap_or_default()
    }
}

/// The URIs of the points `value` lists that hold an authority's whole
/// list, where it is written as RFC 5280 writes it.
fn points(value: &[u8]) -> Option<Vec<String>> {
    let mut listed = Reader::new(der::whole(value, Tag::SEQUENCE)?);
    let mut found = Vec::new();
    while !listed.is_empty() {
        let mut point = Reader::new(listed.element(Tag::SEQUENCE)?);
        // After it, `[1]` says for which reasons alone it holds the list, and
        // `[2]` which other authority writes it.
        let place = point.optional(Tag::explicit(0));
        let Some(place) = place.filter(|_| point.is_empty()) else {
            continue;
        };
        let Some(written) = Reader::new(place).optional(Tag::explicit(0)) else {
            continue;
        };
        let mut names = Reader::new(written);
        while !names.is_empty() {
            if let Some(AlternativeName::Uri(uri)) = AlternativeName::of(&names.any()?) {
                found.push(uri);
            }
        }
    }
    Some(found)
}
