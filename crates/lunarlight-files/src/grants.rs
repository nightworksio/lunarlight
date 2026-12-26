//! A directory of the host served by a signed route: the grants its links
//! carry, made and checked.
//!
//! A disk has no signature of its own to check, so the program answers for
//! one. A link names a file by its path and carries a grant, a JWT (RFC
//! 7519) signed with HMAC-SHA256 that lets one method be used on one path
//! until it expires. The route that serves the directory hands the grant,
//! the method and the path it was asked with to [`Grants::check`], and does
//! what is granted and no more.
//!
//! It is held to RFC 8725: the one algorithm is the reader's and never the
//! token's (section 3.1), the key is as long as the hash (3.5), the grant
//! says which route it is for (3.9), and its `typ` is its own, so that a
//! token signed for another use under the same key is no grant (3.11).

use std::fmt;

use lunarlight_clock::{Clock, whole_second};
use lunarlight_crypto::jws::{Claims, Compact, compact, signing_input};
use lunarlight_crypto::{Algorithm, Digesting, Hash, SharedKey, hmac, hmac_holds};
use lunarlight_encoding::percent::{self, Kept};
use lunarlight_encoding::{decode_base64url, encode_base64url};
use lunarlight_http::{Base, MediaType};
use lunarlight_secret::Secret;
use serde_json::Value;

use crate::{
    Below, Lifetime, LinkError, LinkErrorKind, LinkMethod, SignedLink, SignedReads, SignedUpload,
    SignedUploads, Upload,
};

/// The fewest bytes a key grants are signed with has: as many as the hash
/// gives (RFC 7518, section 3.2).
pub const FEWEST_KEY_BYTES: usize = 32;

/// The most bytes of a grant that are read, and that one is made of: room
/// for a path of a few thousand bytes.
pub const MOST_GRANT_BYTES: usize = 8 * 1024;

/// The parameter of a link's query its grant is in.
pub const PARAMETER: &str = "grant";

/// What a grant says it is, in its header's `typ`.
const TYPE: &str = "files-grant+jwt";

/// A grant's header, which every one has.
const HEADER: &str = r#"{"alg":"HS256","typ":"files-grant+jwt"}"#;

/// The header an upload's media type is sent in.
const CONTENT_TYPE: &str = "Content-Type";

/// What a grant lets its holder do to the file it names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Granted {
    /// Read it, with a `GET`.
    Read,
    /// Write it, with a `PUT` held to what the upload says: a route reads
    /// one byte more than [`Upload::most`] of the body where it has as many,
    /// and writes what it read where [`Upload::takes`] it.
    Write(Upload),
}

impl Granted {
    /// The method it is used with.
    #[must_use]
    pub const fn method(&self) -> LinkMethod {
        match self {
            Self::Read => LinkMethod::Get,
            Self::Write(_) => LinkMethod::Put,
        }
    }
}

/// What makes the grants of one route and checks them, by a key and a
/// clock. Its `Debug` shows the route and no key.
pub struct Grants<C> {
    key: SharedKey,
    route: String,
    clock: C,
}

impl<C> fmt::Debug for Grants<C> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Grants")
            .field("route", &self.route)
            .finish_non_exhaustive()
    }
}

impl<C> Grants<C> {
    /// The grants of `route`, signed with `key` and timed by `clock`.
    ///
    /// `route` is any name that tells this directory from every other whose
    /// grants the same key signs: a grant for one opens nothing in another.
    ///
    /// # Errors
    ///
    /// [`GrantError::Key`] where the key is shorter than
    /// [`FEWEST_KEY_BYTES`].
    pub fn new(key: SharedKey, route: impl Into<String>, clock: C) -> Result<Self, GrantError> {
        if key.secret().expose().len() < FEWEST_KEY_BYTES {
            return Err(GrantError::Key);
        }
        Ok(Self {
            key,
            route: route.into(),
            clock,
        })
    }
}

