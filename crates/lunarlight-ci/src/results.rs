//! GitHub Actions' results service: the cache a run saves to and restores
//! from, and the artifacts it uploads, as requests and the answers read.
//!
//! The service is not documented. What is here is written from the
//! runner's own toolkit, `@actions/cache` 6.3.0 (cache service v2) and
//! `@actions/artifact` 6.3.1 (artifacts of version 7), and holds to the
//! same calls: a Twirp method posted as JSON with the run's
//! `ACTIONS_RUNTIME_TOKEN` as its bearer token, under
//! `/twirp/github.actions.results.api.v1.<Service>/` at the origin of
//! `ACTIONS_RESULTS_URL`. GitHub changes the service as its toolkit
//! changes, so each call is a value here, and a field this does not read
//! is passed over: a newer answer is read as far as it says what this
//! knows.
//!
//! A Twirp server writes every field of its answer, one at its default
//! too, unless it is told not to, so a miss is written `"ok": false`. An
//! answer that says neither `true` nor `false`, `{}` among them, is no
//! method's, and is refused as [`ResultsKind::Unsaid`]: read as `false` it
//! would tell a caller that the cache is empty, which then does again what
//! it already did.
//!
//! A cache entry or an artifact is written in three steps: a method
//! reserves it and answers a signed address in Azure's blob storage, the
//! bytes are put there ([`Signed::upload`]), and a method finalizes it
//! with their size. One is read by asking its signed address
//! ([`Signed::download`]). The runtime token and every signed address are
//! credentials: each is held as a [`Secret`], a signed address shows its
//! origin alone, and no error quotes either.
//!
//! What the cache keeps is scoped to the ref a run is on: a run restores
//! what runs on its own ref and on the default branch saved, and GitHub
//! drops what no run reads for a week. A run that a stranger can start,
//! such as one for a pull request from a fork, may be given read access
//! alone, which [`CACHE_MODE`] says and the service answers as a
//! reservation [`Reservation::Denied`].

use std::fmt;

use lunarlight_crypto::jws::Compact;
use lunarlight_http::{
    Base, CallError, Credential, HttpError, MediaReading, Method, Plain, Request, Response,
    ServiceAnswer,
    base::{self, Fault},
};
use lunarlight_secret::{Secret, SecretText};
use serde_json::{Map, Value, json};

use crate::job::Variables;

/// Where the results service is, as the runner hands it to an action.
pub const RESULTS_URL: &str = "ACTIONS_RESULTS_URL";

/// The run's token for the results service, as the runner hands it to an
/// action.
pub const RUNTIME_TOKEN: &str = "ACTIONS_RUNTIME_TOKEN";

/// The cache access GitHub gives the job: `read`, `write`, `write-only`
/// or `none`, as the runner hands it to an action. A job of a run a
/// stranger can start may be given `read` alone.
pub const CACHE_MODE: &str = "ACTIONS_CACHE_MODE";

/// The most bytes of an answer of the service that are read: a listing of
/// a run's artifacts is the longest, and a run has a few hundred at most.
pub const MOST_ANSWER_BYTES: usize = 1 << 20;

/// The cache service's methods, below the service's origin.
const CACHE: &str = "/twirp/github.actions.results.api.v1.CacheService/";

/// The artifact service's methods, below the service's origin.
const ARTIFACT: &str = "/twirp/github.actions.results.api.v1.ArtifactService/";

/// The version of the artifact backend an artifact is made for, as the
/// toolkit makes it: one that may hold a file as it is, not zipped.
const ARTIFACT_VERSION: u32 = 7;

/// The scope of a runtime token that names the run and the job an
/// artifact belongs to: `Actions.Results:<run>:<job>`.
const RESULTS_SCOPE: &str = "Actions.Results";

/// What the cache service answers a reservation the job may not make with,
/// at the start of its message.
const WRITE_DENIED: &str = "cache write denied:";

/// The results service of a run: where it is, and the token it is asked
/// with.
#[derive(Clone)]
pub struct Results {
    origin: String,
    token: Credential,
    run: Option<(String, String)>,
}

