//! What every request passes through on its way to its route, and its
//! answer on its way back to the host.

use std::any::TypeId;
#[cfg(feature = "problem")]
use std::cell::OnceCell;
use std::sync::Arc;
#[cfg(feature = "schedule")]
use std::time::SystemTime;

use http::header::{CONTENT_LANGUAGE, CONTENT_TYPE, RETRY_AFTER};
use http::request::Parts;
use http::{HeaderMap, HeaderValue, Method, StatusCode};
use lunarlight_clock::Timestamp;
use lunarlight_http::multipart::Limits as MultipartLimits;
use lunarlight_http::{PathTemplate, SecurityHeaders, media};
use lunarlight_json::Limits as JsonLimits;
#[cfg(feature = "problem")]
use lunarlight_problem::{Problem, Rfc9457, Wire};
use lunarlight_said::Says as _;
use lunarlight_trace::SpanContext;

use crate::answer::{Answered, Outcome, Response, allow, empty, vary_by};
use crate::document;
use crate::group::Going;
use crate::held;
use crate::ids::{Ids, RequestId};
use crate::keyed::Keyed;
use crate::log::{Level, LogField, Logger, Logs, field};
use crate::method::method_name;
#[cfg(feature = "compression")]
use crate::packed::Compression;
use crate::panics::caught_at_once;
use crate::proxies::TrustedProxies;
use crate::reader::{Reader, Readers, Reading};
use crate::refusal::Refusal;
use crate::stream::{BodyFault, StreamBounds};
use crate::taken;
use crate::watch::{Watch, Watching};

/// A part of the pipeline every request passes through. Each is on unless
/// the application takes it out by its name with `App::without`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Stage {
    /// Every refusal and every problem a handler answers with is answered
    /// as an RFC 9457 problem document. Without it, each is answered by
    /// its status alone, with no body.
    Problems,
    /// Every request carries an id, kept from the request where it has one
    /// that is kept and drawn otherwise, answered in its response's header
    /// and written in every line it logs.
    RequestIds,
    /// Each request and its answer is a line in the application's log,
    /// and so is each refusal and problem it is answered with, each passed
    /// through the redactor.
    Logs,
    /// A request whose body is longer than the application's limit is
    /// refused before it is routed.
    BodyLimit,
    /// Every answer carries the security headers of its group, or of the
    /// application, the strict ones unless either sets its own. Without
    /// it, no answer carries any, whatever a group says.
    SecurityHeaders,
    /// An answer that gains by it and tells nothing by it is packed with
    /// gzip for a client that takes it, as `Compression` says. Without the
    /// crate's `compression` feature none is, whatever this stage says.
    Compression,
}

impl Stage {
    /// Its name, in `snake_case`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Problems => "problems",
            Self::RequestIds => "request_ids",
            Self::Logs => "logs",
            Self::BodyLimit => "body_limit",
            Self::SecurityHeaders => "security_headers",
            Self::Compression => "compression",
        }
    }
}

/// How much of a request an application reads.
///
/// A host reads a body whole before it hands the request over, so it reads
/// no more of one than this, and hands over a request whose body it cut,
/// or whose `Content-Length` announced more than this, for the application
/// to refuse.
///
/// A JSON body is read within limits of its own, its bytes and its depth,
/// so an application that takes files with a body limit of its own still
/// reads a document no longer and no deeper than it expects one. A form
/// posted in parts is read within limits of its own as well, its parts and
/// what each may hold, under the body's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    body: usize,
    json: JsonLimits,
    multipart: MultipartLimits,
    read: StreamBounds,
    written: StreamBounds,
}