impl<C: Clock> Grants<C> {
    /// A grant of `granted` on the file at `path`, for as long as `held`
    /// says, and the second it expires at.
    ///
    /// It is a credential until then, and cannot be taken back but by a new
    /// key.
    ///
    /// # Errors
    ///
    /// [`LinkErrorKind::MediaType`] where an upload's media type is not one
    /// in printable ASCII, and [`LinkErrorKind::Path`] where the path is so
    /// long that the grant is over [`MOST_GRANT_BYTES`].
    pub fn grant(
        &self,
        granted: &Granted,
        path: &Below,
        held: Lifetime,
    ) -> Result<(Secret<String>, i64), LinkError> {
        let expires = whole_second(self.clock.now()).saturating_add(i64::from(held.seconds()));
        let mut claims = Claims::new()
            .text("aud", &self.route)
            .number("exp", expires)
            .text("htm", granted.method().as_str())
            .text("path", path.as_str());
        if let Granted::Write(upload) = granted {
            claims = claims
                .text("media", &media_type(upload.media_type())?)
                .number("most", i64::try_from(upload.most()).unwrap_or(i64::MAX));
            if let Some(sha256) = upload.checksum() {
                claims = claims.text("sha256", &encode_base64url(sha256));
            }
        }
        // No claim is named twice, so they are written.
        let claims = claims.written().unwrap_or_default();
        let input = signing_input(HEADER.as_bytes(), claims.as_bytes());
        let signature = hmac(&self.key, Hash::Sha256, input.as_bytes());
        let grant = compact(&input, &signature);
        if grant.len() > MOST_GRANT_BYTES {
            return Err(LinkError::new(LinkErrorKind::Path, "it is too long"));
        }
        Ok((Secret::new(grant), expires))
    }

    /// What `grant` lets the client do that asked for the file at `path`
    /// with `method`.
    ///
    /// The signature is compared in constant time, and before anything the
    /// grant says is read. `path` is the one the route goes on to open:
    /// read by [`Below`] from what the request's path decodes to, so that
    /// two spellings of a path are one here and on the disk.
    ///
    /// # Errors
    ///
    /// The first of [`GrantError::Malformed`], [`GrantError::Forged`],
    /// [`GrantError::Route`], [`GrantError::Expired`],
    /// [`GrantError::Method`] and [`GrantError::Path`] that holds. A client
    /// is told `403` for each, and which is for the program's own log.
    pub fn check(&self, grant: &str, method: &str, path: &Below) -> Result<Granted, GrantError> {
        let read = Compact::read_within(grant, MOST_GRANT_BYTES);
        let token = read.map_err(|_| GrantError::Malformed)?;
        let algorithm = token.algorithm(&[Algorithm::HmacSha256]);
        if algorithm.is_err() || token.member("typ") != Some(TYPE) {
            return Err(GrantError::Malformed);
        }
        let signed = token.signing_input().as_bytes();
        if !hmac_holds(&self.key, Hash::Sha256, signed, token.signature()) {
            return Err(GrantError::Forged);
        }
        let claims = token.unverified_claims();
        let claims = claims.map_err(|_| GrantError::Malformed)?;
        let text = |name: &str| claims.get(name).and_then(Value::as_str);
        if text("aud") != Some(self.route.as_str()) {
            return Err(GrantError::Route);
        }
        let expires = claims.get("exp").and_then(Value::as_i64);
        if whole_second(self.clock.now()) >= expires.ok_or(GrantError::Malformed)? {
            return Err(GrantError::Expired);
        }
        if text("htm") != Some(method) {
            return Err(GrantError::Method);
        }
        if text("path") != Some(path.as_str()) {
            return Err(GrantError::Path);
        }
        if method == LinkMethod::Get.as_str() {
            return Ok(Granted::Read);
        }
        if method != LinkMethod::Put.as_str() {
            return Err(GrantError::Method);
        }
        let most = claims.get("most").and_then(Value::as_u64);
        let (Some(media_type), Some(most)) = (text("media"), most) else {
            return Err(GrantError::Malformed);
        };
        let upload = Upload::new(media_type, most);
        let Some(sha256) = text("sha256") else {
            return Ok(Granted::Write(upload));
        };
        let sha256 = decode_base64url(sha256).and_then(|bytes| bytes.try_into().ok());
        let sha256 = sha256.ok_or(GrantError::Malformed)?;
        Ok(Granted::Write(upload.sha256(sha256)))
    }
}

