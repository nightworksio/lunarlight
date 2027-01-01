//! What a request asks of a directory: the file its path names, and the grant
//! it carries.

use std::sync::Arc;

use http::header::CONTENT_TYPE;
use lunarlight_files::{Below, Names, PARAMETER};
use lunarlight_http::percent::decode_text;
use lunarlight_moth::{Extract, Incoming, Refusal, Wiring};

/// The name of the parameter that is the path below the route.
const PATH: &str = "path";

/// The template of every path below `prefix`.
pub(crate) fn template(prefix: &str) -> String {
    format!("{prefix}/{{+{PATH}}}")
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
    let segments = incoming.value(PATH)?.split('/');
    let names: Option<Vec<String>> = segments.map(|segment| decode_text(segment).ok()).collect();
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
