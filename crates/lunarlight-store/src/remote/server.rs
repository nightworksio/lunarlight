//! The half of a remote database that answers: a host's own [`Sql`],
//! asked by name over HTTP.

use std::fmt;

use lunarlight_clock::Clock;
use lunarlight_crypto::Verifier;
use lunarlight_http::{Headers, Method, Response, media, status};
use lunarlight_secret::SecretText;
use lunarlight_webhook::{Seen, VerifyError};

use super::signed::{self, MOST_ID_BYTES};
use super::{Terms, wire};
use crate::error::{FailedKind, StoreError};
use crate::sql::Sql;

/// What a request the server does not take as signed is told, whatever
/// the reason: a key it holds none of, a time too far from its own, an id
/// it took before. A stranger learns nothing of which.
const NOT_TAKEN: &str = "the request is not signed as the remote database takes one";

/// The server of a remote database: it answers each request a
/// [`Client`](super::Client) sends from the host's own [`Sql`].
///
/// A host routes the requests to one address to [`answer`](Self::answer)
/// and sends what it answers. Each request is held, in this order:
///
/// 1. to being a `POST`, or it is answered `405`;
/// 2. to the bounds of the [`Terms`] in its bytes, or it is answered
///    `413`, before anything else is read of it;
/// 3. to a signature under one of the terms' keys, at a time within their
///    bounds, for an id the server's [`Seen`] has not seen, which it
///    remembers for as long as that time is taken, or it is answered
///    `401`, the same whichever failed;
/// 4. to naming statements of the terms' catalog, each with as many
///    values as it names parameters, or it is answered `400`;
///
/// and only then are the catalog's own texts of those statements run, in
/// one transaction, with the request's values as their parameters. The
/// first three are answered unsigned, as a request that may be no client's
/// is; every other answer is signed for the request's id, the database's
/// refusals among them.
///
/// A host keeps the address of this server apart from those it serves to
/// browsers, and hands it the body as the request carried it, unparsed:
/// the signature covers those bytes.
pub struct Server<S, V, C, N> {
    sql: S,
    terms: Terms,
    verifier: V,
    clock: C,
    seen: N,
}

impl<S: Sql, V, C, N> Server<S, V, C, N> {
    /// The server of `sql` under `terms`, which checks signatures with
    /// `verifier`, judges their time and signs at the time `clock` tells,
    /// and remembers each request it took in `seen`.
    ///
    /// The `seen` is shared by every process that serves the same
    /// database, as a replay is sent to whichever of them did not take the
    /// first, and keeps an id for as long as the terms take its time.
    ///
    /// # Errors
    ///
    /// Refused where the catalog of `terms` is written in another dialect
    /// than `sql` speaks.
    pub fn new(sql: S, terms: Terms, verifier: V, clock: C, seen: N) -> Result<Self, StoreError> {
        if sql.dialect() != terms.catalog().dialect() {
            let why = "the catalog is written in another dialect than the database speaks";
            return Err(StoreError::refused(why));
        }
        Ok(Self {
            sql,
            terms,
            verifier,
            clock,
            seen,
        })
    }

    /// The terms it answers under.
    #[must_use]
    pub const fn terms(&self) -> &Terms {
        &self.terms
    }
}

/// The ports are not shown.
impl<S, V, C, N> fmt::Debug for Server<S, V, C, N> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Server")
            .field("terms", &self.terms)
            .finish_non_exhaustive()
    }
}

