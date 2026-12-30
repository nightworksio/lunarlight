//! The half of a remote database that asks: a [`Sql`] whose transactions
//! another host runs.

use std::fmt;

use lunarlight_clock::Clock;
use lunarlight_crypto::Verifier;
use lunarlight_encoding::encode_base64url;
use lunarlight_http::{Http, Method, Request, Response, media, status};
use lunarlight_rand::Random;
use lunarlight_secret::SecretText;

use super::signed;
use super::{Terms, wire};
use crate::error::StoreError;
use crate::sql::{Answer, Answers, Dialect, Sql, Statement};

/// How many random bytes a request's id is drawn from: as many as nobody
/// draws twice.
const ID_BYTES: usize = 16;

/// The statuses a server answers with before it runs anything, and signs
/// nothing for: a request it does not take as signed, one not sent as a
/// `POST`, and one too long to read.
const UNSIGNED: [u16; 3] = [
    status::UNAUTHORIZED,
    status::METHOD_NOT_ALLOWED,
    status::CONTENT_TOO_LARGE,
];

/// A [`Sql`] whose transactions a [`Server`](super::Server) on another
/// host runs, sent through an [`Http`].
///
/// Each statement is looked up in the catalog of its [`Terms`] by its text
/// and by what it answers, and sent by its name with its values, so a
/// statement the catalog does not hold is refused before anything is sent.
/// Each request is signed under the key of its terms, with an id drawn
/// from its [`Random`] at the time its [`Clock`] tells, and its answer is
/// taken only where it is signed under one of the keys, for that id, at a
/// time within the terms' bounds, which its [`Verifier`] and its clock
/// check.
///
/// What it answers means what any database's answer does: a refusal is
/// a statement the host's database refused, or a request the host did not
/// take, and nothing was kept; where the host could not be reached, or its
/// answer was not one it signed, the transaction may have been kept all
/// the same.
pub struct Client<H, V, R, C> {
    url: SecretText,
    terms: Terms,
    http: H,
    verifier: V,
    random: R,
    clock: C,
}

impl<H, V, R, C> Client<H, V, R, C> {
    /// A client of the server at `url`, under `terms`, which sends through
    /// `http`, checks answers with `verifier`, draws ids from `random` and
    /// signs at the time `clock` tells.
    ///
    /// # Errors
    ///
    /// Unaddressed where `url` is not `https`, or `http` to this machine's
    /// own loopback address: a request's values and its answer's rows
    /// travel in the clear otherwise. The reason quotes none of it.
    pub fn new(
        url: impl Into<SecretText>,
        terms: Terms,
        http: H,
        verifier: V,
        random: R,
        clock: C,
    ) -> Result<Self, StoreError> {
        let url = url.into();
        if !private(&url.expose()) {
            let why = "a remote database is reached over https, or over http on loopback";
            return Err(StoreError::unaddressed(why));
        }
        Ok(Self {
            url,
            terms,
            http,
            verifier,
            random,
            clock,
        })
    }

    /// The terms it asks under.
    #[must_use]
    pub const fn terms(&self) -> &Terms {
        &self.terms
    }
}

/// Whether `url` keeps what it carries between the two hosts: `https`, or
/// `http` to a loopback address, which leaves no machine.
fn private(url: &str) -> bool {
    if url.starts_with("https://") {
        return true;
    }
    let Some(rest) = url.strip_prefix("http://") else {
        return false;
    };
    ["localhost", "127.0.0.1", "[::1]"].iter().any(|host| {
        rest.strip_prefix(host)
            .is_some_and(|after| after.is_empty() || after.starts_with([':', '/']))
    })
}

/// The address is shown with every secret in it withheld, and the ports
/// not at all.
impl<H, V, R, C> fmt::Debug for Client<H, V, R, C> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Client")
            .field("url", &self.url)
            .field("terms", &self.terms)
            .finish_non_exhaustive()
    }
}

impl<H, V, R, C> Sql for Client<H, V, R, C>
where
    H: Http,
    V: Verifier,
    R: Random,
    C: Clock,
{
    fn dialect(&self) -> Dialect {
        self.terms.catalog().dialect()
    }

    fn transaction(
        &self,
        statements: Vec<Statement>,
    ) -> impl Future<Output = Result<Vec<Answer>, StoreError>> + Send {
        self.sent(statements)
    }
}

