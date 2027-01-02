//! What a file is, as it is and packed beforehand, and which of the two a
//! request is answered with.

use std::borrow::Cow;
use std::collections::BTreeSet;
use std::fmt;
use std::ops::Range;
use std::sync::{Arc, OnceLock};

use lunarlight_crypto::Digest;
use lunarlight_http::coding::{self, IDENTITY};
use lunarlight_http::{EntityTag, Revision};
use serde::{Deserialize, Serialize};

use crate::answer::Kept;
use crate::error::{Error, Kind};

/// How a gzip that packs with deflate begins (RFC 1952, section 2.3).
const GZIP_START: [u8; 3] = [0x1f, 0x8b, 8];

/// A coding a file is packed in beforehand, by whoever builds the app: none
/// is made while a request waits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[non_exhaustive]
pub enum Coding {
    /// Brotli (RFC 7932), which packs a script and a module the smallest.
    #[serde(rename = "br")]
    Brotli,
    /// Gzip (RFC 1952), which every client reads.
    #[serde(rename = "gzip")]
    Gzip,
}

impl Coding {
    /// Every coding, the one answered first where a client likes several
    /// alike.
    pub const ALL: [Self; 2] = [Self::Brotli, Self::Gzip];

    /// Its name, as `Accept-Encoding` and `Content-Encoding` write it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Brotli => "br",
            Self::Gzip => coding::GZIP,
        }
    }
}

/// The bytes of a file in one form, and their entity tag.
///
/// The tag is the SHA-256 of the bytes, worked out and written the first time
/// it is asked for and then kept. An app that is built again for each request, as
/// on a host that makes an instance for each, so hashes the one file it
/// answers with and not every file it has; one read from a list hashes none.
///
/// Bytes the program holds for as long as it runs are kept where they are.
/// Others are moved behind an [`Arc`] once, as the app is built, so that each
/// answer shares them and none copies them.
#[derive(Clone)]
pub(crate) struct Form {
    bytes: Bytes,
    version: OnceLock<Version>,
}

/// What a [`Form`]'s tag makes of it: the version conditions are weighed
/// against, and the tag as an answer's `ETag` writes it, lent to each.
#[derive(Clone)]
struct Version {
    revision: Revision,
    etag: String,
}

impl From<EntityTag> for Version {
    fn from(tag: EntityTag) -> Self {
        Self {
            etag: tag.to_string(),
            revision: Revision::new().tagged(tag),
        }
    }
}

/// The bytes of a [`Form`].
#[derive(Clone)]
enum Bytes {
    Lasting(&'static [u8]),
    Shared(Arc<[u8]>),
}

impl From<Cow<'static, [u8]>> for Bytes {
    fn from(bytes: Cow<'static, [u8]>) -> Self {
        match bytes {
            Cow::Borrowed(bytes) => Self::Lasting(bytes),
            Cow::Owned(bytes) => Self::Shared(Arc::from(bytes)),
        }
    }
}

impl Form {
    /// The form of `bytes`.
    pub(crate) fn new(bytes: impl Into<Cow<'static, [u8]>>) -> Self {
        Self {
            bytes: Bytes::from(bytes.into()),
            version: OnceLock::new(),
        }
    }

    /// The form of `bytes`, whose tag is known to be `tag`.
    pub(crate) fn tagged(bytes: Cow<'static, [u8]>, tag: EntityTag) -> Self {
        Self {
            bytes: Bytes::from(bytes),
            version: OnceLock::from(Version::from(tag)),
        }
    }

    /// The bytes.
    pub(crate) fn bytes(&self) -> &[u8] {
        match &self.bytes {
            Bytes::Lasting(bytes) => bytes,
            Bytes::Shared(bytes) => bytes,
        }
    }

    /// The bytes of `range`, as an answer keeps them: shared, and copied by
    /// nothing.
    pub(crate) fn kept(&self, range: Range<usize>) -> Kept {
        match &self.bytes {
            Bytes::Lasting(bytes) => Kept::Lasting(bytes.get(range).unwrap_or_default()),
            Bytes::Shared(bytes) => Kept::Shared {
                bytes: Arc::clone(bytes),
                range,
            },
        }
    }

    /// The version it is, by its tag alone.
    pub(crate) fn revision(&self) -> &Revision {
        &self.version().revision
    }