impl<S, V, C, N> Server<S, V, C, N>
where
    S: Sql,
    V: Verifier,
    C: Clock,
    N: Seen,
{
    /// What the request sent with `method`, `headers` and `body` is
    /// answered with.
    ///
    /// Every failure is an answer: a host sends it as it is, and logs its
    /// status where it logs one.
    pub fn answer<'a>(
        &'a self,
        method: Method,
        headers: &'a Headers,
        body: &'a [u8],
    ) -> impl Future<Output = Response> + Send + 'a {
        self.answered(method, headers, body)
    }

    async fn answered(&self, method: Method, headers: &Headers, body: &[u8]) -> Response {
        if method != Method::Post {
            let why = "a remote database is asked with a POST";
            let mut refused = unsigned(status::METHOD_NOT_ALLOWED, why);
            refused.headers.add("allow", SecretText::plain("POST"));
            return refused;
        }
        let bounds = self.terms.most();
        if body.len() > bounds.most_request_bytes() {
            let why = "the request is longer than the remote database reads";
            return unsigned(status::CONTENT_TOO_LARGE, why);
        }
        let keys = self.terms.shared().accepted();
        let Ok(verified) =
            signed::checked(&self.verifier, &bounds, headers, body, &keys, &self.clock).await
        else {
            return unsigned(status::UNAUTHORIZED, NOT_TAKEN);
        };
        // The client draws an id of letters, digits, `_` and `-`, and never
        // a long one. An answer cannot be signed for one with a full stop,
        // a space or a byte past ASCII, and the store of what was seen is
        // not made to keep a long one.
        let id = match signed::id_of(&verified) {
            Some(id) if is_id(id) => id.to_owned(),
            Some(_) | None => return unsigned(status::UNAUTHORIZED, NOT_TAKEN),
        };
        match verified.once(&self.seen, self.clock.now()).await {
            Ok(_) => {}
            Err(VerifyError::Unkept { .. }) => {
                let why = "the host could not tell whether it took the request before";
                let error = StoreError::unavailable(why);
                return self
                    .signed(&id, status::UNAVAILABLE, wire::error(&error))
                    .await;
            }
            Err(_) => return unsigned(status::UNAUTHORIZED, NOT_TAKEN),
        }
        let statements = match wire::read_request(body, self.terms.catalog(), &bounds) {
            Ok(statements) => statements,
            Err(error) => {
                return self
                    .signed(&id, status::BAD_REQUEST, wire::error(&error))
                    .await;
            }
        };
        match self.sql.transaction(statements).await {
            Ok(answers) => {
                let answered = wire::answers(&answers);
                if answered.len() > bounds.most_answer_bytes() {
                    let error = StoreError::unavailable(concat!(
                        "the answer is longer than the remote database sends, ",
                        "and what the statements changed was kept"
                    ));
                    let status = status::SERVER_ERROR;
                    return self.signed(&id, status, wire::error(&error)).await;
                }
                self.signed(&id, status::OK, answered).await
            }
            Err(error) => {
                let status = status_of(error.failed());
                self.signed(&id, status, wire::error(&error)).await
            }
        }
    }

    /// `body`, answered with `status` and signed for the request of `id`.
    async fn signed(&self, id: &str, status: u16, body: String) -> Response {
        let key = self.terms.shared().signing();
        match signed::signed(key, id, body.as_bytes(), self.clock.now()).await {
            Ok(mut headers) => {
                headers.add("content-type", SecretText::plain(media::JSON));
                Response::new(status, headers, body)
            }
            // A clock before 1970 is the one thing that leaves an answer
            // unsigned, as the id is held to what can be signed for. The
            // client is told nothing it can take, and takes what it asked
            // as perhaps kept.
            Err(_) => unsigned(status::SERVER_ERROR, "the host could not sign its answer"),
        }
    }
}

/// Whether `id` is one a client draws: 1 to [`MOST_ID_BYTES`] of the
/// ASCII letters and digits, `_` and `-`.
fn is_id(id: &str) -> bool {
    (1..=MOST_ID_BYTES).contains(&id.len())
        && id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-'))
}

/// The status an answer of the database's failure is sent with: a
/// refusal, which will be refused again, or a failure that may pass, or
/// one of the host's configuration. The client reads the kind from the
/// body, and the status is for what logs the host's answers.
const fn status_of(failed: FailedKind) -> u16 {
    match failed {
        FailedKind::Refused | FailedKind::Foreign => status::UNPROCESSABLE,
        FailedKind::Unavailable | FailedKind::Standby => status::UNAVAILABLE,
        FailedKind::Unaddressed => status::SERVER_ERROR,
    }
}

/// An answer that is not signed: to a request that is no client's, or
/// that the server could not sign for.
fn unsigned(status: u16, why: &str) -> Response {
    let mut headers = Headers::new();
    headers.add("content-type", SecretText::plain(media::JSON));
    Response::new(status, headers, wire::error(&StoreError::refused(why)))
}
