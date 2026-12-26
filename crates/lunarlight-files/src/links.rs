//! A link by which a client reads or writes one file without passing the
//! bytes through the program: what signs one, and what it holds the client
//! to.
//!
//! What a store can hold a client to differs, and a link that says more
//! than the store checks is a bound nobody keeps. So there is a port for
//! each promise, and an implementation has only the ones its store keeps:
//! to ask a store for one it does not keep does not compile.

use std::fmt;
use std::time::Duration;

use lunarlight_secret::Secret;
use lunarlight_secret::withheld::Quoted;

use crate::Below;

lunarlight_port::port! {
    /// Signs links that read one file.
    ///
    /// Nothing is asked of the store, so a link to a file that is not there
    /// is made as any other, and answers that it is not when it is followed.
    pub trait SignedReads: Sync {
        /// A link that reads the file at `path`, and that alone, for as
        /// long as `held` says.
        ///
        /// # Errors
        ///
        /// [`LinkErrorKind::Path`] where the store takes no such name, and
        /// [`LinkErrorKind::Refused`] where the link cannot be signed.
        fn read_link(&self, path: &Below, held: Lifetime) -> Result<SignedLink, LinkError> => read_link_erased;
    }
    /// [`SignedReads`] as a trait object: every `SignedReads` is one.
    pub trait DynSignedReads;
}

lunarlight_port::port! {
    /// Signs uploads of one file that are held to a size, a media type and,
    /// where the caller names one, a checksum, each by whoever takes the
    /// bytes.
    pub trait SignedUploads: Sync {
        /// What a client writes the file at `path` by, and that alone,
        /// within what `upload` says and for as long as `held` does.
        ///
        /// It may be used as often as the client likes until it expires,
        /// each time in place of the file before.
        ///
        /// # Errors
        ///
        /// [`LinkErrorKind::Path`] where the store takes no such name,
        /// [`LinkErrorKind::MediaType`] where the upload's is none, and
        /// [`LinkErrorKind::Refused`] where it cannot be signed.
        fn upload(&self, path: &Below, upload: &Upload, held: Lifetime) -> Result<SignedUpload, LinkError> => upload_erased;
    }
    /// [`SignedUploads`] as a trait object: every `SignedUploads` is one.
    pub trait DynSignedUploads;
}

lunarlight_port::port! {
    /// Signs links that write one file of any size.
    ///
    /// The store holds a client to the file, the media type and the time,
    /// and to nothing else: whoever has the link writes as many bytes as
    /// the store takes in one request, at the cost of whoever pays for it.
    /// [`SignedUploads`] is held to a size.
    pub trait UnboundedUploads: Sync {
        /// A link that writes the file at `path`, and that alone, kept as
        /// `media_type`, for as long as `held` says.
        ///
        /// # Errors
        ///
        /// As [`SignedUploads::upload`].
        fn unbounded_upload(&self, path: &Below, media_type: &str, held: Lifetime) -> Result<SignedLink, LinkError> => unbounded_upload_erased;
    }
    /// [`UnboundedUploads`] as a trait object: every `UnboundedUploads` is
    /// one.
    pub trait DynUnboundedUploads;
}

/// How long a link holds, in whole seconds.
///
/// A link cannot be taken back, so it is for as long as its use takes, a
/// few minutes for most, and never for longer than [`MOST`](Self::MOST).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Lifetime(u32);

impl Lifetime {
    /// The most whole seconds a link holds: seven days, which is as long as
    /// S3 and R2 honour one.
    pub const MOST_SECONDS: u32 = 604_800;

    /// The longest a link holds.
    pub const MOST: Duration = Duration::from_hours(168);

    /// As long as `lasts`, the part of a second left out.
    ///
    /// # Errors
    ///
    /// [`LinkErrorKind::Lifetime`] where that is under a second, or over
    /// [`MOST`](Self::MOST).
    pub fn new(lasts: Duration) -> Result<Self, LinkError> {
        u32::try_from(lasts.as_secs())
            .ok()
            .filter(|seconds| *seconds > 0 && lasts <= Self::MOST)
            .map(Self)
            .ok_or_else(|| LinkError::new(LinkErrorKind::Lifetime, ""))
    }

    /// How many seconds that is.
    #[must_use]
    pub const fn seconds(self) -> u32 {
        self.0
    }
}

/// What an upload is held to.
///
/// The size and the checksum are of the bytes. The media type is not: it is
/// what the client has to say, and what the file is kept as, and says
/// nothing of what the bytes are. A program that serves the file again
/// serves a stranger's bytes under it, and reads them before it trusts them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Upload {
    media_type: String,
    most: u64,
    sha256: Option<[u8; 32]>,
}

impl Upload {
    /// At most `most` bytes, sent as `media_type`.
    #[must_use]
    pub fn new(media_type: impl Into<String>, most: u64) -> Self {
        Self {
            media_type: media_type.into(),
            most,
            sha256: None,
        }
    }

    /// The same, of the bytes `sha256` is the SHA-256 of and no others.
    #[must_use]
    pub fn sha256(self, sha256: [u8; 32]) -> Self {
        Self {
            sha256: Some(sha256),
            ..self
        }
    }

    /// The media type the client sends them as.
    #[must_use]
    pub fn media_type(&self) -> &str {
        &self.media_type
    }

    /// The most bytes taken.
    #[must_use]
    pub const fn most(&self) -> u64 {
        self.most
    }