impl Results {
    /// The service a job's variables name: [`RESULTS_URL`] and
    /// [`RUNTIME_TOKEN`], which the runner hands to an action and a step
    /// passes on to whatever it runs.
    ///
    /// # Errors
    ///
    /// [`ResultsKind::NotSet`] where either is not set, and as
    /// [`new`](Self::new) refuses them.
    pub fn from_variables(variables: &Variables<'_>) -> Result<Self, ResultsError> {
        let (url, token) = variables
            .get(RESULTS_URL)
            .zip(variables.get(RUNTIME_TOKEN))
            .ok_or_else(|| ResultsError::new(ResultsKind::NotSet))?;
        Self::new(url, Secret::new(token.to_owned()))
    }

    /// The service at the origin of `url`, asked with `token`.
    ///
    /// # Errors
    ///
    /// [`ResultsKind::Address`] where `url` is not `https`, or plain
    /// `http` to this machine, or has another fault, which
    /// [`ResultsError::fault`] says, and [`ResultsKind::BadToken`] where
    /// `token` holds a character its header cannot carry as it is written.
    pub fn new(url: &str, token: Secret<String>) -> Result<Self, ResultsError> {
        let origin = Base::endpoint(url, Plain::Loopback)
            .map_err(|refused| ResultsError::address(refused.reason(), None))?
            .origin();
        let token = Credential::new(token).map_err(|_| ResultsError::new(ResultsKind::BadToken))?;
        let run = run_of(token.secret().expose());
        Ok(Self { origin, token, run })
    }

    /// The origin requests go to.
    #[must_use]
    pub fn origin(&self) -> &str {
        &self.origin
    }

    /// The request that looks up the newest entry saved under `key` at
    /// `version`, or else under the first of `restore` that one is saved
    /// under, a prefix each: `GetCacheEntryDownloadURL`.
    ///
    /// `version` keeps apart what is saved under one key in ways that do
    /// not read each other, as the toolkit keeps a cache of other paths or
    /// another compression apart: a run restores only an entry of the
    /// version it asks.
    #[must_use]
    pub fn lookup(&self, key: &str, restore: &[&str], version: &str) -> Request {
        let body = json!({ "key": key, "restore_keys": restore, "version": version });
        self.call(CACHE, "GetCacheEntryDownloadURL", &body)
            .repeatable()
    }

    /// The request that reserves an entry under `key` at `version`, for the
    /// bytes to be put at the address it answers: `CreateCacheEntry`.
    #[must_use]
    pub fn reserve(&self, key: &str, version: &str) -> Request {
        let body = json!({ "key": key, "version": version });
        self.call(CACHE, "CreateCacheEntry", &body)
    }

    /// The request that keeps the entry reserved under `key` at `version`,
    /// once `size` bytes are put: `FinalizeCacheEntryUpload`.
    #[must_use]
    pub fn finalize(&self, key: &str, version: &str, size: u64) -> Request {
        let body = json!({ "key": key, "version": version, "size_bytes": size.to_string() });
        self.call(CACHE, "FinalizeCacheEntryUpload", &body)
    }

    /// The request that makes the artifact `name` of the run, for the bytes
    /// to be put at the address it answers: `CreateArtifact`. `media` is
    /// the media type of what is put, which a browser is answered with when
    /// it downloads the artifact: `application/zip` for a zip, as the
    /// toolkit uploads a directory.
    ///
    /// # Errors
    ///
    /// [`ResultsKind::NoRun`] where the runtime token names no run and job,
    /// which an artifact belongs to.
    pub fn create_artifact(&self, name: &str, media: &str) -> Result<Request, ResultsError> {
        let mut body = self.artifact(name)?;
        body.insert("version".to_owned(), json!(ARTIFACT_VERSION));
        body.insert("mime_type".to_owned(), json!(media));
        Ok(self.call(ARTIFACT, "CreateArtifact", &Value::Object(body)))
    }

