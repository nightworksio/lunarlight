//! What a request asks of a directory: the file its path names, and the grant
//! it carries.

use std::sync::Arc;

use http::header::CONTENT_TYPE;
use lunarlight_files::{Below, Names, PARAMETER};
use lunarlight_http::percent::decode_text;
use lunarlight_moth::{Extract, Incoming, Refusal, Wiring};

/// The most segments a path below a route has: one route is added for each
/// depth, as the router has no parameter that takes the rest of a path.
pub const MOST_DEPTH: usize = 16;

/// The name of the parameter that is the segment `at` of a path.
fn segment(at: usize) -> String {
    format!("s{at}")
}

/// The template of the paths `depth` segments below `prefix`.
pub(crate) fn template(prefix: &str, depth: usize) -> String {
    let segments = (1..=depth).map(|at| format!("/{{{}}}", segment(at)));
    segments.fold(prefix.to_owned(), |template, segment| template + &segment)
}

/// What a request asks of the directory.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Asked {
    /// The file.
    pub(crate) path: Below,
    /// Its method, as the grant names one.
    pub(crate) method: String,
    /// The grant, where it carries one.
    pub(crate) grant: Option<String>,
    /// What it says its body is.
    pub(crate) sent_as: Option<String>,
}

/// The path of `incoming` below the route, where each of its segments is a
/// name every platform takes. One that decodes to more than one segment, or to
/// none, names nothing.
fn path(incoming: &Incoming) -> Option<Below> {
    let values = (1..=MOST_DEPTH).map_while(|at| incoming.value(&segment(at)));
    let names: Option<Vec<String>> = values.map(|value| decode_text(value).ok()).collect();
    let names = names?;
    let path = Below::with(&names.join("/"), Names::Everywhere).ok()?;
    (path.segments() == names).then_some(path)
}

/// The grant in the query of `incoming`: none where it is named twice, as the
/// one checked might not be the one meant.
fn grant(incoming: &Incoming) -> Option<String> {
    let pairs = incoming.uri().query()?.split('&');
    let mut grants = pairs.filter_map(|pair| {
        let (name, value) = pair.split_once('=')?;
        (name == PARAMETER).then_some(value)
    });
    let grant = grants.next()?;
    grants.next().is_none().then(|| grant.to_owned())
}

impl<C> Extract<C> for Asked {
    type Refused = Refusal;

    fn wiring() -> Wiring {
        Wiring::nothing()
    }

    fn extract(incoming: &Incoming, _: &Arc<C>) -> Result<Self, Refusal> {
        let sent_as = incoming.headers().get(CONTENT_TYPE);
        Ok(Self {
            path: path(incoming).ok_or(Refusal::NotFound)?,
            method: incoming.method().as_str().to_owned(),
            grant: grant(incoming),
            sent_as: sent_as
                .and_then(|sent_as| sent_as.to_str().ok())
                .map(str::to_owned),
        })
    }
}
