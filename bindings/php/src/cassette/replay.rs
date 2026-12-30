//! `Lunarlight\Cassette\Replay`, a cassette played back, and `Matching`,
//! when a request is the one that was recorded.

use std::task::Poll;

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::ZendHashTable;
use lunarlight_http::Http as _;

use super::{Cassette, Strayed};
use crate::failure;
use crate::http::{HttpError, PathTemplate, Request, Response, held, held_by};

/// When a request is the one that was recorded: always by its method, its
/// URL and its body, and beside them by what this says.
#[php_class]
#[php(name = "Lunarlight\\Cassette\\Matching")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[derive(Default, Clone)]
pub struct Matching {
    paths: Vec<lunarlight_http::PathTemplate>,
    query: Option<Vec<String>>,
    headers: Vec<String>,
}

#[php_impl]
impl Matching {
    /// By `paths`, a list of `Http\PathTemplate`, such as `/notes/{id}`,
    /// that two paths are the same for; by `query`, the keys the query is
    /// compared by, or all of it where it is left out; and by `headers`, the
    /// names of those that are compared.
    ///
    /// # Errors
    ///
    /// A `TypeError` where a path is no `PathTemplate`.
    pub fn __construct(
        paths: Option<&ZendHashTable>,
        query: Option<Vec<String>>,
        headers: Option<Vec<String>>,
    ) -> Result<Self, PhpException> {
        let paths = paths.into_iter().flat_map(ZendHashTable::values);
        let paths = paths.map(|path| {
            let wanted = "a PathTemplate was expected";
            held_by::<PathTemplate, _>(path, wanted, |path| path.0.as_ref())
        });
        Ok(Self {
            paths: paths.collect::<Result<_, _>>()?,
            query,
            headers: headers.unwrap_or_default(),
        })
    }

    /// The templates two paths are the same for, as each is written.
    #[php(getter)]
    pub fn get_paths(&self) -> Vec<String> {
        let paths = self.paths.iter().map(|path| path.as_str().to_owned());
        paths.collect()
    }

    /// The keys the query is compared by, or nothing for all of it.
    #[php(getter)]
    pub fn get_query(&self) -> Option<Vec<String>> {
        self.query.clone()
    }

    /// The headers that are compared.
    #[php(getter)]
    pub fn get_headers(&self) -> Vec<String> {
        self.headers.clone()
    }
}

impl Matching {
    /// The rules, as the crate compares by them.
    fn made(&self) -> lunarlight_cassette::Matching {
        let mut matching = lunarlight_cassette::Matching::default();
        for template in &self.paths {
            matching = matching.path(template.clone());
        }
        if let Some(keys) = &self.query {
            let keys: Vec<&str> = keys.iter().map(String::as_str).collect();
            matching = matching.query(&keys);
        }
        for name in &self.headers {
            matching = matching.header(name);
        }
        matching
    }
}

/// A cassette played back: each request is answered with what was recorded
/// for the request it matches. Each exchange answers once and has to be
/// asked for, unless it is told otherwise.
#[php_class]
#[php(name = "Lunarlight\\Cassette\\Replay")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Replay(lunarlight_cassette::Replay);

#[php_impl]
impl Replay {
    /// A replay of `cassette` by `matching`. With `repeating`, the last
    /// exchange that matches answers again and none has to be asked for;
    /// with `in_order`, requests come in the order they were recorded in;
    /// and with `strays_answered`, a request the cassette holds no answer to
    /// passes at `finish()`.
    #[php(defaults(repeating = false, in_order = false, strays_answered = false))]
    pub fn __construct(
        cassette: &Cassette,
        matching: Option<&Matching>,
        repeating: bool,
        in_order: bool,
        strays_answered: bool,
    ) -> Self {
        let matching = matching.map(Matching::made).unwrap_or_default();
        let mut replay = lunarlight_cassette::Replay::new(cassette.0.clone()).matching(matching);
        if repeating {
            replay = replay.repeating();
        }
        if in_order {
            replay = replay.in_order();
        }
        if strays_answered {
            replay = replay.strays_answered();
        }
        Self(replay)
    }

    /// What `request` was answered with when it was recorded.
    ///
    /// # Errors
    ///
    /// An `Http\HttpError`: `Refused` where the cassette holds no answer to
    /// it, the way it was recorded as unanswered, or as every client refuses
    /// a request it cannot send.
    pub fn send(&self, request: &Request) -> Result<Response, PhpException> {
        let request = held(request.0.as_ref())?;
        // The replay answers at once.
        let mut answered = None;
        if let Poll::Ready(answer) = lunarlight_port::poll_once(self.0.send(request.clone())) {
            answered = Some(answer);
        }
        answered
            .ok_or(("the request cannot be answered", "the replay waited"))
            .map_err(failure::unmet)?
            .map(|answer| Response(Some(answer)))
            .map_err(HttpError::thrown)
    }

    /// Ends the replay, where every request was one the cassette holds and
    /// every exchange that had to be asked for was.
    ///
    /// # Errors
    ///
    /// A `Strayed` that names each that was not.
    pub fn finish(&self) -> Result<(), PhpException> {
        self.0.finish().map_err(Strayed::thrown)
    }
}
