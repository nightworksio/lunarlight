//! Layer 3, edges, backend: the files port over a bucket of S3's, or of
//! any service that speaks its API.
//!
//! [`S3Objects`] is `lunarlight-files`' [`Objects`] over a bucket, reached
//! through any [`Http`] with each request signed by `lunarlight-aws`, so it
//! needs no SDK and runs wherever something can send a request: a native
//! process, a Lambda function, a Spin component, a Fastly service.
//!
//! Its requests and its readings of S3's answers are `lunarlight_aws::s3`'s,
//! held to the shared vectors there. [`S3Files`] is the files port kept in
//! it, each directory a marker, as `ObjectFiles` keeps them.
//!
//! A bucket is reached in its region's partition, or at the endpoint the
//! caller or the platform names: R2's, `https://<account>.r2.cloudflarestorage.com`
//! in the region `auto`, or a local stand-in. An endpoint over plain HTTP is
//! reached on this machine alone; [`S3Objects::in_private_network`] reaches
//! one of a private network, such as `http://minio:9000`, as the caller's
//! own choice.
//!
//! Each request is signed with what a `lunarlight_aws::Provide` answers as it
//! is sent: long-lived [`Credentials`] as they are, or a role's temporary
//! credentials, which the endpoint of an ECS task or an EKS pod or STS for a
//! token of a web identity answers, held in a `lunarlight_aws::Kept` until they
//! near their expiry.
//!
//! So a process that runs for days keeps one bucket as its keys rotate, on
//! Lambda and anywhere else.
//!
//! ```
//! use lunarlight_files::{Below, Files, Kept};
//! use lunarlight_files_s3::{Bucket, Credentials, S3Files, S3Objects};
//! # use lunarlight_secret::Secret;
//! # let http = lunarlight_testkit::ScriptedHttp::default();
//! # let clock = lunarlight_testkit::StoppedClock::at("2026-12-14T12:00:00Z".parse().unwrap());
//!
//! let bucket = Bucket {
//!     name: "notes".to_owned(),
//!     region: "eu-west-1".to_owned(),
//!     endpoint: None,
//! };
//! let keys = Credentials::new(Secret::new("AKIDEXAMPLE"), Secret::new("key"));
//! let files = S3Files::new(S3Objects::new(&bucket, keys, http, clock)?);
//! let path = Below::new("state/kept.json")?;
//! let written = files.write(&path, b"{}".to_vec(), Kept::OWNER);
//! # drop(written);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! # What S3 is asked
//!
//! - A read is a `GET` of the object, held to its bound; where there is
//!   none, a `HEAD` of its name's marker and of each directory on the way.
//! - A write is a `HEAD` of its directory's marker and of its name's, the
//!   markers on the way put where they are missing, and a `PUT`.
//! - A removal is a `HEAD` and a `DELETE`.
//! - A file made only where none is is a write's `HEAD`s and a `PUT` with
//!   `If-None-Match: *`, which S3 answers `412` where an object is there:
//!   S3 decides in the one request. A directory made is its marker, put
//!   the same way.
//! - Whether something stands at a path, and when it was last changed, is
//!   a `HEAD` of the object and of its marker, the time its
//!   `Last-Modified`.
//! - A directory listed, or the files below one walked, is a `GET` of the
//!   bucket's keys below its prefix, S3's `ListObjectsV2`, a thousand an
//!   answer and asked on where the bucket holds more; where it names
//!   none, a `HEAD` of the directory's name and of each directory on the
//!   way. The cursor of a walk is bound to the URL of the bucket at its
//!   endpoint, so a bucket of the same name elsewhere refuses it.
//! - A move is refused as unsupported, as `ObjectFiles` says why.
//!
//! A `PUT` and a `DELETE` may be sent again where they went unanswered, as a
//! client that retries does: each changes nothing the second time. The
//! `PUT` with `If-None-Match` is not: sent again, it is answered that an
//! object is there, which may be the one it put the first time. A caller
//! whose request went unanswered reads the file to learn which.
//!
//! S3 and R2 hold to `If-None-Match`. A service that speaks S3's API and
//! does not know the header puts over the object there:
//! [`S3Objects::without_conditional_put`] refuses the call as unsupported
//! for such a service, before anything is sent.
//!
//! # A file in pieces
//!
//! A file staged is S3's multipart upload, in parts of 8 MiB, one of which is
//! held at a time: nobody reads it until it lands, whole. One shorter than a
//! part is a `PUT`.
//!
//! What a crash leaves is an upload that S3 keeps and bills until it is let
//! go of. `StagedFiles::sweep` lets go of them by their age, below the
//! directory `ObjectFiles::sweeping_below` names: S3 does not say which program
//! began one. `ObjectFiles::sweeping_the_whole_store` lets go of every
//! program's, and a sweep told neither is refused.
//!
//! A lifecycle rule of the bucket with `AbortIncompleteMultipartUpload` does
//! the same with no program, and R2 has one of seven days unless it is changed.
//!
//! A file opened is a `HEAD`, which says how long it is, and each piece a `GET`
//! of at most 1 MiB with a `Range` and an `If-Match` of the tag the `HEAD` said.
//! S3 answers `412` once another object is at the key, and the read is refused
//! as changed. A service that passes the condition over is held to the tag of
//! its answer.
//!
//! # Links
//!
//! [`S3Links`] signs the right to one object for a time, so that a client
//! reads or writes it without the program passing its bytes on. It asks S3
//! nothing, and a link does what the role may do and no more.
//!
//! - A read is a presigned `GET`.
//! - An upload is S3's POST form, whose policy holds it to a key, a media
//!   type, a size and a SHA-256: the one way S3 bounds how much is sent.
//! - An upload of any size is a presigned `PUT`, held to its key and to the
//!   `Content-Type` it signs.
//!
//! [`R2Links`] is the same for R2, which presigns a `GET` and a `PUT` and
//! takes no form: it implements no `SignedUploads`, so an upload held to a
//! size is not asked of R2 by mistake. R2 takes a presigned URL at its S3
//! API's domain alone and not at a custom one. `S3Links` refuses R2's.
//!
//! What a browser sends to either is a request of another origin, which the
//! bucket's own CORS rules let in.
//!
//! These are as *Authenticating Requests: Using Query Parameters* and *POST
//! Policy*, in the *Amazon S3 Developer Guide*, and *Presigned URLs*, in
//! Cloudflare's R2 documentation, say.
//!
//! # What the role may do
//!
//! The role needs `s3:GetObject`, `s3:PutObject` and `s3:DeleteObject` on
//! the bucket's objects, and `s3:ListBucket` on the bucket: without it, S3
//! answers a key that is not there `403`, which is a refusal and not an
//! absent file.
//!
//! A file in pieces needs `s3:AbortMultipartUpload` on the objects as well, and
//! a sweep `s3:ListBucketMultipartUploads` on the bucket.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so each
// sum is checked or saturating, and says why it cannot pass its bound.
#![deny(clippy::arithmetic_side_effects)]

