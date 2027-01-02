//! The check of a bundle: in the order Sigstore's client specification
//! gives it (section 4), when it was signed, by whom, and what.

use jiff::Timestamp;
use lunarlight_crypto::Verifier;

use crate::bundle::{Bundle, Content, IN_TOTO};
use crate::cosign::signs;
use crate::counted::{BundleVersion, EntryKind, TimeSource};
use crate::error::{Error, Kind};
use crate::identity::{Expected, Identity};
use crate::root::{Log, TrustedRoot};
use crate::sct::listed;
use crate::signed::{hash_for, holds};
use crate::statement::{Artifact, Statement};
use crate::timestamp::stamped;

/// What a bundle is checked against: whose word is taken, the identity that
/// is to have signed, and the moment.
///
/// A signature is taken where all of this holds:
///
/// - an entry of it is in a transparency log of the trusted root's, and
///   every entry and every timestamp it comes with is what it says, but
///   for what [`timed_by`](Self::timed_by) leaves out;
/// - at least one of them says when it was signed, and none says a moment
///   later than the one handed in;
/// - at each of those moments an authority of the trusted root had issued
///   its certificate, which a certificate transparency log was handed;
/// - the certificate names the identity expected; and
/// - its key signed the content.
///
/// A certificate of Sigstore's holds for ten minutes, so it is over by the
/// time anybody checks it. What is asked is that it held when it signed,
/// and that is why somebody else must say when that was.
#[derive(Debug, Clone, Copy)]
pub struct Check<'a> {
    root: &'a TrustedRoot,
    expected: &'a Expected,
    now: Timestamp,
    logged: bool,
    listed: bool,
    times: &'a [TimeSource],
    entries: &'a [EntryKind],
    versions: &'a [BundleVersion],
}

impl<'a> Check<'a> {
    /// The check of a signature of the identity `expected`, on the word of
    /// `root`'s, at `now`.
    #[must_use]
    pub const fn new(root: &'a TrustedRoot, expected: &'a Expected, now: Timestamp) -> Self {
        Self {
            root,
            expected,
            now,
            logged: true,
            listed: true,
            times: &TimeSource::ALL,
            entries: &EntryKind::ALL,
            versions: &BundleVersion::ALL,
        }
    }

    /// The same check, of a signature that may be in no transparency log,
    /// as those of a private instance that keeps none are: a timestamp of
    /// an authority's then says when it was made. An entry it does come
    /// with is checked all the same.
    ///
    /// Nobody can then see what was signed in an identity's name but those
    /// who hold the signature, its owner among them.
    #[must_use]
    pub const fn without_a_log(mut self) -> Self {
        self.logged = false;
        self
    }

    /// The same check, of a certificate that need not prove a certificate
    /// transparency log was handed it, as those of a private authority do
    /// not: one it was made to issue then leaves no trace.
    #[must_use]
    pub const fn without_certificate_transparency(mut self) -> Self {
        self.listed = false;
        self
    }

    /// The same check, where only the word of `sources` counts for when a
    /// signature was made: at least one moment must be one of theirs, and
    /// [`Verified::times`] holds no other. Every source read here counts
    /// where this is not said, and none does where `sources` is empty.
    ///
    /// A source that does not count is not asked. Its moment judges neither
    /// the certificate nor a log's key, and may be later than the one handed
    /// in. Nobody signed a bundle as a whole, so whoever hands one on can add
    /// a witness to it or take one away, and what that does is this:
    ///
    /// - Where both count, which is the default, each timestamp and each
    ///   signed entry timestamp is checked and the certificate must have held
    ///   at every moment. One added that does not hold refuses the bundle,
    ///   and one taken away is not missed while another is left.
    /// - Where [`TimeSource::Log`] alone counts, a timestamp is passed over
    ///   unread, so adding or taking one away changes nothing. Each entry
    ///   must then carry its signed entry timestamp, and a bundle with one
    ///   that does not is refused as [`Kind::NoTime`]: who relies on the log
    ///   alone relies on it for every entry, in whatever order they stand.
    /// - Where [`TimeSource::Authority`] alone counts, each entry is still
    ///   proved to be in its log, a signed entry timestamp that is there
    ///   checked with it, and only its moment is left out. Taking that
    ///   timestamp away, where the entry has its proof, changes nothing.
    ///
    /// So nothing holds by a witness that is left out: a bundle taken with
    /// one is taken by the sources that count, as it would be without it.
    #[must_use]
    pub const fn timed_by(mut self, sources: &'a [TimeSource]) -> Self {
        self.times = sources;
        self
    }