    /// Its tag as an `ETag` writes it, strong: two forms of one tag are the
    /// same bytes.
    pub(crate) fn etag(&self) -> &str {
        &self.version().etag
    }

    fn version(&self) -> &Version {
        self.version.get_or_init(|| {
            Version::from(EntityTag::of_sha256(Digest::of(self.bytes()).as_bytes()))
        })
    }

    /// How many bytes there are.
    pub(crate) fn length(&self) -> u64 {
        u64::try_from(self.bytes().len()).unwrap_or(u64::MAX)
    }
}

/// How many bytes there are, and none of them: an app's module is a few
/// million.
impl fmt::Debug for Form {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Form")
            .field("bytes", &self.bytes().len())
            .finish_non_exhaustive()
    }
}

/// A file as it is, and in each coding it was packed in beforehand.
#[derive(Debug, Clone)]
pub(crate) struct Content {
    pub(crate) plain: Form,
    pub(crate) packed: Vec<(Coding, Form)>,
}

impl Content {
    /// The content of `plain`, packed in nothing.
    pub(crate) const fn new(plain: Form) -> Self {
        Self {
            plain,
            packed: Vec::new(),
        }
    }

    /// The same content, packed in `coding` beforehand as `bytes`.
    pub(crate) fn packed(mut self, coding: Coding, bytes: impl Into<Cow<'static, [u8]>>) -> Self {
        self.packed.push((coding, Form::new(bytes)));
        self
    }

    /// Whether what each coding holds can be the file, which `subject`
    /// names.
    ///
    /// A gzip says how long what it holds is, so one of another file, or of
    /// an earlier build, is mostly found here without being read out. A
    /// brotli says nothing of the kind.
    ///
    /// # Errors
    ///
    /// [`Kind::Repeated`] where a coding is given twice, and
    /// [`Kind::Packed`] where the gzip is none, or is of another length.
    pub(crate) fn check(&self, subject: &str) -> Result<(), Error> {
        let codings: BTreeSet<Coding> = self.packed.iter().map(|(coding, _)| *coding).collect();
        if codings.len() < self.packed.len() {
            return Err(Error::new(Kind::Repeated, subject));
        }
        let gzip = self.form(Coding::Gzip);
        if gzip.is_some_and(|gzip| !is_gzip_of(gzip.bytes(), self.plain.length())) {
            return Err(Error::new(Kind::Packed, subject));
        }
        Ok(())
    }

    /// The form packed in `coding`, where there is one.
    fn form(&self, coding: Coding) -> Option<&Form> {
        let form = self.packed.iter().find(|(held, _)| *held == coding);
        form.map(|(_, form)| form)
    }

    /// The form a request whose `Accept-Encoding` is `accepted` is answered
    /// with, and the coding it is packed in: the one the client weighs most,
    /// the first of [`Coding::ALL`] where it weighs several alike.
    ///
    /// A client that takes none of them, not even the file as it is, is
    /// answered with that all the same, as RFC 9110, section 12.5.3, lets a
    /// server do: a page that says nothing helps nobody.
    pub(crate) fn chosen(&self, accepted: Option<&str>) -> (Option<Coding>, &Form) {
        let packed = Coding::ALL
            .into_iter()
            .filter(|coding| self.form(*coding).is_some());
        let offered: Vec<&str> = packed.map(Coding::name).chain([IDENTITY]).collect();
        let name = coding::choose(accepted, &offered);
        let coding = Coding::ALL
            .into_iter()
            .find(|coding| Some(coding.name()) == name);
        let form = coding.and_then(|coding| self.form(coding));
        form.map_or((None, &self.plain), |form| (coding, form))
    }
}