    /// The request that keeps the artifact `name`, once `size` bytes are
    /// put: `FinalizeArtifact`. `digest` is the SHA-256 of the bytes in
    /// lower-case hexadecimal, which the service keeps for whoever
    /// downloads it to check.
    ///
    /// # Errors
    ///
    /// [`ResultsKind::NoRun`] where the runtime token names no run and job.
    pub fn finalize_artifact(
        &self,
        name: &str,
        size: u64,
        digest: Option<&str>,
    ) -> Result<Request, ResultsError> {
        let mut body = self.artifact(name)?;
        body.insert("size".to_owned(), json!(size.to_string()));
        if let Some(digest) = digest {
            body.insert("hash".to_owned(), json!(format!("sha256:{digest}")));
        }
        Ok(self.call(ARTIFACT, "FinalizeArtifact", &Value::Object(body)))
    }

    /// The request that lists the run's artifacts, those named `name`
    /// alone where it is given: `ListArtifacts`.
    ///
    /// # Errors
    ///
    /// [`ResultsKind::NoRun`] where the runtime token names no run and job.
    pub fn list_artifacts(&self, name: Option<&str>) -> Result<Request, ResultsError> {
        let mut body = self.run()?;
        if let Some(name) = name {
            body.insert("name_filter".to_owned(), json!(name));
        }
        Ok(self
            .call(ARTIFACT, "ListArtifacts", &Value::Object(body))
            .repeatable())
    }

    /// The request for the signed address the artifact `name` is downloaded
    /// from: `GetSignedArtifactURL`.
    ///
    /// # Errors
    ///
    /// [`ResultsKind::NoRun`] where the runtime token names no run and job.
    pub fn artifact_address(&self, name: &str) -> Result<Request, ResultsError> {
        let body = self.artifact(name)?;
        Ok(self
            .call(ARTIFACT, "GetSignedArtifactURL", &Value::Object(body))
            .repeatable())
    }

    /// The request that deletes the artifact `name` of the run:
    /// `DeleteArtifact`.
    ///
    /// # Errors
    ///
    /// [`ResultsKind::NoRun`] where the runtime token names no run and job.
    pub fn delete_artifact(&self, name: &str) -> Result<Request, ResultsError> {
        let body = self.artifact(name)?;
        Ok(self.call(ARTIFACT, "DeleteArtifact", &Value::Object(body)))
    }

    /// The run's and the job's ids, as an artifact's request names them.
    fn run(&self) -> Result<Map<String, Value>, ResultsError> {
        let (run, job) = self
            .run
            .as_ref()
            .ok_or_else(|| ResultsError::new(ResultsKind::NoRun))?;
        let mut body = Map::new();
        body.insert("workflow_run_backend_id".to_owned(), json!(run));
        body.insert("workflow_job_run_backend_id".to_owned(), json!(job));
        Ok(body)
    }

    fn artifact(&self, name: &str) -> Result<Map<String, Value>, ResultsError> {
        let mut body = self.run()?;
        body.insert("name".to_owned(), json!(name));
        Ok(body)
    }

    /// A Twirp method of `service` called with `body`.
    fn call(&self, service: &str, method: &str, body: &Value) -> Request {
        let url = format!("{}{service}{method}", self.origin);
        Request::new(Method::Post, SecretText::plain(url))
            .json(body.to_string())
            .bearer(&self.token)
            .at_most(MOST_ANSWER_BYTES)
    }
}

/// Shows the origin, and neither the token nor the run.
impl fmt::Debug for Results {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Results")
            .field("origin", &self.origin)
            .finish_non_exhaustive()
    }
}

/// The run's and the job's ids a runtime token names in its scope
/// `Actions.Results:<run>:<job>`, as the toolkit reads them.
fn run_of(token: &str) -> Option<(String, String)> {
    let claims = Compact::read(token)
        .and_then(|read| read.unverified_claims())
        .ok()?;
    let scopes = claims.get("scp")?.as_str()?;
    let scope = scopes
        .split(' ')
        .find(|scope| scope.split(':').next() == Some(RESULTS_SCOPE))?;
    let mut parts = scope.split(':').skip(1);
    match (parts.next(), parts.next(), parts.next()) {
        (Some(run), Some(job), None) if !run.is_empty() && !job.is_empty() => {
            Some((run.to_owned(), job.to_owned()))
        }
        _ => None,
    }
}