impl Limits {
    /// The bounds an application has unless it sets its own: a body of 1
    /// MiB, a JSON document as `lunarlight-json` reads one unless told
    /// otherwise, of 1 MiB nested 128 deep, and a form posted in parts as
    /// `lunarlight-http` reads one unless told otherwise. A form or a JSON
    /// document is a few kilobytes; an application that takes files sets
    /// its own, for the routes that do. A body that goes by in pieces has 64
    /// MiB and five minutes, either way.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            body: 1_048_576,
            json: JsonLimits::new(),
            multipart: MultipartLimits::new(),
            read: StreamBounds::usual(),
            written: StreamBounds::usual(),
        }
    }

    /// The same limits, reading a body of at most `body` bytes.
    ///
    /// A host that waits for a body gives the whole of it a time to arrive,
    /// as a native process does with thirty seconds: an application that
    /// raises this raises that time in its host too, or a client on a slow
    /// line is refused as late.
    #[must_use]
    pub const fn body(mut self, body: usize) -> Self {
        self.body = body;
        self
    }

    /// The same limits, reading a JSON body within `json`: as many bytes
    /// and as deep as it says. A depth past 128 reads no deeper, as that is
    /// as deep as `serde_json` reads.
    #[must_use]
    pub const fn json(mut self, json: JsonLimits) -> Self {
        self.json = json;
        self
    }

    /// The same limits, reading a form posted in parts within `multipart`:
    /// as many parts, and of each as many bytes of headers, of content and
    /// of its name, as it says. The body's own limit holds whatever these
    /// say, as it is checked before a form is read.
    #[must_use]
    pub const fn multipart(mut self, multipart: MultipartLimits) -> Self {
        self.multipart = multipart;
        self
    }

    /// The same limits, reading a body that goes by in pieces, a
    /// [`BodyStream`](crate::BodyStream), within `bounds`, whatever
    /// [`body`](Self::body) says and though
    /// [`Stage::BodyLimit`] is out.
    #[must_use]
    pub const fn reading(mut self, bounds: StreamBounds) -> Self {
        self.read = bounds;
        self
    }

    /// The same limits, answering with a body that goes by in pieces, of an
    /// [`AnswerStream`](crate::AnswerStream), within `bounds`.
    #[must_use]
    pub const fn writing(mut self, bounds: StreamBounds) -> Self {
        self.written = bounds;
        self
    }

    /// What a body read piece by piece is held to.
    #[must_use]
    pub const fn most_read(self) -> StreamBounds {
        self.read
    }

    /// What an answer written piece by piece is held to.
    #[must_use]
    pub const fn most_written(self) -> StreamBounds {
        self.written
    }

    /// The most bytes of a body that are read.
    #[must_use]
    pub const fn most_body(self) -> usize {
        self.body
    }

    /// The most bytes of a JSON body that are read, and how deep.
    #[must_use]
    pub const fn most_json(self) -> JsonLimits {
        self.json
    }

    /// How much of a form posted in parts is read: its parts, and of each
    /// its headers, its content and its name.
    #[must_use]
    pub const fn most_multipart(self) -> MultipartLimits {
        self.multipart
    }
}

impl Default for Limits {
    fn default() -> Self {
        Self::new()
    }
}

/// What turns a refusal into the application's own problem, where it names
/// a code for it.
pub(crate) type Explainer = Arc<dyn Fn(&Refusal) -> Option<Answered> + Send + Sync>;

/// What writes a refusal's answer in the application's own way, where it
/// has one for it.
pub(crate) type Writer =
    Box<dyn Fn(&Refusal, Option<&dyn Reader>) -> Option<Response> + Send + Sync>;

/// The lines that say more of an answer than the request's own, each with
/// its level and the fields it has beside its text.
type Told = Vec<(Level, String, Vec<LogField>)>;

/// What a request's answer is logged as.
pub(crate) struct Said<'s> {
    /// The request's method.
    pub(crate) method: &'s Method,
    /// Its path, which its line names where no route answered it.
    pub(crate) path: &'s str,
    /// The template of the route that answered it, where one did.
    pub(crate) route: Option<&'s str>,
    /// What its lines are written through, which carries its id.
    pub(crate) logger: &'s Logger,
    /// When it began, where the application has a clock.
    pub(crate) began: Option<Timestamp>,
    /// Who reads it, where the application finds their language.
    pub(crate) reader: Option<Reading>,
}