/// `written` as RFC 9110 writes a media type, where a header carries it as
/// it is: in printable ASCII, and no longer than one that is read, as what
/// an upload is sent as is held to it.
fn media_type(written: &str) -> Result<String, LinkError> {
    MediaType::parse(written)
        .map(|read| read.to_string())
        .filter(|written| written.bytes().all(|byte| (b' '..=b'~').contains(&byte)))
        .filter(|written| MediaType::parse(written).is_some())
        .ok_or_else(|| LinkError::new(LinkErrorKind::MediaType, ""))
}

impl Upload {
    /// Takes `contents`, sent as `sent_as`, the request's `Content-Type`
    /// where it has one: whether they are what the upload is held to.
    ///
    /// A route reads one byte more of a body than [`most`](Self::most) before
    /// it asks, where there is one: a body that is longer is then refused, and
    /// not kept as its first bytes, and no more of it is held.
    ///
    /// # Errors
    ///
    /// The first of [`UploadError::TooLarge`], [`UploadError::MediaType`]
    /// and [`UploadError::Checksum`] that holds.
    pub fn takes(&self, sent_as: Option<&str>, contents: &[u8]) -> Result<(), UploadError> {
        let mut receiving = Receiving::of(self);
        receiving.take(contents)?;
        self.sent_as(sent_as)?;
        receiving.ended()
    }

    /// The same, of an upload whose bytes come a piece at a time, said to be
    /// `sent_as`: what holds each piece to it, so that a file is never held
    /// whole and no more of one is read than it may have.
    ///
    /// # Errors
    ///
    /// [`UploadError::MediaType`] where it was not sent as its media type.
    pub fn receiving(&self, sent_as: Option<&str>) -> Result<Receiving, UploadError> {
        self.sent_as(sent_as)?;
        Ok(Receiving::of(self))
    }

    /// Whether `sent_as` is its media type.
    fn sent_as(&self, sent_as: Option<&str>) -> Result<(), UploadError> {
        let sent_as = sent_as.and_then(MediaType::parse);
        if sent_as.is_none() || sent_as != MediaType::parse(self.media_type()) {
            return Err(UploadError::MediaType);
        }
        Ok(())
    }
}

/// An upload under way, held to its size and its checksum as its bytes come:
/// what [`Upload::receiving`] answers.
#[derive(Debug)]
pub struct Receiving {
    /// How many bytes more it may have.
    left: u64,
    /// The SHA-256 of the bytes it is held to.
    wanted: Option<[u8; 32]>,
    digesting: Digesting,
}

impl Receiving {
    /// None of the bytes of `upload` yet.
    fn of(upload: &Upload) -> Self {
        Self {
            left: upload.most(),
            wanted: upload.checksum().copied(),
            digesting: Digesting::new(),
        }
    }

    /// Takes the bytes that come next.
    ///
    /// # Errors
    ///
    /// [`UploadError::TooLarge`] where they are more than it may have.
    pub fn take(&mut self, piece: &[u8]) -> Result<(), UploadError> {
        let length = u64::try_from(piece.len()).unwrap_or(u64::MAX);
        self.left = self.left.checked_sub(length).ok_or(UploadError::TooLarge)?;
        self.digesting.take(piece);
        Ok(())
    }

    /// Whether the bytes, once all of them came, are those it is held to.
    ///
    /// # Errors
    ///
    /// [`UploadError::Checksum`] where its checksum is of others.
    pub fn ended(self) -> Result<(), UploadError> {
        let digest = self.digesting.digest();
        if self
            .wanted
            .is_some_and(|wanted| wanted != *digest.as_bytes())
        {
            return Err(UploadError::Checksum);
        }
        Ok(())
    }
}

/// The links to the files of a directory that a signed route serves below a
/// URL.
///
/// A link is the route's URL, the file's path and its grant in the query,
/// under [`PARAMETER`]. The route checks it with the same [`Grants`].
#[derive(Debug)]
pub struct GrantedLinks<C> {
    base: String,
    grants: Grants<C>,
}