/// A signed address in blob storage: a credential to the one blob it
/// names, until it expires.
#[derive(Clone, PartialEq, Eq)]
pub struct Signed {
    url: Secret<String>,
    /// The field of the answer it was read from, for a refusal to name.
    field: &'static str,
}

impl Signed {
    /// The address `answer` holds as `field`, where it is `https`, or plain
    /// `http` to this machine.
    fn read(answer: &Map<String, Value>, field: &'static str) -> Result<Self, ResultsError> {
        let url = text(answer, field)?;
        Base::endpoint(&url, Plain::Loopback)
            .map_err(|refused| ResultsError::address(refused.reason(), Some(field)))?;
        Ok(Self {
            url: Secret::named("a signed address", url),
            field,
        })
    }

    /// The same address, held as the secret `name`: what is shown wherever
    /// the address would be, in place of `a signed address`, so that a
    /// caller that holds several says which one a request goes to.
    #[must_use]
    pub fn named(self, name: &str) -> Self {
        Self {
            url: Secret::named(name, self.url.expose().clone()),
            field: self.field,
        }
    }

    /// The same address where it is `https`, for a caller that takes no
    /// other. One read from an answer may be plain `http` to this machine,
    /// as a service run on it for a test answers.
    ///
    /// # Errors
    ///
    /// [`ResultsKind::Address`] where it is plain `http`, with the
    /// [`Fault::Plain`] and the field of the answer it was read from.
    pub fn https_only(self) -> Result<Self, ResultsError> {
        match Base::endpoint(self.url.expose(), Plain::Refused) {
            Ok(_) => Ok(self),
            Err(refused) => Err(ResultsError::address(refused.reason(), Some(self.field))),
        }
    }

    /// The address, which grants whoever holds it the blob.
    #[must_use]
    pub const fn expose(&self) -> &Secret<String> {
        &self.url
    }

    /// Its origin alone, which shows nothing it grants.
    #[must_use]
    pub fn origin(&self) -> String {
        base::origin_of(self.url.expose()).unwrap_or_default()
    }

    /// The request that puts `bytes` there as one block blob of the media
    /// type `media`, as Azure's `Put Blob` takes it.
    ///
    /// One `Put Blob` takes up to 5000 MiB; the toolkit puts a larger one
    /// in blocks, which is not written here.
    #[must_use]
    pub fn upload(&self, bytes: impl Into<Vec<u8>>, media: &str) -> Request {
        Request::new(Method::Put, SecretText::secret(self.url.clone()))
            .header("x-ms-blob-type", SecretText::plain("BlockBlob"))
            .header("Content-Type", SecretText::plain(media))
            .body(bytes)
    }

    /// The request that reads the blob, at most `most` bytes of it.
    #[must_use]
    pub fn download(&self, most: usize) -> Request {
        Request::new(Method::Get, SecretText::secret(self.url.clone())).at_most(most)
    }
}

/// Shows the origin alone.
impl fmt::Debug for Signed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Signed")
            .field("origin", &self.origin())
            .finish_non_exhaustive()
    }
}

/// An entry the cache holds: the key it was saved under and where it is
/// read from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hit {
    key: String,
    address: Signed,
}

impl Hit {
    /// The key it was saved under: the key asked, or one a restore key is
    /// a prefix of.
    #[must_use]
    pub fn key(&self) -> &str {
        &self.key
    }

    /// Where its bytes are read from.
    #[must_use]
    pub const fn address(&self) -> &Signed {
        &self.address
    }
}

/// What the cache answered a reservation.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Reservation {
    /// The entry is reserved, and its bytes are put here.
    Upload(Signed),
    /// An entry is saved under the key at the version, or another job is
    /// saving one: the cache keeps the first, so nothing is put.
    Taken,
    /// The job may not save to the cache, as for a run a stranger started.
    Denied,
}