/// What of an application takes the body of its request piece by piece.
#[derive(Default)]
pub(crate) struct Taking {
    /// The templates of its routes that do, each the one its route holds.
    pub(crate) routes: Vec<Arc<PathTemplate>>,
    /// Whether its fallback does.
    pub(crate) fallback: bool,
}

/// The stages and what they are set with.
pub(crate) struct Pipeline {
    /// The stages taken out.
    without: Vec<Stage>,
    /// How much of a request is read.
    pub(crate) limits: Limits,
    /// Where each request's id comes from.
    pub(crate) ids: Ids,
    /// Where each line goes, shared with each handler's logger.
    pub(crate) logs: Arc<Logs>,
    /// What turns a refusal into the application's own problem.
    pub(crate) explainer: Option<Explainer>,
    /// What writes a refusal's answer, asked before it is explained.
    pub(crate) writer: Option<Writer>,
    /// Whether its host sets the process's panic hook to one that writes
    /// through the redactor.
    pub(crate) hooked: bool,
    /// The proxies whose word on who sent a request is taken.
    pub(crate) proxies: Option<TrustedProxies>,
    /// The security headers of each answer, where its group has none.
    pub(crate) security: Arc<SecurityHeaders>,
    /// Which answers are packed.
    #[cfg(feature = "compression")]
    pub(crate) compression: Compression,
    /// Its routes that are going, in the order they were added.
    pub(crate) going: Vec<Going>,
    /// What takes the body of its request piece by piece.
    pub(crate) pieces: Taking,
    /// Its routes whose requests name an `Idempotency-Key`, each by its
    /// method and its whole template, in the order they were added.
    pub(crate) asking: Vec<(Method, String, Keyed)>,
    /// The form a problem is written in.
    #[cfg(feature = "problem")]
    pub(crate) wire: Box<dyn Wire + Send + Sync>,
    /// What finds who reads the answer to a request, by its type.
    pub(crate) readers: Option<(TypeId, Box<dyn Readers>)>,
    /// What is told of each request and each job, in the order the
    /// application took them.
    pub(crate) watches: Vec<Box<dyn Watch>>,
}

impl Pipeline {
    /// Every stage on, with the default limits, ids counted out, and lines
    /// written nowhere.
    pub(crate) fn new() -> Self {
        Self {
            without: Vec::new(),
            limits: Limits::new(),
            ids: Ids::new(),
            logs: Arc::new(Logs::new()),
            explainer: None,
            writer: None,
            hooked: true,
            proxies: None,
            security: Arc::new(SecurityHeaders::strict()),
            #[cfg(feature = "compression")]
            compression: Compression::new(),
            going: Vec::new(),
            pieces: Taking::default(),
            asking: Vec::new(),
            #[cfg(feature = "problem")]
            wire: Box::new(Rfc9457),
            readers: None,
            watches: Vec::new(),
        }
    }

    /// Whether `stage` is on.
    pub(crate) fn is_on(&self, stage: Stage) -> bool {
        !self.without.contains(&stage)
    }

    /// Takes `stage` out.
    pub(crate) fn take_out(&mut self, stage: Stage) {
        if self.is_on(stage) {
            self.without.push(stage);
        }
        if stage == Stage::Logs {
            self.logs = Arc::new((*self.logs).clone().off());
        }
    }

    /// What each line of the request `id`, in the span `trace` where it is
    /// traced, is written through.
    pub(crate) fn logger(&self, id: Option<&RequestId>, trace: Option<SpanContext>) -> Logger {
        Logger::new(Arc::clone(&self.logs), id.cloned(), trace)
    }