use std::fmt;
use std::time::SystemTime;

use lunarlight_aws::s3::{self, S3Error, S3Kind};
use lunarlight_aws::{
    CredentialsError, CredentialsKind, Endpoint, Provide, Rules, Signer, configured,
    configured_region, is_region, shown_endpoint,
};
use lunarlight_clock::Clock;
use lunarlight_files::{
    FilesErrorKind, Keys, ObjectFiles, Objects, ObjectsError, PartedObjects, RangedObjects,
    Unfinished, Version,
};
use lunarlight_http::range::Part;
use lunarlight_http::{Http, Request, Response};

mod links;

pub use links::{R2Links, S3Links};

// What this crate's own signatures name of the crates below it, handed on
// so that a caller names it without a dependency of its own.
pub use lunarlight_aws::Credentials;

/// The files port kept in a bucket, through `H`, signed at `C`'s time with
/// what `P` provides.
pub type S3Files<H, C, P = Credentials> = ObjectFiles<S3Objects<H, C, P>>;

/// The files port kept in `bucket`, reached through `http` with
/// `credentials`, each request signed at the time `clock` tells: what a host
/// that hands an application its files makes, in one call, so that no host
/// writes the two steps again.
///
/// # Errors
///
/// As [`S3Objects::new`].
pub fn files<H, C>(
    bucket: &Bucket,
    credentials: Credentials,
    http: H,
    clock: C,
) -> Result<S3Files<H, C>, ObjectsError> {
    S3Objects::new(bucket, credentials, http, clock).map(ObjectFiles::new)
}