/// That the service did what it was asked, with the id of the entry or the
/// artifact it did it to.
///
/// The two are apart because a caller goes on from the first: what is kept
/// is kept whether or not its id can be read, and one told of a failure
/// saves it again.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Done {
    /// It is done, to what has this id.
    Id(u64),
    /// It is done, and the answer names no id that can be read: it is left
    /// out, is no number of 64 bits, or is 0, which protobuf writes for a
    /// field that is not set.
    Unnamed,
}

impl Done {
    /// The id, where it is known.
    #[must_use]
    pub const fn id(self) -> Option<u64> {
        match self {
            Self::Id(id) => Some(id),
            Self::Unnamed => None,
        }
    }
}

/// An artifact of the run, as the service lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Artifact {
    id: u64,
    name: String,
    size: Option<u64>,
    digest: Option<String>,
}

impl Artifact {
    /// Its id, which GitHub's REST API names it by.
    #[must_use]
    pub const fn id(&self) -> u64 {
        self.id
    }

    /// Its name.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// How many bytes it holds, where the listing says so: an artifact whose
    /// size cannot be read is not an empty one.
    #[must_use]
    pub const fn size(&self) -> Option<u64> {
        self.size
    }

    /// Its digest, `sha256:` and hexadecimal, where it was finalized with
    /// one.
    #[must_use]
    pub fn digest(&self) -> Option<&str> {
        self.digest.as_deref()
    }
}

/// The entry the answer to [`Results::lookup`] names, or none where the
/// cache holds none.
///
/// # Errors
///
/// As every answer of the service is refused: [`ResultsKind::Refused`]
/// where its status is no success, [`ResultsKind::TooLong`] where it is
/// longer than is read, [`ResultsKind::Unsaid`] where it does not say
/// whether it is `ok`, and [`ResultsKind::Unanswered`] where it is not the
/// JSON the method answers, at the field [`ResultsError::field`] names
/// where it is one; and [`ResultsKind::Address`] where the address it names
/// is refused, for what [`ResultsError::fault`] says.
pub fn read_lookup(response: &Response) -> Result<Option<Hit>, ResultsError> {
    let answer = answered(response)?;
    if !said_ok(&answer)? {
        return Ok(None);
    }
    let key = text(&answer, "matched_key")?;
    let address = Signed::read(&answer, "signed_download_url")?;
    Ok(Some(Hit { key, address }))
}

/// What the answer to [`Results::reserve`] says: the address to put the
/// bytes at, or why none is given. A conflict's status is an entry taken,
/// as is an answer that says it is not `ok`; one whose message the service
/// starts with `cache write denied:` is a job that may not save.
///
/// # Errors
///
/// As [`read_lookup`] refuses an answer.
pub fn read_reserved(response: &Response) -> Result<Reservation, ResultsError> {
    if response.status == lunarlight_http::status::CONFLICT {
        return Ok(Reservation::Taken);
    }
    let answer = answered(response)?;
    if said_ok(&answer)? {
        return Signed::read(&answer, "signed_upload_url").map(Reservation::Upload);
    }
    let message = field(&answer, "message").and_then(Value::as_str);
    Ok(match message {
        Some(message) if message.starts_with(WRITE_DENIED) => Reservation::Denied,
        _ => Reservation::Taken,
    })
}

/// That the cache keeps the entry, as the answer to [`Results::finalize`]
/// says, with its id where it can be read.
///
/// # Errors
///
/// [`ResultsKind::NotKept`] where it is not `ok`, and as [`read_lookup`]
/// refuses an answer.
pub fn read_finalized(response: &Response) -> Result<Done, ResultsError> {
    done(response, "entry_id")
}