impl<H, V, R, C> Client<H, V, R, C>
where
    H: Http,
    V: Verifier,
    R: Random,
    C: Clock,
{
    async fn sent(&self, statements: Vec<Statement>) -> Result<Vec<Answer>, StoreError> {
        if statements.is_empty() {
            return Ok(Vec::new());
        }
        let bounds = self.terms.most();
        if statements.len() > bounds.most_statements() {
            let why = "the transaction holds more statements than the remote database takes";
            return Err(StoreError::refused(why));
        }
        let mut named = Vec::with_capacity(statements.len());
        for (place, statement) in statements.iter().enumerate() {
            let refused =
                |why: &str| StoreError::refused(why).at_statement(place.saturating_add(1));
            let allowed = self.terms.catalog().written(statement).ok_or_else(|| {
                refused("the remote database's catalog allows no statement written so")
            })?;
            if statement.params.len() > bounds.most_values() {
                return Err(refused(
                    "it is handed more values than the remote database takes",
                ));
            }
            if statement.params.len() != allowed.parameters {
                return Err(refused(&format!(
                    "it is handed {} values for its {} parameters",
                    statement.params.len(),
                    allowed.parameters
                )));
            }
            named.push((allowed.name.as_str(), statement.params.as_slice()));
        }
        let body = wire::request(named);
        if body.len() > bounds.most_request_bytes() {
            let why = "the request is longer than the remote database reads";
            return Err(StoreError::refused(why));
        }
        let id = self.id()?;
        let headers = signed::signed(
            self.terms.shared().signing(),
            &id,
            body.as_bytes(),
            self.clock.now(),
        )
        .await
        .map_err(|unsigned| {
            StoreError::refused(format!("the request cannot be signed: {unsigned}"))
        })?;
        let mut request = Request::new(Method::Post, self.url.clone())
            .header("content-type", SecretText::plain(media::JSON))
            .at_most(bounds.most_answer_bytes());
        for (name, value) in &headers {
            request = request.header(name.clone(), value.clone());
        }
        // The values may be credentials, so the body is shown by its
        // length alone.
        let request = request.sealed_body(body);
        let response = self.http.send(request).await.map_err(|error| {
            StoreError::unavailable(format!("the remote database was not reached: {error}"))
        })?;
        let asked: Vec<Answers> = statements
            .iter()
            .map(|statement| statement.answers)
            .collect();
        self.read(&response, &id, &asked).await
    }

    /// A request's id: random, so that no two are alike and a server that
    /// remembers them refuses a replay, and written as Standard Webhooks
    /// writes one, with no full stop.
    fn id(&self) -> Result<String, StoreError> {
        let mut bytes = [0; ID_BYTES];
        self.random.fill(&mut bytes).map_err(|error| {
            StoreError::unavailable(format!("no id was drawn for the request: {error}"))
        })?;
        Ok(format!("sql_{}", encode_base64url(&bytes)))
    }

    /// What `response` answers to the request of `id`, whose statements
    /// asked as `asked` says.
    async fn read(
        &self,
        response: &Response,
        id: &str,
        asked: &[Answers],
    ) -> Result<Vec<Answer>, StoreError> {
        if UNSIGNED.contains(&response.status) {
            return Err(StoreError::refused(format!(
                "the remote database's host did not take the request, with status {}",
                response.status
            )));
        }
        let bounds = self.terms.most();
        let unavailable = |why: &str| {
            StoreError::unavailable(format!(
                "{why}, so what the transaction changed may have been kept"
            ))
        };
        let Some(body) = response.body.as_deref() else {
            return Err(unavailable("the answer is longer than the client reads"));
        };
        let keys = self.terms.shared().accepted();
        let verified = signed::checked(
            &self.verifier,
            &bounds,
            &response.headers,
            body,
            &keys,
            &self.clock,
        )
        .await
        .map_err(|refused| {
            unavailable(&format!("the answer is not signed by the host: {refused}"))
        })?;
        if signed::id_of(&verified) != Some(id) {
            return Err(unavailable("the answer is signed for another request"));
        }
        let most = bounds.most_answer_bytes();
        if status::succeeded(response.status) {
            return wire::read_answers(body, asked, most)
                .ok_or_else(|| unavailable("the answer is not one the remote database writes"));
        }
        Err(wire::read_error(body, most).unwrap_or_else(|| {
            unavailable(&format!(
                "the host answered with status {} and no error it wrote",
                response.status
            ))
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::private;

    #[test]
    fn a_request_goes_over_https_or_to_loopback_alone() {
        for url in [
            "https://db.example/sql",
            "http://localhost",
            "http://localhost:8787/sql",
            "http://127.0.0.1/sql",
            "http://[::1]:9000",
        ] {
            assert!(private(url), "{url}");
        }
        for url in [
            "http://db.example/sql",
            "http://localhost.example/sql",
            "http://127.0.0.10/sql",
            "ftp://db.example",
            "HTTPS://db.example",
            "",
        ] {
            assert!(!private(url), "{url}");
        }
    }
}