/// Where a bucket is.
#[derive(Clone, PartialEq, Eq)]
pub struct Bucket {
    /// Its name.
    pub name: String,
    /// Its region, such as `eu-west-1`, whose partition S3's endpoint is
    /// in, and which each request is signed for: `auto` for R2.
    pub region: String,
    /// The base URL S3 is reached at, where that is not the region's own:
    /// R2's, a local one, or one of a private network. A bucket is a path
    /// below it.
    pub endpoint: Option<String>,
}

/// Its name and region, and its endpoint by its origin alone: an endpoint
/// with a login in it is refused as the bucket is reached, and is not
/// shown with its password before.
impl fmt::Debug for Bucket {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Bucket")
            .field("name", &self.name)
            .field("region", &self.region)
            .field("endpoint", &self.endpoint.as_deref().map(shown_endpoint))
            .finish()
    }
}

impl Bucket {
    /// The bucket `name`, in the region and at the endpoint the variables
    /// `var` reads name, as the AWS SDKs read them: the region as
    /// [`configured_region`] reads it, `AWS_REGION` and then
    /// `AWS_DEFAULT_REGION`, and the endpoint `AWS_ENDPOINT_URL_S3` or
    /// `AWS_ENDPOINT_URL` names where either is set.
    ///
    /// `var` is handed in, so this reads no environment of its own: pass
    /// `|name| std::env::var(name).ok()` for the process's.
    ///
    /// # Errors
    ///
    /// When no region is set.
    pub fn configured(
        name: impl Into<String>,
        var: impl Fn(&str) -> Option<String>,
    ) -> Result<Self, ObjectsError> {
        Ok(Self {
            name: name.into(),
            region: configured_region(&var).map_err(ObjectsError::refused)?,
            endpoint: configured(s3::SERVICE_ID, &var),
        })
    }

    /// Where S3 is reached for it.
    fn reached(&self) -> Result<Endpoint, ObjectsError> {
        let given = self.endpoint.as_deref();
        Endpoint::resolved(s3::SERVICE, &self.region, given).map_err(ObjectsError::refused)
    }

    /// Where S3 is reached for it, its endpoint in a private network.
    fn reached_privately(&self) -> Result<Endpoint, ObjectsError> {
        let given = self.endpoint.as_deref();
        let endpoint = Endpoint::resolved_private(s3::SERVICE, &self.region, given);
        endpoint.map_err(ObjectsError::refused)
    }

    /// What signs its requests with `credentials`, under S3's rules.
    fn signer(&self, credentials: Credentials) -> Result<Signer, ObjectsError> {
        Signer::new(credentials, &self.region, s3::SERVICE)
            .map(|signer| signer.with_rules(Rules::S3))
            .map_err(ObjectsError::refused)
    }
}

/// A bucket's objects, reached through `H` with each request signed at
/// `C`'s time with the credentials `P` provides.
///
/// `P` is asked before each request, so credentials that expire are
/// signed with until they do and the next ones after: long-lived keys are
/// a provider of themselves, and temporary ones are held in a
/// `lunarlight_aws::Kept` around the provider that answers them.
#[derive(Clone)]
pub struct S3Objects<H, C, P = Credentials> {
    bucket: s3::Bucket,
    /// The URL of the bucket at its endpoint, which holds no login.
    place: String,
    /// The region each request is signed for.
    region: String,
    provider: P,
    http: H,
    clock: C,
    /// Whether the service holds to `If-None-Match`.
    conditional: bool,
}

