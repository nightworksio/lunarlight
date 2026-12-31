//! A Moth application's database, answered over HTTP to the application's
//! other hosts: the route `lunarlight_store::remote::Server` answers at.

use std::sync::Arc;

use http::header::CACHE_CONTROL;
use http::{HeaderValue, StatusCode};
use lunarlight_clock::Clock;
use lunarlight_crypto::Verifier;
use lunarlight_http::{Headers, Method};
use lunarlight_moth::{Answer as _, Answered, App, Body, Hold, RouteError};
use lunarlight_store::Sql;
use lunarlight_store::remote::Server;
use lunarlight_webhook::Seen;

/// What an application gains with the `remote` feature: the database its
/// host holds, answered to the application's other hosts, whose
/// `lunarlight_store::remote::Client` asks it.
///
/// `app.answer_remote_sql(template, server)` routes a `POST` of `template`
/// to `server`, which checks the request's signature, runs the statements
/// it names from its catalog, and signs what it answers. Every failure is
/// one of its answers, which the route sends as it is.
///
/// The route reads the whole body, as a signature over it is checked
/// against the bytes received, and the application's own limit on a body
/// is the first a request is held to, before the server's
/// `Bounds::request_bytes`. An answer goes out with the headers the
/// application adds to every answer beside the server's, which sign
/// nothing. One compressed on its way out is read by no client, so each
/// says `Cache-Control: no-store, no-transform`: Moth packs no answer that
/// is not to be stored, and a platform that packs on its own, as
/// Cloudflare's does, transforms none that says `no-transform`.
///
/// ```text
/// let terms = Terms::new(catalog, Shared::new(key)?);
/// let seen = KvSeen::new(host.kv("seen"), clock.clone(), vec!["sql".to_owned()])?;
/// let server = Server::new(host.sql(), terms, verifier, clock, seen)?;
/// let app = App::new(context).answer_remote_sql("/sql", server)?;
/// ```
pub trait AppRemoteSql: Sized {
    /// The application, with a `POST` of `template` answered by `server`.
    ///
    /// # Errors
    ///
    /// As the application's `App::route` says: where `template` is no
    /// path's, or a route of it is there already.
    fn answer_remote_sql<S, V, C, N>(
        self,
        template: &str,
        server: Server<S, V, C, N>,
    ) -> Result<Self, RouteError>
    where
        S: Sql + Send + 'static,
        V: Verifier + Send + 'static,
        C: Clock + Send + 'static,
        N: Seen + Send + 'static;
}

impl<A: Send + Sync + 'static, Holding: Hold> AppRemoteSql for App<A, Holding> {
    fn answer_remote_sql<S, V, C, N>(
        self,
        template: &str,
        server: Server<S, V, C, N>,
    ) -> Result<Self, RouteError>
    where
        S: Sql + Send + 'static,
        V: Verifier + Send + 'static,
        C: Clock + Send + 'static,
        N: Seen + Send + 'static,
    {
        let server = Arc::new(server);
        self.post(template, move |headers: Headers, body: Body| {
            let server = Arc::clone(&server);
            async move { answered(&server, &headers, &body.0).await }
        })
    }
}

/// What every answer of the route says of its caching: nothing keeps it,
/// and nothing between transforms it, packing included.
const UNPACKED: &str = "no-store, no-transform";

/// What `server` answers the request of `headers` and `body` with, as the
/// application sends an answer.
async fn answered<S, V, C, N>(
    server: &Server<S, V, C, N>,
    headers: &Headers,
    body: &[u8],
) -> Answered
where
    S: Sql,
    V: Verifier,
    C: Clock,
    N: Seen,
{
    // The route is a `POST`'s alone: the application answers any other
    // method `405` before it is here.
    let answer = server.answer(Method::Post, headers, body).await;
    match answer.expose_http() {
        Ok(mut answer) => {
            let kept = HeaderValue::from_static(UNPACKED);
            answer.headers_mut().insert(CACHE_CONTROL, kept);
            answer.answer()
        }
        // The server writes a status of its own, headers of its own and a
        // whole body, so this is no answer it gave: an answer that cannot
        // be sent is the host's fault, and the client takes it as one it
        // cannot read.
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.answer(),
    }
}