    /// The SHA-256 of the bytes, where they are held to one.
    #[must_use]
    pub const fn checksum(&self) -> Option<&[u8; 32]> {
        self.sha256.as_ref()
    }
}

/// How a [`SignedLink`] is asked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LinkMethod {
    /// With a `GET`, which reads the file.
    Get,
    /// With a `PUT` whose body is the file.
    Put,
}

impl LinkMethod {
    /// The method as a request writes it.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Get => "GET",
            Self::Put => "PUT",
        }
    }
}

/// A URL that does one thing to one file until it expires.
///
/// Whoever has the URL has the right, so it is a secret: its `Debug` shows
/// `[REDACTED]`, and it is handed on through `url().expose()`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SignedLink {
    method: LinkMethod,
    url: Secret<String>,
    headers: Vec<(&'static str, String)>,
    expires: i64,
}

impl SignedLink {
    /// The link `url`, asked with `method` and with each of `headers` as it
    /// is, that expires at the second `expires` from 1970.
    #[must_use]
    pub const fn new(
        method: LinkMethod,
        url: Secret<String>,
        headers: Vec<(&'static str, String)>,
        expires: i64,
    ) -> Self {
        Self {
            method,
            url,
            headers,
            expires,
        }
    }

    /// How it is asked.
    #[must_use]
    pub const fn method(&self) -> LinkMethod {
        self.method
    }

    /// The URL, a credential until it expires.
    #[must_use]
    pub const fn url(&self) -> &Secret<String> {
        &self.url
    }

    /// The headers the client sends, each as it is: a request without one,
    /// or with another value, is refused.
    #[must_use]
    pub fn headers(&self) -> &[(&'static str, String)] {
        &self.headers
    }

    /// The first second it no more holds at, counted from 1970.
    #[must_use]
    pub const fn expires(&self) -> i64 {
        self.expires
    }
}

/// A form that writes one file until it expires, posted as
/// `multipart/form-data`: its fields in their order, and then the file.
///
/// Its fields are its signature and what it is over, so each is a secret,
/// handed on through `expose`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SignedForm {
    url: String,
    fields: Vec<(&'static str, Secret<String>)>,
    file: &'static str,
    expires: i64,
}

impl SignedForm {
    /// The form posted to `url` with `fields` and, after them, the file in
    /// the field `file`, that expires at the second `expires` from 1970.
    #[must_use]
    pub const fn new(
        url: String,
        fields: Vec<(&'static str, Secret<String>)>,
        file: &'static str,
        expires: i64,
    ) -> Self {
        Self {
            url,
            fields,
            file,
            expires,
        }
    }

    /// Where it is posted, which is no secret.
    #[must_use]
    pub fn url(&self) -> &str {
        &self.url
    }

    /// The fields written before the file, in their order.
    #[must_use]
    pub fn fields(&self) -> &[(&'static str, Secret<String>)] {
        &self.fields
    }

    /// The name of the field the file is in, the last of the form.
    #[must_use]
    pub const fn file(&self) -> &'static str {
        self.file
    }

    /// The first second it no more holds at, counted from 1970.
    #[must_use]
    pub const fn expires(&self) -> i64 {
        self.expires
    }
}

/// What a client writes a file by, as the store that takes it asks for one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SignedUpload {
    /// A `PUT` of the bytes, for a route that holds them to their bounds
    /// itself.
    Link(SignedLink),
    /// A form with the file in it, which is what S3 bounds a size by.
    Form(SignedForm),
}

/// Why a link was not made.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum LinkErrorKind {
    /// It is asked to hold for under a second, or for over
    /// [`Lifetime::MOST`].
    Lifetime,
    /// The path is not one the store takes as a name in a link.
    Path,
    /// The media type of an upload is none a header carries.
    MediaType,
    /// The link cannot be signed: the store's address and the key do not
    /// fit each other, say.
    Refused,
}

impl LinkErrorKind {
    /// The kind's name, in `snake_case`: the same in every language.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Lifetime => "bad_lifetime",
            Self::Path => "bad_path",
            Self::MediaType => "bad_media_type",
            Self::Refused => "refused",
        }
    }
}

/// Why a link was not made: the reason, and what the signer said, without
/// any credential it quoted. It names no file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkError {
    reason: LinkErrorKind,
    detail: Quoted,
}

impl LinkError {
    /// A link was not made for `reason`, the signer saying `detail`, which
    /// may be empty.
    #[must_use]
    pub fn new(reason: LinkErrorKind, detail: impl fmt::Display) -> Self {
        Self {
            reason,
            detail: Quoted::new(detail),
        }
    }

    /// Why.
    #[must_use]
    pub const fn reason(&self) -> LinkErrorKind {
        self.reason
    }

    /// The error's kind, in `snake_case`: the name of its reason.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        self.reason.name()
    }

    /// What the signer said; empty where it said nothing.
    #[must_use]
    pub fn detail(&self) -> &str {
        self.detail.as_str()
    }
}

impl fmt::Display for LinkError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let said = match self.reason {
            LinkErrorKind::Lifetime => "a link holds for at least a second and at most seven days",
            LinkErrorKind::Path => "the path is not a name the store takes in a link",
            LinkErrorKind::MediaType => {
                "the media type of the upload is not one, such as `image/png`, in printable ASCII"
            }
            LinkErrorKind::Refused => "the link cannot be signed",
        };
        f.write_str(said)?;
        if !self.detail().is_empty() {
            write!(f, ": {}", self.detail)?;
        }
        Ok(())
    }
}

impl std::error::Error for LinkError {}

#[cfg(test)]
mod tests;