impl<H, C, P> S3Objects<H, C, P> {
    /// The objects of `bucket`, reached through `http` with the credentials
    /// `provider` answers, each request signed under S3's rules at the time
    /// `clock` tells. Long-lived [`Credentials`] are a provider.
    ///
    /// An endpoint the bucket names is reached over `https://`, or over
    /// plain HTTP on this machine alone, as `lunarlight_aws::Endpoint`
    /// reads a given one; one in a private network is
    /// [`in_private_network`](Self::in_private_network).
    ///
    /// # Errors
    ///
    /// When the endpoint is not such a base URL of a host, the region is
    /// not the name of one, or the bucket's name is not one S3 gives.
    pub fn new(bucket: &Bucket, provider: P, http: H, clock: C) -> Result<Self, ObjectsError> {
        Self::at(bucket, &bucket.reached()?, provider, http, clock)
    }

    /// The same, with the endpoint the bucket names in a private network,
    /// which may be reached over plain HTTP at any host: a stand-in another
    /// container names, as `http://minio:9000`. What a request carries, its
    /// session token and the object's bytes, crosses that network in the
    /// clear, so this is the caller's own choice, and no variable makes it.
    ///
    /// # Errors
    ///
    /// As [`new`](Self::new)'s, but for plain HTTP to another host.
    pub fn in_private_network(
        bucket: &Bucket,
        provider: P,
        http: H,
        clock: C,
    ) -> Result<Self, ObjectsError> {
        Self::at(bucket, &bucket.reached_privately()?, provider, http, clock)
    }

    /// The objects of `bucket`, reached at `endpoint`.
    fn at(
        bucket: &Bucket,
        endpoint: &Endpoint,
        provider: P,
        http: H,
        clock: C,
    ) -> Result<Self, ObjectsError> {
        if !is_region(&bucket.region) {
            return Err(ObjectsError::refused(lunarlight_aws::Error::Name));
        }
        Ok(Self {
            place: endpoint.at(&format!("/{}", bucket.name)),
            region: bucket.region.clone(),
            bucket: s3::Bucket::new(&bucket.name, endpoint).map_err(ObjectsError::refused)?,
            provider,
            http,
            clock,
            conditional: true,
        })
    }

    /// The same, for a service that does not know `If-None-Match` and so
    /// puts over an object where it was asked to put only where none is:
    /// [`Objects::put_absent`] is refused as unsupported, and nothing is
    /// sent for it. S3 and R2 know the header.
    #[must_use]
    pub fn without_conditional_put(self) -> Self {
        Self {
            conditional: false,
            ..self
        }
    }

    /// The bucket's name.
    #[must_use]
    pub fn name(&self) -> &str {
        self.bucket.name()
    }
}

/// The bucket and the region alone; never the credentials, nor the client.
impl<H, C, P> fmt::Debug for S3Objects<H, C, P> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("S3Objects")
            .field("bucket", &self.bucket.name())
            .field("region", &self.region)
            .finish_non_exhaustive()
    }
}

/// Credentials that could not be had, as the store's error: unavailable
/// where asking again later may pass, and refused otherwise.
fn unprovided(error: CredentialsError) -> ObjectsError {
    if error.reason() == CredentialsKind::Unavailable {
        ObjectsError::unavailable(error)
    } else {
        ObjectsError::refused(error)
    }
}