/// The address the answer to [`Results::create_artifact`] says the bytes
/// are put at.
///
/// # Errors
///
/// [`ResultsKind::NotKept`] where it is not `ok`, and as [`read_lookup`]
/// refuses an answer.
pub fn read_created(response: &Response) -> Result<Signed, ResultsError> {
    let answer = answered(response)?;
    if !said_ok(&answer)? {
        return Err(ResultsError::new(ResultsKind::NotKept));
    }
    Signed::read(&answer, "signed_upload_url")
}

/// That the service keeps the artifact, as the answer to
/// [`Results::finalize_artifact`] says, with its id where it can be read.
///
/// # Errors
///
/// [`ResultsKind::NotKept`] where it is not `ok`, and as [`read_lookup`]
/// refuses an answer.
pub fn read_artifact_finalized(response: &Response) -> Result<Done, ResultsError> {
    done(response, "artifact_id")
}

/// That the service deleted the artifact, as the answer to
/// [`Results::delete_artifact`] says, with its id where it can be read.
///
/// # Errors
///
/// [`ResultsKind::NotKept`] where it is not `ok`, and as [`read_lookup`]
/// refuses an answer.
pub fn read_deleted(response: &Response) -> Result<Done, ResultsError> {
    done(response, "artifact_id")
}

/// The artifacts the answer to [`Results::list_artifacts`] lists, in its
/// order.
///
/// # Errors
///
/// As [`read_lookup`] refuses an answer: one that holds no `artifacts` is
/// no listing, as the listing of a run with none holds an empty one, and
/// neither is one of an artifact without its id or its name.
pub fn read_listed(response: &Response) -> Result<Vec<Artifact>, ResultsError> {
    let answer = answered(response)?;
    let unanswered = || ResultsError::at(ResultsKind::Unanswered, "artifacts");
    field(&answer, "artifacts")
        .and_then(Value::as_array)
        .ok_or_else(unanswered)?
        .iter()
        .map(|artifact| {
            let artifact = artifact.as_object().ok_or_else(unanswered)?;
            Ok(Artifact {
                id: id(artifact, "database_id")
                    .ok_or_else(|| ResultsError::at(ResultsKind::Unanswered, "database_id"))?,
                name: text(artifact, "name")?,
                size: number(artifact, "size"),
                digest: field(artifact, "digest")
                    .and_then(Value::as_str)
                    .map(str::to_owned),
            })
        })
        .collect()
}

/// The address the answer to [`Results::artifact_address`] says the
/// artifact is downloaded from.
///
/// # Errors
///
/// As [`read_lookup`] refuses an answer.
pub fn read_address(response: &Response) -> Result<Signed, ResultsError> {
    Signed::read(&answered(response)?, "signed_url")
}

/// The object an answer of the service is.
fn answered(response: &Response) -> Result<Map<String, Value>, ResultsError> {
    let body = response
        .json_body(MediaReading::Lenient)
        .map_err(ResultsError::called)?;
    match serde_json::from_slice(body) {
        Ok(Value::Object(answer)) => Ok(answer),
        _ => Err(ResultsError::new(ResultsKind::Unanswered)),
    }
}

/// What a method did where it says it is `ok`, with the id it answers under
/// `name`.
fn done(response: &Response, name: &str) -> Result<Done, ResultsError> {
    let answer = answered(response)?;
    if !said_ok(&answer)? {
        return Err(ResultsError::new(ResultsKind::NotKept));
    }
    Ok(id(&answer, name).map_or(Done::Unnamed, Done::Id))
}

/// The field `name` of an answer, under its name in the protocol or in
/// lower camel case, as Twirp's JSON may write either. A field that is
/// `null` is not there.
fn field<'a>(answer: &'a Map<String, Value>, name: &str) -> Option<&'a Value> {
    answer
        .get(name)
        .or_else(|| answer.get(&camel(name)))
        .filter(|value| !value.is_null())
}

/// `name`, in lower camel case.
fn camel(name: &str) -> String {
    let mut words = name.split('_');
    let mut camel = words.next().unwrap_or_default().to_owned();
    for word in words {
        let mut letters = word.chars();
        camel.extend(letters.next().map(|first| first.to_ascii_uppercase()));
        camel.push_str(letters.as_str());
    }
    camel
}