    /// The id of the request with `headers`, where ids are on.
    pub(crate) fn id(&self, headers: &HeaderMap) -> Option<RequestId> {
        self.is_on(Stage::RequestIds).then(|| self.ids.of(headers))
    }

    /// Who reads the answer to the request of `parts`, put beside it for
    /// whatever answers it later.
    pub(crate) fn reader(&self, parts: &mut Parts) -> Option<Reading> {
        let (_, readers) = self.readers.as_ref()?;
        let reading = Reading(readers.reader(parts));
        parts.extensions.insert(reading.clone());
        Some(reading)
    }

    /// What each watch follows the request of `parts` and `id` with, as it
    /// begins.
    pub(crate) fn watching(
        &self,
        parts: &mut Parts,
        id: Option<&RequestId>,
    ) -> Vec<Box<dyn Watching>> {
        let watches = self.watches.iter();
        watches
            .filter_map(|watch| watch.request(parts, id))
            .collect()
    }

    /// What each watch follows the job `name`, run for `due`, with, as it
    /// begins.
    #[cfg(feature = "schedule")]
    pub(crate) fn watching_job(&self, name: &str, due: SystemTime) -> Vec<Box<dyn Watching>> {
        let watches = self.watches.iter();
        watches.filter_map(|watch| watch.job(name, due)).collect()
    }

    /// The refusal of a request with `headers` and a body of `length`
    /// bytes, where the body limit is on and the body, or the length its
    /// `Content-Length` announces, is longer than it: the announcement read
    /// as a host's [`Taken`](crate::Taken) reads it.
    pub(crate) fn oversized(&self, headers: &HeaderMap, length: usize) -> Option<Refusal> {
        if !self.is_on(Stage::BodyLimit) {
            return None;
        }
        let most = self.limits.most_body();
        taken::over(most, length, taken::announced(headers)).then_some(Refusal::TooLarge { most })
    }

    /// The refusal of a request with `headers` whose body goes by in pieces,
    /// where it says it is longer than one may be.
    pub(crate) fn outsized(&self, headers: &HeaderMap) -> Option<Refusal> {
        let most = self.limits.most_read().most();
        let over = taken::announced(headers).is_some_and(|announced| announced > most);
        over.then(|| BodyFault::TooLarge { most }.into())
    }

    /// The response `answered` is written as, with the request's id and its
    /// line in the log, and holding no connection where the request was a
    /// `HEAD`. Its body is there still, as what a `HEAD` is told of the
    /// answer of its `GET` is made of it.
    pub(crate) fn finish(&self, answered: Answered, said: &Said<'_>) -> Response {
        let reader = said.reader.as_ref().map(|reading| &*reading.0);
        let (mut response, told) = self.written(answered.0, reader);
        if let Some(names) = reader.and_then(Reader::varies) {
            vary_by(response.headers_mut(), names);
        }
        self.identify(response.headers_mut(), said.logger.id());
        let line = format!(
            "{} {} answered {}",
            said.method,
            said.route.unwrap_or(said.path),
            response.status().as_u16()
        );
        let fields = self.fields(response.status(), said);
        said.logger.write_own(Level::Info, &line, &fields);
        for (level, text, fields) in told {
            said.logger.write_own(level, &text, &fields);
        }
        if *said.method == Method::HEAD {
            // A `HEAD` is answered by its `GET`, and holds no connection
            // the `GET` would have.
            held::let_go(&mut response);
        }
        response
    }