    /// The same check, where an entry of a log's may be of `kinds` alone,
    /// and another is refused as [`Kind::EntryKind`]. Every kind read here
    /// counts where this is not said.
    #[must_use]
    pub const fn entered_as(mut self, kinds: &'a [EntryKind]) -> Self {
        self.entries = kinds;
        self
    }

    /// The same check, where a bundle may come as `versions` alone, and
    /// another is refused as [`Kind::Version`]. Every version read here
    /// counts where this is not said, what cosign keeps in annotations
    /// ([`BundleVersion::Annotations`]) among them.
    #[must_use]
    pub const fn written_as(mut self, versions: &'a [BundleVersion]) -> Self {
        self.versions = versions;
        self
    }

    /// Who signed `message`, and when, as `bundle` proves it.
    ///
    /// # Errors
    ///
    /// The first thing that does not hold, as [`Kind`] says it:
    /// [`Kind::Content`] where the bundle signs an envelope, which holds its
    /// own content, and [`Kind::Digest`] where it says another digest of the
    /// message.
    pub async fn message<V: Verifier + ?Sized>(
        &self,
        verifier: &V,
        bundle: &Bundle,
        message: &[u8],
    ) -> Result<Verified, Error> {
        self.over(verifier, bundle, message, None).await
    }

    /// What `bundle` attests of `artifact`, by whom, and when.
    ///
    /// # Errors
    ///
    /// The first thing that does not hold, as [`Kind`] says it:
    /// [`Kind::Content`] where the bundle signs a message,
    /// [`Kind::PayloadType`] and [`Kind::Statement`] where its envelope
    /// holds no in-toto statement, and [`Kind::Artifact`] where that is of
    /// other artifacts.
    pub async fn statement<V: Verifier + ?Sized>(
        &self,
        verifier: &V,
        bundle: &Bundle,
        artifact: &Artifact,
    ) -> Result<Attested, Error> {
        let Content::Envelope { kind, payload, .. } = &bundle.content else {
            return Err(Kind::Content.into());
        };
        let signed = encoded(kind, payload);
        let statement = stated(kind, payload, artifact);
        let amiss = statement.as_ref().err().copied();
        let proven = self.signed(verifier, bundle, &signed, amiss).await?;
        Ok(Attested {
            verified: proven,
            statement: statement?,
        })
    }

    /// Who signed `image` with cosign, and when, as `bundle` proves it of
    /// `payload`, the bytes of the layer the signature was kept with.
    ///
    /// # Errors
    ///
    /// As [`Check::message`] says of the payload, and [`Kind::Statement`]
    /// where that is not what cosign signs of an image, and
    /// [`Kind::Artifact`] where it is of another.
    pub async fn image<V: Verifier + ?Sized>(
        &self,
        verifier: &V,
        bundle: &Bundle,
        payload: &[u8],
        image: &Artifact,
    ) -> Result<Verified, Error> {
        let amiss = signs(payload, image).err();
        self.over(verifier, bundle, payload, amiss).await
    }

    /// Who signed `message`, which `bundle` signs in no envelope, and when.
    /// `amiss` is what is wrong with the message beside the digest the
    /// bundle says it has.
    async fn over<V: Verifier + ?Sized>(
        &self,
        verifier: &V,
        bundle: &Bundle,
        message: &[u8],
        amiss: Option<Kind>,
    ) -> Result<Verified, Error> {
        let Content::Message { digest, .. } = &bundle.content else {
            return Err(Kind::Content.into());
        };
        let another = digest
            .as_ref()
            .is_some_and(|(hash, digest)| hash.digest(message) != *digest);
        let amiss = another.then_some(Kind::Digest).or(amiss);
        self.signed(verifier, bundle, message, amiss).await
    }

    /// Who signed the bytes `message`, and when, as `bundle` proves it.
    /// `amiss` is what is wrong with what they say, where something is.
    async fn signed<V: Verifier + ?Sized>(
        &self,
        verifier: &V,
        bundle: &Bundle,
        message: &[u8],
        amiss: Option<Kind>,
    ) -> Result<Verified, Error> {
        if !self.versions.contains(&bundle.version) {
            return Err(Kind::Version.into());
        }
        let certificate = &bundle.certificate;
        let times = self.times(verifier, bundle).await?;
        let issuer = self.root.issuer(verifier, certificate, &times).await?;
        if self.listed {
            listed(verifier, self.root, certificate, issuer).await?;
        }
        let identity = Identity::of(certificate).ok_or(Kind::Identity)?;
        let made = self.made(verifier, bundle, message).await;
        let expected = self.expected.hold(&identity);
        // Who signed in another's place is told only where they did sign.
        if let (Err(kind), Err(_)) = (expected, &made) {
            return Err(kind.into());
        }
        made?;
        // What they signed comes before who they are: whoever did sign, of
        // another artifact, is nobody to take for this one's signer.
        if let Some(kind) = amiss {
            return Err(kind.into());
        }
        match expected {
            Ok(()) => Ok(Verified { identity, times }),
            Err(kind) => Err(Error::unexpected(kind, identity)),
        }
    }

