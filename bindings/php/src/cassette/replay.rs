//! `Lunarlight\Cassette\Replay`, a cassette played back, and `Matching`,
//! when a request is the one that was recorded.

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::ZendHashTable;
use lunarlight_bridge::cassette as bridge;
use serde_json::{Value, json};

use super::sent::{replied, sent, unanswered};
use super::{Cassette, Strayed};
use crate::failure;
use crate::http::{PathTemplate, Request, Response, held, held_by};

/// When a request is the one that was recorded: always by its method, its
/// URL and its body, and beside them by what this says.
#[php_class]
#[php(name = "Lunarlight\\Cassette\\Matching")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[derive(Default, Clone)]
pub struct Matching {
    paths: Vec<String>,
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
                .map(|path| path.as_str().to_owned())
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
        self.paths.clone()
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
    /// The rules, as the bridge reads them, which refuses a query that is
    /// null: all of it is one that is left out.
    fn given(&self) -> Value {
        let mut given = json!({ "paths": self.paths, "headers": self.headers });
        if let (Some(query), Value::Object(rules)) = (&self.query, &mut given) {
            rules.insert("query".to_owned(), json!(query));
        }
        given
    }
}

/// A cassette played back: each request is answered with what was recorded
/// for the request it matches. Each exchange answers once and has to be
/// asked for, unless it is told otherwise.
#[php_class]
#[php(name = "Lunarlight\\Cassette\\Replay")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Replay(bridge::Replay);

#[php_impl]
impl Replay {
    /// A replay of `cassette` by `matching`. With `repeating`, the last
    /// exchange that matches answers again and none has to be asked for;
    /// with `in_order`, requests come in the order they were recorded in;
    /// and with `strays_answered`, a request the cassette holds no answer to
    /// passes at `finish()`.
    ///
    /// # Errors
    ///
    /// An `Error` where the bridge refuses the rules, which are made of what
    /// it reads.
    #[php(defaults(repeating = false, in_order = false, strays_answered = false))]
    pub fn __construct(
        cassette: &Cassette,
        matching: Option<&Matching>,
        repeating: bool,
        in_order: bool,
        strays_answered: bool,
    ) -> Result<Self, PhpException> {
        let rules = json!({
            "matching": matching.cloned().unwrap_or_default().given(),
            "repeating": repeating,
            "in_order": in_order,
            "strays_answered": strays_answered,
        });
        // Made before it is known to be needed, as the bridge reads the rules
        // written here, and a closure for it would be code no replay runs.
        let unmade = failure::failed("the replay cannot be made", "its rules were not read");
        let replay = bridge::Replay::new(&cassette.0, &rules.to_string());
        replay.map(Self).or(Err(unmade))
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
        let (given, lent) = sent(request)?;
        let answered = self.0.send(&given, &lent.all());
        let answered = answered.map_err(|failure| unanswered(&failure, request))?;
        Ok(Response(Some(replied(&answered, request)?)))
    }

    /// Ends the replay, where every request was one the cassette holds and
    /// every exchange that had to be asked for was.
    ///
    /// # Errors
    ///
    /// A `Strayed` that names each that was not.
    pub fn finish(&self) -> Result<(), PhpException> {
        let finished = self.0.finish();
        finished.map_err(|strayed| Strayed::thrown(&strayed))
    }
}
