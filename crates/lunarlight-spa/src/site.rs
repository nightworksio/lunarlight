//! An app that was checked, answering requests.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::ops::Range;

use lunarlight_http::coding::ACCEPT_ENCODING;
use lunarlight_http::range::{self, Part};
use lunarlight_http::status::{METHOD_NOT_ALLOWED, NOT_MODIFIED, RANGE_NOT_SATISFIABLE};
use lunarlight_http::{Conditions, Headers, Method, PathTemplate, Weighed};

use crate::answer::{Answer, Header, Whole};
use crate::asset::ending;
use crate::content::{Content, Form};

/// The status of a request for a version that is not the one there (RFC
/// 9110, section 15.5.13).
const PRECONDITION_FAILED: u16 = 412;

/// The methods a file is read with.
const READS: &str = "GET, HEAD";

/// An app whose every file and path was checked, made by
/// [`Spa::site`](crate::Spa::site): what answers its requests.
///
/// It holds everything in memory and waits for nothing, so any host may
/// answer from it, on any thread.
#[derive(Clone)]
pub struct Site {
    pub(crate) assets: BTreeMap<String, Served>,
    /// What the names of its files end in, as `ending` reads it.
    pub(crate) endings: BTreeSet<String>,
    pub(crate) page: Served,
    pub(crate) paths: Vec<PathTemplate>,
    pub(crate) security: Vec<(&'static str, String)>,
}

impl Site {
    /// The answer to a request of `method` for `path`, as the request wrote
    /// it and without its query, with `headers`; nothing where the path is
    /// none of the app's, which is the application's to answer, `404` where
    /// nothing else of it does.
    ///
    /// - A file is found by its whole path, before the page, and by no
    ///   other spelling of it: a path is compared as it is written, so one
    ///   with an escape or in another case names no file, and nothing is
    ///   looked for on a disk.
    /// - The page answers each path of [`Spa::path`](crate::Spa::path), but
    ///   for one that a parameter made to end as a file of the app does: a
    ///   file that is not there.
    /// - A `HEAD` is answered as the `GET` is, without the bytes. Any other
    ///   method is a `405`.
    /// - The coding is the one the client's `Accept-Encoding` weighs most
    ///   among those the file was packed in, each with an `ETag` of its own;
    ///   a file that has any says `Vary: Accept-Encoding` whichever it is
    ///   answered in.
    /// - Conditions are weighed as RFC 9110, section 13, orders them, `304`
    ///   and `412`, and then a `Range`, `206` and `416`, over the bytes as
    ///   they are packed, as section 14 counts them.
    ///
    /// Every answer carries the headers of
    /// [`security_headers`](Self::security_headers), a script's too: a
    /// worker is held to the policy of its own script's answer.
    #[must_use]
    pub fn answer(&self, method: &str, path: &str, headers: &Headers) -> Option<Answer<'_>> {
        let served = self.served(path)?;
        let answer = match method {
            "GET" => served.answer(Method::Get, headers),
            "HEAD" => served.answer(Method::Head, headers),
            _ => {
                let headers = vec![("allow", Cow::Borrowed(READS)), length_of(&[])];
                Answer::new(METHOD_NOT_ALLOWED, headers)
            }
        };
        Some(answer.with(&self.security))
    }

    /// Every path it answers, its files' first and then the page's, each as
    /// a path template: what an application that routes by a table of its
    /// own adds a route for.
    pub fn paths(&self) -> impl Iterator<Item = &str> {
        let files = self.assets.keys().map(String::as_str);
        files.chain(self.paths.iter().map(PathTemplate::as_str))
    }

    /// The security headers of each answer, its policy first.
    ///
    /// `Strict-Transport-Security` is not among them: whether a client came
    /// over TLS is known by whoever ends the connection, who says it.
    #[must_use]
    pub fn security_headers(&self) -> &[(&'static str, String)] {
        &self.security
    }

    /// What is served at `path`, where anything is.
    fn served(&self, path: &str) -> Option<&Served> {
        if let Some(asset) = self.assets.get(path) {
            return Some(asset);
        }
        let gone = ending(path).is_some_and(|ending| self.endings.contains(&ending));
        let own = self.paths.iter().any(|template| {
            let values = template.matches(path);
            values.is_some_and(|values| values.is_empty() || !gone)
        });
        own.then_some(&self.page)
    }
}

/// How many files it has and its paths, and nothing of what they hold.
impl fmt::Debug for Site {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let paths: Vec<&str> = self.paths.iter().map(PathTemplate::as_str).collect();
        f.debug_struct("Site")
            .field("files", &self.assets.len())
            .field("paths", &paths)
            .finish_non_exhaustive()
    }
}