impl<H: Http, C: Clock, P: Provide> S3Objects<H, C, P> {
    /// What S3 answers to `request`, signed now with the credentials the
    /// provider answers now.
    async fn sent(&self, request: Result<Request, S3Error>) -> Result<Response, ObjectsError> {
        let request = request.map_err(ObjectsError::refused)?;
        let provided = self.provider.credentials().await.map_err(unprovided)?;
        let signer = Signer::new(provided.into_credentials(), &self.region, s3::SERVICE);
        let signer = signer.map_err(ObjectsError::refused)?.with_rules(Rules::S3);
        let request = signer.sign(request, self.clock.now());
        let request = request.map_err(ObjectsError::refused)?;
        self.http.send(request).await.map_err(|error| {
            // Neither a request the policy refused nor one no client sends
            // is answered by asking again; any other may be.
            if error.unanswered().refused_before_sending() {
                ObjectsError::refused(error)
            } else {
                ObjectsError::unavailable(error)
            }
        })
    }
}

/// S3's codes for a refusal that asking again later may pass, whatever its
/// status: it was slowed down, or a request took too long.
const AGAIN: [&str; 2] = ["SlowDown", "RequestTimeout"];

/// `error` as the store's: an object larger than `most`, or what [`told`]
/// makes of it.
fn refused(error: &S3Error, most: u64) -> ObjectsError {
    match error.reason() {
        S3Kind::TooLarge => ObjectsError::too_large(most),
        _ => told(error),
    }
}

/// `error` as the store's, in S3's words: unavailable where S3 answered
/// that it could not now, with a status of 429 or of 500 or more or a code
/// of [`AGAIN`], and otherwise refused.
fn told(error: &S3Error) -> ObjectsError {
    let status = error
        .status()
        .is_some_and(|status| status == 429 || status >= 500);
    let code = error.code().is_some_and(|code| AGAIN.contains(&code));
    if status || code {
        ObjectsError::unavailable(error)
    } else {
        ObjectsError::refused(error)
    }
}

impl<H: Http, C: Clock, P: Provide> Objects for S3Objects<H, C, P> {
    async fn get(&self, key: &str, most: u64) -> Result<Option<Vec<u8>>, ObjectsError> {
        let answer = self.sent(self.bucket.get(key, most)).await?;
        s3::object(answer, most).map_err(|error| refused(&error, most))
    }

    async fn exists(&self, key: &str) -> Result<bool, ObjectsError> {
        let answer = self.sent(self.bucket.head(key)).await?;
        s3::found(&answer).map_err(|error| told(&error))
    }

    async fn put(&self, key: &str, contents: Vec<u8>) -> Result<(), ObjectsError> {
        let answer = self.sent(self.bucket.put(key, contents)).await?;
        s3::done(&answer).map_err(|error| told(&error))
    }

    async fn delete(&self, key: &str) -> Result<(), ObjectsError> {
        let answer = self.sent(self.bucket.delete(key)).await?;
        s3::done(&answer).map_err(|error| told(&error))
    }

    async fn put_absent(&self, key: &str, contents: Vec<u8>) -> Result<bool, ObjectsError> {
        if !self.conditional {
            return Err(ObjectsError::unsupported(
                "the service is said not to know `If-None-Match`",
            ));
        }
        let answer = self.sent(self.bucket.put_absent(key, contents)).await?;
        s3::put_new(&answer).map_err(|error| told(&error))
    }

    async fn list(&self, prefix: &str, after: &str, deep: bool) -> Result<Keys, ObjectsError> {
        let answer = self.sent(self.bucket.list(prefix, after, deep)).await?;
        let listed = s3::listed(&answer).map_err(|error| told(&error))?;
        let (keys, prefixes, more) = listed.into_parts();
        Ok(Keys::new(keys, prefixes, more))
    }

    /// The URL of the bucket at its endpoint: a bucket of the same name in
    /// another region, or at another service, is another.
    fn identity(&self) -> String {
        self.place.clone()
    }

    async fn modified(&self, key: &str) -> Result<Option<SystemTime>, ObjectsError> {
        let answer = self.sent(self.bucket.head(key)).await?;
        let put = s3::modified(&answer).map_err(|error| told(&error))?;
        // A time the platform's clock does not hold is no time to answer.
        put.map(SystemTime::try_from)
            .transpose()
            .map_err(ObjectsError::refused)
    }
}