    /// That the entries of `bundle` are of its signature, and its
    /// certificate's key made that over `message`.
    async fn made<V: Verifier + ?Sized>(
        &self,
        verifier: &V,
        bundle: &Bundle,
        message: &[u8],
    ) -> Result<(), Error> {
        let (certificate, content) = (&bundle.certificate, &bundle.content);
        for entry in &bundle.entries {
            let kind = entry.of_signature(content, certificate, message);
            if !self.entries.contains(&kind.ok_or(Kind::Entry)?) {
                return Err(Kind::EntryKind.into());
            }
        }
        let key = certificate.key();
        let hash = hash_for(key.kind());
        if !holds(verifier, key, hash, message, content.signature()).await? {
            return Err(Kind::Signature.into());
        }
        Ok(())
    }

    /// The moments the signature of `bundle` was made by, as those of the
    /// trusted root's authorities and logs that count say, an authority's
    /// first: at least one, none later than now, and at each of them every
    /// log it is in trusted.
    async fn times<V: Verifier + ?Sized>(
        &self,
        verifier: &V,
        bundle: &Bundle,
    ) -> Result<Vec<Timestamp>, Error> {
        if self.logged && bundle.entries.is_empty() {
            return Err(Kind::NoEntry.into());
        }
        let by_authority = self.times.contains(&TimeSource::Authority);
        let by_log = self.times.contains(&TimeSource::Log);
        let mut times = Vec::new();
        if by_authority {
            for stamp in &bundle.stamps {
                let signature = bundle.content.signature();
                times.push(stamped(verifier, self.root, stamp, signature).await?);
            }
        }
        let mut logs: Vec<&Log> = Vec::new();
        for entry in &bundle.entries {
            let (log, at) = entry.held(verifier, self.root).await?;
            logs.push(log);
            if by_log {
                // Where nobody else says when, no entry may leave it open.
                if at.is_none() && !by_authority {
                    return Err(Kind::NoTime.into());
                }
                times.extend(at);
            }
        }
        if times.is_empty() {
            return Err(Kind::NoTime.into());
        }
        if times.iter().any(|at| *at > self.now) {
            return Err(Kind::Ahead.into());
        }
        let trusted = |log: &&Log| times.iter().all(|at| log.trusted_at(*at));
        if !logs.iter().all(trusted) {
            return Err(Kind::Log.into());
        }
        Ok(times)
    }
}

/// The statement about `artifact` that an envelope's `payload` of the type
/// `kind` holds, or what it is in place of one.
fn stated(kind: &str, payload: &[u8], artifact: &Artifact) -> Result<Statement, Kind> {
    if kind != IN_TOTO {
        return Err(Kind::PayloadType);
    }
    let statement = Statement::read(payload).ok_or(Kind::Statement)?;
    if statement.is_of(artifact) {
        Ok(statement)
    } else {
        Err(Kind::Artifact)
    }
}

/// What DSSE signs of a payload and its type, its pre-authentication
/// encoding: the two, each after its length, so that neither can be read as
/// a part of the other.
fn encoded(kind: &str, payload: &[u8]) -> Vec<u8> {
    let head = format!("DSSEv1 {} {kind} {} ", kind.len(), payload.len());
    [head.as_bytes(), payload].concat()
}

/// Who signed, and when: what a check found to hold.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Verified {
    identity: Identity,
    times: Vec<Timestamp>,
}

impl Verified {
    /// The identity that signed.
    #[must_use]
    pub const fn identity(&self) -> &Identity {
        &self.identity
    }

    /// The moments by which it had signed, as each authority and each log
    /// the check counts says, an authority's first: at least one.
    #[must_use]
    pub fn times(&self) -> &[Timestamp] {
        &self.times
    }
}

/// What was attested, by whom, and when.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Attested {
    verified: Verified,
    statement: Statement,
}

impl Attested {
    /// Who signed the statement, and when.
    #[must_use]
    pub const fn verified(&self) -> &Verified {
        &self.verified
    }

    /// The statement, which is of the artifact that was asked about.
    #[must_use]
    pub const fn statement(&self) -> &Statement {
        &self.statement
    }
}

#[cfg(test)]
mod tests;
