//! The right to one object of a bucket for a time, signed with the bucket's
//! keys and asked of no one.

use std::fmt;

use lunarlight_aws::s3::{self, FILE_FIELD, S3Error, S3Kind};
use lunarlight_aws::{Presign, Signer};
use lunarlight_clock::{Clock, whole_second};
use lunarlight_files::{
    Below, Lifetime, LinkError, LinkErrorKind, LinkMethod, ObjectsError, SignedForm, SignedLink,
    SignedReads, SignedUpload, SignedUploads, UnboundedUploads, Upload,
};
use lunarlight_http::Request;
use lunarlight_http::base::origin_of;
use lunarlight_secret::Secret;

use crate::{Bucket, Credentials};

/// The domain of R2's S3 API, below which each account is a host.
const R2: &str = ".r2.cloudflarestorage.com";

/// The header a presigned `PUT` signs its media type in.
const CONTENT_TYPE: &str = "Content-Type";

/// What signs links to a bucket's objects, whichever service holds them.
struct Links<C> {
    bucket: s3::Bucket,
    signer: Signer,
    within: Option<Below>,
    clock: C,
}

impl<C> Links<C> {
    fn new(bucket: &Bucket, credentials: Credentials, clock: C) -> Result<Self, ObjectsError> {
        let endpoint = bucket.reached()?;
        Ok(Self {
            bucket: s3::Bucket::new(&bucket.name, &endpoint).map_err(ObjectsError::refused)?,
            signer: bucket.signer(credentials)?,
            within: None,
            clock,
        })
    }

    fn within(self, prefix: Below) -> Self {
        Self {
            within: Some(prefix),
            ..self
        }
    }

    /// The key of the file at `path`: its text, below the prefix where
    /// there is one. A [`Below`] holds no `.` and no `..`, and the key is
    /// escaped as it stands, so no spelling of a path is a key elsewhere.
    fn key(&self, path: &Below) -> String {
        match &self.within {
            Some(prefix) => format!("{prefix}/{path}"),
            None => path.to_string(),
        }
    }

    /// Shown by the bucket, the region and the prefix; never the keys.
    fn shown(&self, name: &str, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct(name)
            .field("bucket", &self.bucket.name())
            .field("region", &self.signer.region())
            .field("within", &self.within.as_ref().map(Below::as_str))
            .finish_non_exhaustive()
    }
}

/// `error` as a link's.
fn unmade(error: &S3Error) -> LinkError {
    match error.reason() {
        S3Kind::Key => LinkError::new(LinkErrorKind::Path, ""),
        S3Kind::MediaType => LinkError::new(LinkErrorKind::MediaType, ""),
        _ => refused(error),
    }
}

/// A link the signer refused, in its words.
fn refused(error: impl fmt::Display) -> LinkError {
    LinkError::new(LinkErrorKind::Refused, error)
}

impl<C: Clock> Links<C> {
    /// `request`'s URL, presigned to be asked with `method` and `headers`.
    fn presigned(
        &self,
        request: Request,
        method: LinkMethod,
        headers: Vec<(&'static str, String)>,
        held: Lifetime,
    ) -> Result<SignedLink, LinkError> {
        let now = self.clock.now();
        // S3 signs no body in a URL: it is not there yet.
        let presign = Presign::new(held.seconds()).map_err(refused)?;
        let signed = self
            .signer
            .presign(request, now, presign.unsigned_payload())
            .map_err(refused)?;
        let url = Secret::new(signed.url.expose().as_str());
        let expires = whole_second(now).saturating_add(i64::from(held.seconds()));
        Ok(SignedLink::new(method, url, headers, expires))
    }

    fn read_link(&self, path: &Below, held: Lifetime) -> Result<SignedLink, LinkError> {
        let request = self.bucket.get(&self.key(path), 0);
        let request = request.map_err(|error| unmade(&error))?;
        self.presigned(request, LinkMethod::Get, Vec::new(), held)
    }

    fn put_link(
        &self,
        path: &Below,
        media_type: &str,
        held: Lifetime,
    ) -> Result<SignedLink, LinkError> {
        let request = self.bucket.put_as(&self.key(path), media_type);
        let request = request.map_err(|error| unmade(&error))?;
        // As the request writes it, which is what is signed.
        let sent_as = request.headers.get(CONTENT_TYPE);
        let sent_as = sent_as.map(|value| value.expose().to_string());
        let headers = vec![(CONTENT_TYPE, sent_as.unwrap_or_default())];
        self.presigned(request, LinkMethod::Put, headers, held)
    }
}

/// Links to the objects of a bucket of S3's, signed at `C`'s time.
///
/// It implements [`SignedReads`], [`SignedUploads`] and
/// [`UnboundedUploads`]. An upload held to its bounds is a form: S3 counts
/// the bytes and takes their SHA-256, and refuses what is over the one or
/// not the other. It is for S3 and for a service that takes S3's POST
/// Object as S3 does; R2 does not, and has [`R2Links`].
pub struct S3Links<C>(Links<C>);

impl<C> S3Links<C> {
    /// Links to the objects of `bucket`, signed with `credentials` at the
    /// time `clock` tells.
    ///
    /// Signed with temporary credentials, a link expires with them where
    /// that is sooner than it says.
    ///
    /// # Errors
    ///
    /// As [`S3Objects::new`](crate::S3Objects::new), and where the endpoint
    /// is R2's.
    pub fn new(bucket: &Bucket, credentials: Credentials, clock: C) -> Result<Self, ObjectsError> {
        let origin = bucket.endpoint.as_deref().and_then(origin_of);
        if origin.is_some_and(|origin| origin.ends_with(R2)) {
            return Err(ObjectsError::unsupported(
                "R2 takes no form that uploads an object",
            ));
        }
        Links::new(bucket, credentials, clock).map(Self)
    }