    /// What the line of a request answered with `status` says beside its
    /// text, named as OpenTelemetry's conventions for HTTP name it: its
    /// method, its route's template, its status, and the status again as the
    /// error's type where it is a fault of the application's. How long it
    /// took, in seconds, is no convention's attribute, so its name is
    /// Moth's. Its path is none of them, as a path may hold a credential no
    /// rule knows.
    fn fields(&self, status: StatusCode, said: &Said<'_>) -> Vec<LogField> {
        let name = method_name(said.method);
        let mut fields = vec![field("http.request.method", name).said()];
        if name != said.method.as_str() {
            fields.push(field("http.request.method_original", said.method.as_str()).said());
        }
        if let Some(route) = said.route {
            fields.push(field("http.route", route).said());
        }
        fields.push(field("http.response.status_code", status.as_u16()).said());
        if status.is_server_error() {
            fields.push(field("error.type", status.as_str()).said());
        }
        // A clock set back while it was answered says nothing of how long
        // that took.
        let took = said.began.zip(self.logs.now()).map(|(began, now)| {
            let took = now.duration_since(began);
            took.as_secs_f64()
        });
        if let Some(took) = took.filter(|took| *took >= 0.0) {
            fields.push(field("moth.request.duration", took));
        }
        fields
    }

    /// `headers` with the header that names a request's id, of `id` where
    /// it has one.
    pub(crate) fn identify(&self, headers: &mut HeaderMap, id: Option<&RequestId>) {
        if let Some(id) = id
            && let Ok(value) = HeaderValue::from_str(id.as_str())
        {
            headers.insert(self.ids.header().clone(), value);
        }
    }

    /// The response `outcome` is written as, and what of it is logged
    /// beside the request's line: a refusal's kind and sentence, whatever
    /// answers it, and a problem's code, what happened and its detail.
    fn written(&self, outcome: Outcome, reader: Option<&dyn Reader>) -> (Response, Told) {
        match outcome {
            Outcome::Response(response) => (response, Told::new()),
            Outcome::Refused(refusal) => {
                let (mut response, beside) = self.refused(&refusal, reader);
                headed(&mut response, &refusal);
                let line = format!("refused as {}: {}", refusal.kind(), refusal.detailed());
                let kind = field("error.type", refusal.kind()).said();
                let mut told = vec![(level(refusal.status()), line, vec![kind])];
                told.extend(beside);
                (response, told)
            }
            #[cfg(feature = "problem")]
            Outcome::Problem(problem) => {
                let status = StatusCode::from_u16(problem.status())
                    .unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
                let mut response = if self.is_on(Stage::Problems) {
                    match reader.and_then(|reader| translated(&problem, reader)) {
                        Some((problem, language)) => {
                            in_language(self.wired(status, &problem), &language)
                        }
                        None => self.wired(status, &problem),
                    }
                } else {
                    empty(status)
                };
                if let Some(wait) = problem.retry_after()
                    && let Ok(value) = HeaderValue::from_str(&wait.as_secs().to_string())
                {
                    response.headers_mut().insert(RETRY_AFTER, value);
                }
                let told = match problem.detail() {
                    Some(detail) => format!("{problem} ({detail})"),
                    None => problem.to_string(),
                };
                let code = field("error.type", problem.code().as_str()).said();
                (response, vec![(level(status), told, vec![code])])
            }
        }
    }

    /// The response `refusal` is written as, before its own headers are
    /// put in it, and what is logged beside its line: as the application
    /// writes it, else as the problem the application names a code for,
    /// else as a problem of no code. One of the application's that panics
    /// writes nothing, and the next is asked.
    fn refused(&self, refusal: &Refusal, reader: Option<&dyn Reader>) -> (Response, Told) {
        let mut told = Told::new();
        let writer = self.writer.as_ref();
        let own = asked(
            || writer.and_then(|write| write(refusal, reader)),
            &mut told,
        );
        if let Some(response) = own {
            return (response, told);
        }
        let own = self.explainer.as_ref();
        let explained = asked(|| own.and_then(|explain| explain(refusal)), &mut told);
        if let Some(explained) = explained {
            let (response, beside) = self.written(explained.0, reader);
            told.extend(beside);
            return (response, told);
        }
        let status = refusal.status();
        let response = if self.is_on(Stage::Problems) {
            let sentence = refusal.sentence();
            let spoken = reader
                .zip(sentence)
                .and_then(|(reader, sentence)| reader.told(&sentence.said()));
            match spoken {
                Some(spoken) => {
                    let document = document::blank(refusal, Some(&spoken.text));
                    in_language(problem_json(status, document), &spoken.language)
                }
                None => problem_json(status, document::blank(refusal, None)),
            }
        } else {
            empty(status)
        };
        (response, told)
    }
}