/// Whether `gzip` begins as one and says at its end that it holds `length`
/// bytes, counted modulo 2³² (RFC 1952, section 2.3.1).
fn is_gzip_of(gzip: &[u8], length: u64) -> bool {
    let said = gzip.last_chunk().map(|size| u32::from_le_bytes(*size));
    gzip.starts_with(&GZIP_START) && said.map(u64::from) == Some(length & u64::from(u32::MAX))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn content(packed: &[(Coding, &'static [u8])]) -> Content {
        let mut content = Content::new(Form::new(&b"plain"[..]));
        content.packed = packed
            .iter()
            .map(|(coding, bytes)| (*coding, Form::new(*bytes)))
            .collect();
        content
    }

    /// The bytes and the coding a client that says `accepted` is given.
    fn given(content: &Content, accepted: Option<&str>) -> (Option<Coding>, Vec<u8>) {
        let (coding, form) = content.chosen(accepted);
        (coding, form.bytes().to_vec())
    }

    #[test]
    fn a_client_is_given_the_coding_it_likes_best() {
        let both = content(&[(Coding::Gzip, b"gz"), (Coding::Brotli, b"br")]);
        let br = (Some(Coding::Brotli), b"br".to_vec());
        let gzip = (Some(Coding::Gzip), b"gz".to_vec());
        let plain = (None, b"plain".to_vec());
        assert_eq!(given(&both, Some("gzip, br")), br);
        assert_eq!(given(&both, Some("gzip, br;q=0.5")), gzip);
        assert_eq!(given(&both, Some("zstd")), plain);
        assert_eq!(given(&both, None), plain);
        assert_eq!(given(&both, Some("*;q=0")), plain);
        let one = content(&[(Coding::Gzip, b"gz")]);
        assert_eq!(given(&one, Some("br, gzip;q=0.1")), gzip);
    }

    #[test]
    fn a_tag_is_the_digest_of_the_bytes_that_are_sent() {
        let form = Form::new(&b"plain"[..]);
        let digest = Digest::of(b"plain");
        let tag = EntityTag::of_sha256(digest.as_bytes());
        assert_eq!(form.etag(), tag.to_string());
        assert_eq!(form.revision().tag(), Some(&tag));
        assert_eq!(form.length(), 5);
        let known = EntityTag::of_sha256(&[7; 32]);
        let told = Form::tagged(Cow::Borrowed(b"plain"), known.clone());
        assert_eq!(told.etag(), known.to_string());
        assert_eq!(told.bytes(), b"plain");
        assert_eq!(format!("{form:?}"), "Form { bytes: 5, .. }");
    }

    #[test]
    fn a_form_keeps_its_bytes_where_they_are_and_shares_them() {
        let lasting = Form::new(&b"plain"[..]);
        assert_eq!(lasting.kept(1..3), Kept::Lasting(b"la"));
        assert_eq!(lasting.kept(4..9), Kept::Lasting(b""));
        let own = Form::new(b"plain".to_vec());
        assert_eq!(own.bytes(), b"plain");
        let shared = |form: &Form, range| match form.kept(range) {
            Kept::Shared { bytes, range } => Some((bytes, range)),
            Kept::Lasting(_) => None,
        };
        assert_eq!(shared(&lasting, 1..3), None);
        let (bytes, range) = shared(&own, 1..3).unwrap();
        assert_eq!((&*bytes, range), (&b"plain"[..], 1..3));
        let (again, _) = shared(&own, 0..5).unwrap();
        assert!(Arc::ptr_eq(&bytes, &again));
    }

    #[test]
    fn a_gzip_is_one_of_the_file_s_length() {
        let packed = lunarlight_gzip::write(b"plain");
        assert!(is_gzip_of(&packed, 5));
        assert!(!is_gzip_of(&packed, 6));
        assert!(is_gzip_of(&packed, (1 << 32) + 5));
        assert!(!is_gzip_of(b"\x1f\x8b\x07\x05\0\0\0", 5));
        assert!(!is_gzip_of(b"", 0));
        assert_eq!(content(&[(Coding::Brotli, b"br")]).check("/a.js"), Ok(()));
        let mut good = content(&[]);
        good.packed.push((Coding::Gzip, Form::new(packed)));
        assert_eq!(good.check("/a.js"), Ok(()));
        let bad = content(&[(Coding::Gzip, b"gz")]).check("/a.js");
        assert_eq!(bad, Err(Error::new(Kind::Packed, "/a.js")));
        let twice = content(&[(Coding::Brotli, b"br"), (Coding::Brotli, b"br")]);
        let refused = Err(Error::new(Kind::Repeated, "/a.js"));
        assert_eq!(twice.check("/a.js"), refused);
    }

    #[test]
    fn a_coding_is_named_as_its_header_writes_it() {
        assert_eq!(Coding::ALL.map(Coding::name), ["br", "gzip"]);
    }
}