/// Whether an answer says the method did what it was asked, or found it:
/// its `ok`, which is refused where it is left out or is no boolean, as
/// neither says `false`.
fn said_ok(answer: &Map<String, Value>) -> Result<bool, ResultsError> {
    field(answer, "ok")
        .and_then(Value::as_bool)
        .ok_or_else(|| ResultsError::at(ResultsKind::Unsaid, "ok"))
}

/// A text field that is there and not empty.
fn text(answer: &Map<String, Value>, name: &'static str) -> Result<String, ResultsError> {
    field(answer, name)
        .and_then(Value::as_str)
        .filter(|text| !text.is_empty())
        .map(str::to_owned)
        .ok_or_else(|| ResultsError::at(ResultsKind::Unanswered, name))
}

/// A 64-bit field, which protobuf's JSON writes as decimal text and may
/// write as a number, where it is there and is one. A sign is no digit,
/// though Rust's own reading of a number takes a `+`.
fn number(answer: &Map<String, Value>, name: &str) -> Option<u64> {
    match field(answer, name)? {
        Value::String(text) if text.bytes().all(|byte| byte.is_ascii_digit()) => text.parse().ok(),
        Value::Number(number) => number.as_u64(),
        _ => None,
    }
}

/// The id a field holds. 0 is none, as protobuf writes it for a field that
/// is not set.
fn id(answer: &Map<String, Value>, name: &str) -> Option<u64> {
    number(answer, name).filter(|id| *id != 0)
}

/// Why a request to the results service was not written, or its answer
/// says nothing to go on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ResultsKind {
    /// [`RESULTS_URL`] or [`RUNTIME_TOKEN`] is not set: the step does not
    /// pass on what the runner hands an action.
    NotSet,
    /// The runtime token holds a byte that is not printable ASCII or a
    /// space, or a space at an end, so its header cannot carry it as it is
    /// written.
    BadToken,
    /// The service's address, or a signed address it answers, is refused:
    /// it is not `https`, nor plain `http` to this machine, or it has a
    /// login or another fault, which [`ResultsError::fault`] says.
    Address,
    /// The runtime token names no run and job, which an artifact belongs
    /// to.
    NoRun,
    /// The service answered with a status that is no success.
    Refused,
    /// The service's answer is longer than is read.
    TooLong,
    /// The service's answer is not the JSON the method answers.
    Unanswered,
    /// The service's answer does not say whether it did what it was asked,
    /// or found it: it holds no `ok`, or one that is no boolean. Nothing is
    /// known from it, so it is neither a miss nor a [`Self::NotKept`].
    Unsaid,
    /// The service did not keep what it was asked to.
    NotKept,
    /// Nothing answered the request, as [`ResultsError::unanswered_by`] says.
    Unreachable,
}

impl ResultsKind {
    /// The kind's name, in `snake_case`: what a caller logs and matches on,
    /// whatever the message is worded as, and what a vector expects.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::NotSet => "not_set",
            Self::BadToken => "bad_token",
            Self::Address => "address",
            Self::NoRun => "no_run",
            Self::Refused => "refused",
            Self::TooLong => "too_long",
            Self::Unanswered => "unanswered",
            Self::Unsaid => "unsaid",
            Self::NotKept => "not_kept",
            Self::Unreachable => "unreachable",
        }
    }
}

/// Why a request to the results service was not written, or its answer
/// says nothing to go on: the [`ResultsKind`], the field of the answer it
/// is about, what is wrong with an address, and for a refusal the status
/// and what the service said, withheld. It quotes no token and no address.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResultsError {
    kind: ResultsKind,
    field: Option<&'static str>,
    fault: Option<Fault>,
    answered: ServiceAnswer,
}

impl ResultsError {
    const fn new(kind: ResultsKind) -> Self {
        Self {
            kind,
            field: None,
            fault: None,
            answered: ServiceAnswer::NONE,
        }
    }