/// One thing that is served: a file, or the page.
#[derive(Debug, Clone)]
pub(crate) struct Served {
    content: Content,
    media: String,
    kept: &'static str,
}

impl Served {
    /// `content`, said to be `media`, with the `Cache-Control` `kept`.
    pub(crate) const fn new(content: Content, media: String, kept: &'static str) -> Self {
        Self {
            content,
            media,
            kept,
        }
    }

    /// The answer to a request that reads it, by `method` and with
    /// `headers`.
    fn answer(&self, method: Method, headers: &Headers) -> Answer<'_> {
        let accepted = listed(headers, ACCEPT_ENCODING);
        let (coding, form) = self.content.chosen(accepted.as_deref());
        let revision = form.revision();
        let packed = !self.content.packed.is_empty();
        let varied = packed.then_some(("vary", Cow::Borrowed(ACCEPT_ENCODING)));
        let conditions = Conditions::read(method.as_str(), headers);
        match conditions.weigh(Some(revision)) {
            Weighed::Failed => {
                let headers = [length_of(&[])].into_iter().chain(varied).collect();
                return Answer::new(PRECONDITION_FAILED, headers);
            }
            Weighed::NotModified => {
                let headers = self.version(form).chain(varied).collect();
                let whole = Whole {
                    coding,
                    media: &self.media,
                    length: form.bytes().len(),
                };
                return Answer::new(NOT_MODIFIED, headers).standing_for(whole);
            }
            Weighed::Holds => {}
        }
        let asked = if conditions.lets_a_part_of(revision) {
            range::answer(method, headers, form.length())
        } else {
            range::Answer::Whole
        };
        let named = asked.content_range();
        let ranged = named.map(|range| ("content-range", Cow::Owned(range.to_string())));
        let ranged = [("accept-ranges", Cow::Borrowed("bytes"))]
            .into_iter()
            .chain(ranged);
        if asked.status() == RANGE_NOT_SATISFIABLE {
            let headers = ranged.chain([length_of(&[])]).chain(varied).collect();
            return Answer::new(RANGE_NOT_SATISFIABLE, headers);
        }
        let part = named.and_then(|range| range.part());
        let span = part.map_or(0..form.bytes().len(), span_of);
        let bytes = form.bytes().get(span.clone()).unwrap_or_default();
        let coded = coding.map(|coding| ("content-encoding", Cow::Borrowed(coding.name())));
        let headers = self
            .version(form)
            .chain(varied)
            .chain(ranged)
            .chain([("content-type", Cow::Borrowed(self.media.as_str()))])
            .chain(coded)
            .chain([length_of(bytes)])
            .collect();
        let answer = Answer::new(asked.status(), headers);
        if method.answered_with_body() {
            answer.with_body(bytes, form.kept(span))
        } else {
            answer
        }
    }

    /// How long it is kept, and the version `form` is.
    fn version<'s>(&self, form: &'s Form) -> impl Iterator<Item = Header<'s>> + use<'s> {
        let kept = ("cache-control", Cow::Borrowed(self.kept));
        [kept, ("etag", Cow::Borrowed(form.etag()))].into_iter()
    }
}

/// The `content-length` of `body`.
fn length_of(body: &[u8]) -> Header<'static> {
    ("content-length", Cow::Owned(body.len().to_string()))
}

/// The lines of the header `name` as one list, or nothing where it was not
/// sent.
fn listed(headers: &Headers, name: &str) -> Option<String> {
    let lines: Vec<String> = headers
        .all(name)
        .map(|value| value.expose().to_string())
        .collect();
    (!lines.is_empty()).then(|| lines.join(", "))
}

/// Where the bytes that are `part` of a body lie in it.
fn span_of(part: Part) -> Range<usize> {
    let at = |position: u64| usize::try_from(position).unwrap_or(usize::MAX);
    at(part.first())..at(part.last()).saturating_add(1)
}

#[cfg(test)]
mod tests;