/// How many bytes a part of a file is: more than the 5 MiB S3 takes at least,
/// so that a file of 80 GB is within the parts one has, and few enough that a
/// Worker or a component holds several uploads at once.
const PART: usize = 8 << 20;

/// S3's multipart upload, which R2's S3 API has as well.
impl<H: Http, C: Clock, P: Provide> PartedObjects for S3Objects<H, C, P> {
    fn part_bytes(&self) -> usize {
        PART
    }

    async fn begin(&self, key: &str) -> Result<String, ObjectsError> {
        let answer = self.sent(self.bucket.begin(key)).await?;
        s3::begun(&answer).map_err(|error| told(&error))
    }

    async fn put_part(
        &self,
        key: &str,
        upload: &str,
        number: u16,
        contents: Vec<u8>,
    ) -> Result<String, ObjectsError> {
        let part = self.bucket.put_part(key, upload, number, contents);
        let answer = self.sent(part).await?;
        s3::part_tag(&answer).map_err(|error| told(&error))
    }

    async fn join(&self, key: &str, upload: &str, tags: &[String]) -> Result<(), ObjectsError> {
        let answer = self.sent(self.bucket.join(key, upload, tags)).await?;
        s3::joined(&answer).map_err(|error| told(&error))
    }

    async fn let_go(&self, key: &str, upload: &str) -> Result<(), ObjectsError> {
        let answer = self.sent(self.bucket.let_go(key, upload)).await?;
        s3::let_gone(&answer).map_err(|error| told(&error))
    }

    async fn unfinished(
        &self,
        prefix: &str,
        after: Option<Unfinished>,
    ) -> Result<Vec<Unfinished>, ObjectsError> {
        let after = after.as_ref();
        let after = after.map(|after| (after.key.as_str(), after.upload.as_str()));
        let answer = self.sent(self.bucket.uploads(prefix, after)).await?;
        let uploads = s3::uploads(&answer).map_err(|error| told(&error))?;
        let uploads = uploads.into_iter().map(|one| {
            // A time the platform's clock does not hold is no time to answer.
            Ok(Unfinished {
                begun: SystemTime::try_from(one.begun).map_err(ObjectsError::refused)?,
                key: one.key,
                upload: one.upload,
            })
        });
        uploads.collect()
    }
}

/// How many bytes of a file are asked for at once: enough that a request for
/// each is a small part of the time they take, and few enough that a Worker or
/// a component hands out many files at once.
const PIECE: u64 = 1 << 20;

/// S3's `GET` of a range, held to an `If-Match`, which R2's S3 API has as well.
impl<H: Http, C: Clock, P: Provide> RangedObjects for S3Objects<H, C, P> {
    fn piece_bytes(&self) -> u64 {
        PIECE
    }

    async fn stored(&self, key: &str) -> Result<Option<Version>, ObjectsError> {
        let answer = self.sent(self.bucket.head(key)).await?;
        let stored = s3::stored(&answer).map_err(|error| told(&error))?;
        Ok(stored.map(|stored| Version {
            length: stored.length,
            tag: stored.tag,
            // A time the platform's clock does not hold is no time to answer.
            modified: stored.modified.and_then(|put| put.try_into().ok()),
        }))
    }

    async fn get_piece(
        &self,
        key: &str,
        tag: &str,
        first: u64,
        length: u64,
    ) -> Result<Vec<u8>, ObjectsError> {
        let last = first.checked_add(length.saturating_sub(1));
        let piece = last.and_then(|last| Part::new(first, last));
        let piece = piece.ok_or_else(|| ObjectsError::refused("no object holds those bytes"))?;
        let answer = self.sent(self.bucket.get_piece(key, tag, piece)).await?;
        s3::piece(answer, tag, piece).map_err(|error| match error.reason() {
            S3Kind::Changed => ObjectsError::new(FilesErrorKind::Changed, error),
            _ => told(&error),
        })
    }
}

#[cfg(test)]
mod tests;