    /// An error about the field `field` of an answer.
    fn at(kind: ResultsKind, field: &'static str) -> Self {
        Self {
            field: Some(field),
            ..Self::new(kind)
        }
    }

    /// An address refused for `fault`: the one an answer holds as `field`,
    /// or else the service's own.
    fn address(fault: Fault, field: Option<&'static str>) -> Self {
        Self {
            field,
            fault: Some(fault),
            ..Self::new(ResultsKind::Address)
        }
    }

    fn called(call: CallError) -> Self {
        let kind = match call.kind() {
            "too_long" => ResultsKind::TooLong,
            "not_json" => ResultsKind::Unanswered,
            _ => ResultsKind::Refused,
        };
        Self {
            answered: ServiceAnswer::from(call),
            ..Self::new(kind)
        }
    }

    /// Why.
    #[must_use]
    pub const fn reason(&self) -> ResultsKind {
        self.kind
    }

    /// Why, in `snake_case`, as [`ResultsKind::name`] says it.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        self.kind.name()
    }

    /// The field of the service's answer the error is about, by its name in
    /// the protocol, such as `signed_download_url`, whichever way the answer
    /// writes it. There is none where the error is about the whole answer,
    /// or about the address the service itself is asked at.
    #[must_use]
    pub const fn field(&self) -> Option<&'static str> {
        self.field
    }

    /// What is wrong with an address, where the reason is
    /// [`ResultsKind::Address`], so a login in it is told from plain HTTP.
    /// The address itself is in no error, as what it holds may be a
    /// credential.
    #[must_use]
    pub const fn fault(&self) -> Option<Fault> {
        self.fault
    }
}

impl From<HttpError> for ResultsError {
    fn from(http: HttpError) -> Self {
        Self {
            answered: ServiceAnswer::unanswered(http),
            ..Self::new(ResultsKind::Unreachable)
        }
    }
}

impl fmt::Display for ResultsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.kind {
            ResultsKind::NotSet => write!(
                f,
                "{RESULTS_URL} or {RUNTIME_TOKEN} is not set; the runner hands them to an action, and a step passes them on"
            ),
            ResultsKind::BadToken => f.write_str(Credential::REFUSED),
            ResultsKind::Address => {
                match self.field {
                    Some(field) => {
                        write!(f, "the address the results service answered as {field}")?;
                    }
                    None => f.write_str("the address of the results service")?,
                }
                f.write_str(" is refused")?;
                match self.fault {
                    Some(fault) => write!(f, ": {fault}"),
                    None => Ok(()),
                }
            }
            ResultsKind::NoRun => {
                f.write_str("the runtime token names no run and job for an artifact to belong to")
            }
            ResultsKind::Refused => {
                f.write_str("the results service refused the request")?;
                if let Some(status) = self.status() {
                    write!(f, " with {status}")?;
                }
                if let Some(said) = self.said().filter(|said| !said.as_str().is_empty()) {
                    write!(f, ": {said}")?;
                }
                Ok(())
            }
            ResultsKind::TooLong => write!(
                f,
                "the results service answered with more than is read{}",
                self.answered.clause()
            ),
            ResultsKind::Unanswered => {
                f.write_str("the results service answered with what its method does not")?;
                match self.field {
                    Some(field) => write!(f, ", at {field}"),
                    None => Ok(()),
                }
            }
            ResultsKind::Unsaid => f.write_str(
                "the results service's answer does not say whether it did what it was asked: it holds no readable ok",
            ),
            ResultsKind::NotKept => {
                f.write_str("the results service did not keep what it was asked to")
            }
            ResultsKind::Unreachable => match self.answered.unanswered_by() {
                Some(http) => write!(f, "the results service went unanswered: {http}"),
                None => f.write_str("the results service went unanswered"),
            },
        }
    }
}

lunarlight_http::answers!(ResultsError.answered:
    status,
    said,
    unanswered_by,
    /// Nothing where the answer names no limit. A message names it.
    most,
);

impl std::error::Error for ResultsError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        self.answered.source()
    }
}

#[cfg(test)]
mod tests;
