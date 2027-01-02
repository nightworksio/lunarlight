//! What answers a request: its route, found once.

use std::sync::Arc;

use http::{Method, Uri};
use lunarlight_http::PathTemplate;

use super::{Answers, App};
use crate::held::Hold;
use crate::router::Found;

/// What a request's method and path lead to, looked for once, as the request
/// reaches the application: whatever asks it afterwards, of how its body is
/// read or of who answers it, is told the same.
///
/// An admission or an [`App::before`] that changes the path of a request so
/// changes what is read of it, and not its route.
pub(super) struct Routed<'a, C> {
    /// What the table finds.
    pub(super) found: Found<'a, Answers<C>>,
    /// The value of each parameter of its route's template, by its name.
    pub(super) values: Vec<(String, String)>,
    /// Whether what answers it reads its body piece by piece.
    pub(super) pieces: bool,
}

impl<C: Send + Sync + 'static, K: Hold> App<C, K> {
    /// What the request of `method` to `uri` leads to.
    pub(super) fn routed(&self, method: &Method, uri: &Uri) -> Routed<'_, C> {
        let path = uri.path();
        let found = self.router.find(method, path, &mut 0);
        let pieces = &self.pipeline.pieces;
        let pieces = match &found {
            Found::Route(route) => {
                let mut routes = pieces.routes.iter();
                routes.any(|template| Arc::ptr_eq(template, &route.template))
            }
            Found::Unrouted => self.has_fallback() && pieces.fallback,
            Found::Unallowed(_) => false,
        };
        let values = match &found {
            Found::Route(route) => named(&route.template, path),
            Found::Unrouted | Found::Unallowed(_) => Vec::new(),
        };
        Routed {
            found,
            values,
            pieces,
        }
    }
}

/// The value `path` gives each parameter of `template`, which it matches.
fn named(template: &PathTemplate, path: &str) -> Vec<(String, String)> {
    let values = template.matches(path).unwrap_or_default().into_iter();
    values
        .map(|(name, value)| (name.to_owned(), value.to_owned()))
        .collect()
}