    /// The same, each path below `prefix`: no link it signs is for an
    /// object anywhere else in the bucket.
    #[must_use]
    pub fn within(self, prefix: Below) -> Self {
        Self(self.0.within(prefix))
    }
}

impl<C> fmt::Debug for S3Links<C> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.shown("S3Links", f)
    }
}

impl<C: Clock> SignedReads for S3Links<C> {
    fn read_link(&self, path: &Below, held: Lifetime) -> Result<SignedLink, LinkError> {
        self.0.read_link(path, held)
    }
}

impl<C: Clock> SignedUploads for S3Links<C> {
    fn upload(
        &self,
        path: &Below,
        upload: &Upload,
        held: Lifetime,
    ) -> Result<SignedUpload, LinkError> {
        let Links {
            bucket,
            signer,
            clock,
            ..
        } = &self.0;
        let form = bucket.upload(&self.0.key(path), upload.media_type(), upload.most());
        let mut form = form.map_err(|error| unmade(&error))?;
        if let Some(sha256) = upload.checksum() {
            form = form.sha256(*sha256);
        }
        let now = clock.now();
        let presign = Presign::new(held.seconds()).map_err(refused)?;
        let (url, fields) = form
            .form(signer, now, presign)
            .map_err(refused)?
            .into_parts();
        let fields = fields
            .into_iter()
            .map(|(name, value)| (name, Secret::new(value.expose().as_str())))
            .collect();
        let expires = whole_second(now).saturating_add(i64::from(held.seconds()));
        let form = SignedForm::new(url, fields, FILE_FIELD, expires);
        Ok(SignedUpload::Form(form))
    }
}

impl<C: Clock> UnboundedUploads for S3Links<C> {
    fn unbounded_upload(
        &self,
        path: &Below,
        media_type: &str,
        held: Lifetime,
    ) -> Result<SignedLink, LinkError> {
        self.0.put_link(path, media_type, held)
    }
}

/// Links to the objects of a bucket of R2's by its S3 API, signed at `C`'s
/// time with an R2 API token's keys.
///
/// It implements [`SignedReads`] and [`UnboundedUploads`]. R2 takes no POST
/// form, so it holds no upload to a size, and to ask it for one does not
/// compile:
///
/// ```compile_fail,E0277
/// use lunarlight_files::SignedUploads;
/// use lunarlight_files_s3::R2Links;
///
/// fn held_to_a_size<U: SignedUploads>() {}
///
/// held_to_a_size::<R2Links<lunarlight_clock::SystemClock>>();
/// ```
///
/// It serves for any service that takes S3's presigned URLs and no form.
pub struct R2Links<C>(Links<C>);

impl<C> R2Links<C> {
    /// Links to the objects of `bucket`, at its account's endpoint in the
    /// region `auto`, signed with `credentials` at the time `clock` tells.
    ///
    /// # Errors
    ///
    /// As [`S3Objects::new`](crate::S3Objects::new).
    pub fn new(bucket: &Bucket, credentials: Credentials, clock: C) -> Result<Self, ObjectsError> {
        Links::new(bucket, credentials, clock).map(Self)
    }

    /// The same, each path below `prefix`: no link it signs is for an
    /// object anywhere else in the bucket.
    #[must_use]
    pub fn within(self, prefix: Below) -> Self {
        Self(self.0.within(prefix))
    }
}

impl<C> fmt::Debug for R2Links<C> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.shown("R2Links", f)
    }
}

impl<C: Clock> SignedReads for R2Links<C> {
    fn read_link(&self, path: &Below, held: Lifetime) -> Result<SignedLink, LinkError> {
        self.0.read_link(path, held)
    }
}

impl<C: Clock> UnboundedUploads for R2Links<C> {
    fn unbounded_upload(
        &self,
        path: &Below,
        media_type: &str,
        held: Lifetime,
    ) -> Result<SignedLink, LinkError> {
        self.0.put_link(path, media_type, held)
    }
}

#[cfg(test)]
mod tests;