#[cfg(feature = "problem")]
impl Pipeline {
    /// A response of `status` whose body is `problem` in the application's
    /// form.
    fn wired(&self, status: StatusCode, problem: &Problem) -> Response {
        let mut response = empty(status);
        *response.body_mut() = self.wire.document(problem).into_bytes();
        if let Ok(media) = HeaderValue::from_str(self.wire.media()) {
            response.headers_mut().insert(CONTENT_TYPE, media);
        }
        response
    }
}

/// What `ask` answers of a refusal, a function of the application's, or
/// nothing where it panicked, which is `told`.
fn asked<T>(ask: impl FnOnce() -> Option<T>, told: &mut Told) -> Option<T> {
    caught_at_once(ask).unwrap_or_else(|panic| {
        told.push((Level::Error, panic.line(), Vec::new()));
        None
    })
}

/// `response` with the headers `refusal` carries: the `Allow` of a `405`,
/// the `Retry-After` of a rate limit's, and what a feature crate's refusal
/// adds, such as a challenge, each in place of any the application wrote
/// of its name. A client needs each to know what to send next, so whatever
/// writes the refusal, none is lost and none is answered twice.
fn headed(response: &mut Response, refusal: &Refusal) {
    allow(response, refusal.allowed());
    if let Some(seconds) = refusal.retry_after()
        && let Ok(value) = HeaderValue::from_str(&seconds.to_string())
    {
        response.headers_mut().insert(RETRY_AFTER, value);
    }
    if let Some(headers) = refusal.headers() {
        // Each name goes once, before any of its values is put in: a refusal
        // may name two challenges, which are two values of one name.
        for name in headers.keys() {
            response.headers_mut().remove(name);
        }
        for (name, value) in headers {
            response.headers_mut().append(name.clone(), value.clone());
        }
    }
    for (name, value) in refusal.asks() {
        response.headers_mut().insert(
            http::HeaderName::from_static(name),
            HeaderValue::from_static(value),
        );
    }
}

/// `problem` in the language of `reader`, and which that is: every sentence
/// of it in one, or nothing.
#[cfg(feature = "problem")]
fn translated(problem: &Problem, reader: &dyn Reader) -> Option<(Problem, String)> {
    // The first sentence settles the language, and a cause that has none in
    // it stays as it was.
    let settled = OnceCell::new();
    let told = problem.translated(&|said| {
        let told = reader.told(said)?;
        let language = settled.get_or_init(|| told.language.clone());
        (*language == told.language).then_some(told.text)
    })?;
    Some((told, settled.into_inner()?))
}

/// `response`, its text said to be in `language`.
fn in_language(mut response: Response, language: &str) -> Response {
    if let Ok(language) = HeaderValue::from_str(language) {
        response.headers_mut().insert(CONTENT_LANGUAGE, language);
    }
    response
}

/// A response of `status` whose body is the problem document `document`.
fn problem_json(status: StatusCode, document: String) -> Response {
    let mut response = empty(status);
    *response.body_mut() = document.into_bytes();
    response
        .headers_mut()
        .insert(CONTENT_TYPE, HeaderValue::from_static(media::PROBLEM));
    response
}

/// How much an answer of `status` matters in the log: one of a fault of the
/// application's is an error, and any other a request's own.
fn level(status: StatusCode) -> Level {
    if status.is_server_error() {
        Level::Error
    } else {
        Level::Info
    }
}

#[cfg(test)]
mod tests;