impl<C> GrantedLinks<C> {
    /// The links below `base`, the URL the route is served at, each carrying
    /// a grant of `grants`.
    #[must_use]
    pub fn new(base: &Base, grants: Grants<C>) -> Self {
        Self {
            base: base.as_str().trim_end_matches('/').to_owned(),
            grants,
        }
    }

    /// The grants its links carry, for the route that checks them.
    #[must_use]
    pub const fn grants(&self) -> &Grants<C> {
        &self.grants
    }
}

impl<C: Clock> GrantedLinks<C> {
    /// The link that does what is `granted` to the file at `path`.
    fn link(
        &self,
        granted: &Granted,
        path: &Below,
        held: Lifetime,
    ) -> Result<SignedLink, LinkError> {
        let (grant, expires) = self.grants.grant(granted, path, held)?;
        let mut url = self.base.clone();
        for segment in path.segments() {
            url.push('/');
            url.push_str(&percent::encode(segment.as_bytes(), Kept::UNRESERVED));
        }
        url.extend(["?", PARAMETER, "=", grant.expose()]);
        let headers = match granted {
            Granted::Read => Vec::new(),
            Granted::Write(upload) => vec![(CONTENT_TYPE, media_type(upload.media_type())?)],
        };
        let url = Secret::new(url);
        Ok(SignedLink::new(granted.method(), url, headers, expires))
    }
}

impl<C: Clock> SignedReads for GrantedLinks<C> {
    fn read_link(&self, path: &Below, held: Lifetime) -> Result<SignedLink, LinkError> {
        self.link(&Granted::Read, path, held)
    }
}

impl<C: Clock> SignedUploads for GrantedLinks<C> {
    fn upload(
        &self,
        path: &Below,
        upload: &Upload,
        held: Lifetime,
    ) -> Result<SignedUpload, LinkError> {
        self.link(&Granted::Write(upload.clone()), path, held)
            .map(SignedUpload::Link)
    }
}

/// Why a grant is not taken, or its key is not one. It holds nothing of the
/// grant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum GrantError {
    /// The key is shorter than [`FEWEST_KEY_BYTES`].
    Key,
    /// The text is no grant.
    Malformed,
    /// The signature is not the key's: the grant was changed, or signed
    /// with another key.
    Forged,
    /// It is a grant for another route.
    Route,
    /// It holds no more.
    Expired,
    /// It grants another method.
    Method,
    /// It grants another file.
    Path,
}

impl GrantError {
    /// The error's kind, in `snake_case`: the same in every language.
    #[must_use]
    pub const fn kind(self) -> &'static str {
        match self {
            Self::Key => "bad_key",
            Self::Malformed => "malformed",
            Self::Forged => "forged",
            Self::Route => "other_route",
            Self::Expired => "expired",
            Self::Method => "other_method",
            Self::Path => "other_path",
        }
    }
}

impl fmt::Display for GrantError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Key => "a key that signs grants has at least 32 bytes",
            Self::Malformed => "the text is no grant",
            Self::Forged => "the grant is not signed with this key",
            Self::Route => "the grant is for another route",
            Self::Expired => "the grant has expired",
            Self::Method => "the grant is for another method",
            Self::Path => "the grant is for another file",
        })
    }
}

impl std::error::Error for GrantError {}

/// Why the bytes a client sent are not what its upload is held to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum UploadError {
    /// They are more than [`Upload::most`].
    TooLarge,
    /// They were sent as another media type, or as none.
    MediaType,
    /// They are not the bytes the checksum is of.
    Checksum,
}

impl UploadError {
    /// The error's kind, in `snake_case`: the same in every language.
    #[must_use]
    pub const fn kind(self) -> &'static str {
        match self {
            Self::TooLarge => "too_large",
            Self::MediaType => "other_media_type",
            Self::Checksum => "checksum",
        }
    }
}

impl fmt::Display for UploadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::TooLarge => "the upload is larger than it may be",
            Self::MediaType => "the upload was not sent as the media type it is held to",
            Self::Checksum => "the upload is not the bytes its checksum is of",
        })
    }
}

impl std::error::Error for UploadError {}

#[cfg(test)]
mod tests;
