//! What a token's scopes are, as its forge tells them: what an application
//! asks before it takes a token that may do more than it is to.
//!
//! GitHub names the scopes of a token in a header of every answer to it,
//! `X-OAuth-Scopes`, so no answer's body is read for them
//! (<https://docs.github.com/en/apps/oauth-apps/building-oauth-apps/scopes-for-oauth-apps>).
//! Scopes are what an OAuth app's token and a classic personal access token
//! have. A GitHub App's tokens and a fine-grained personal access token have
//! permissions in their place, and GitHub sends no such header to one: what
//! it may do is not told, and is never read as nothing.
//!
//! GitLab answers a personal, project or group access token what its scopes
//! are (<https://docs.gitlab.com/api/personal_access_tokens/#self-inform>),
//! and nothing of any other token's. Forgejo lists a token's scopes to its
//! account's password alone, so it tells none here.

use lunarlight_http::{Flow, Headers, Method, Request, Response, Step, status};

use crate::answer::{checked, refused};
use crate::api::{Api, Forge};
use crate::error::{Error, Kind};
use crate::permission::token_scopes;

/// The header GitHub names a token's scopes in.
const SCOPES: &str = "X-OAuth-Scopes";

/// The scopes of a token, where its forge tells them.
///
/// The two are never one: a token of no scopes may read what is public and
/// nothing else, and one whose scopes are not told may do anything its
/// permissions say. A caller that refuses a token that can write takes the
/// first and not the second.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum TokenScopes {
    /// The scopes it has, as the forge names them, in its order: none, for a
    /// GitHub token that was given none.
    Told(Vec<String>),
    /// The forge tells none of this token: a GitHub App's or a fine-grained
    /// personal access token, whose powers are permissions; a GitLab token
    /// with granular scopes, which are permissions too, or one that is no
    /// access token; or a request that carried no token.
    Untold,
}

impl TokenScopes {
    /// The scopes GitHub's answer with `headers` names, whatever the answer
    /// was to: none told where it has no `X-OAuth-Scopes`.
    ///
    /// The header sent twice is one list, as RFC 9110 (section 5.3) has it,
    /// so a header something on the way added hides none of GitHub's.
    ///
    /// # Errors
    ///
    /// [`Kind::Malformed`] where the header is there and is no list of
    /// scopes: one between two commas is empty, or holds a space, a quote, a
    /// `\\` or what is not printable ASCII, which no scope of OAuth's does
    /// (RFC 6749, section 3.3). It is never read as a token of fewer scopes.
    pub fn of_github(headers: &Headers) -> Result<Self, Error> {
        let named: Vec<String> = headers
            .all(SCOPES)
            .map(|value| value.expose().to_string())
            .collect();
        if named.is_empty() {
            return Ok(Self::Untold);
        }
        let listed = named.join(",");
        let space = |character: char| matches!(character, ' ' | '\t');
        if listed.trim_matches(space).is_empty() {
            return Ok(Self::Told(Vec::new()));
        }
        listed
            .split(',')
            .map(|scope| {
                let scope = scope.trim_matches(space);
                is_scope(scope).then(|| scope.to_owned())
            })
            .collect::<Option<_>>()
            .map(Self::Told)
            .ok_or_else(|| Error::malformed(Some(SCOPES)))
    }

    /// The scopes, where the forge told them.
    #[must_use]
    pub fn told(&self) -> Option<&[String]> {
        match self {
            Self::Told(scopes) => Some(scopes),
            Self::Untold => None,
        }
    }

    /// Whether each of the token's scopes is one of `taken`, as a caller
    /// asks that lets a token do so much and no more. Not where the forge
    /// told none of them.
    ///
    /// A scope's name says what it is good for to whoever reads the forge's
    /// documentation and to nobody else, so a caller lists those it takes,
    /// and a scope the forge adds is never one of them.
    #[must_use]
    pub fn within(&self, taken: &[&str]) -> bool {
        self.told()
            .is_some_and(|scopes| scopes.iter().all(|scope| taken.contains(&scope.as_str())))
    }
}

/// Whether `text` is a scope as OAuth writes one.
fn is_scope(text: &str) -> bool {
    !text.is_empty()
        && text
            .bytes()
            .all(|byte| byte.is_ascii_graphic() && !matches!(byte, b'"' | b'\\'))
}

/// The flow that reads the scopes of its token: one request.
///
/// Its `Debug` shows no token.
#[derive(Debug)]
pub struct ReadingScopes {
    forge: Forge,
    request: Request,
}

impl Flow for ReadingScopes {
    type Output = TokenScopes;
    type Error = Error;

    fn start(&mut self) -> Request {
        self.request.clone()
    }

    /// # Errors
    ///
    /// As the forge refuses the request, [`Kind::Unauthorized`] a token it
    /// does not take or none at all among them, but for GitHub's `403` to a
    /// token that is no account's, an app installation's: its scopes are not
    /// told. [`Kind::Malformed`] where the header, or GitLab's answer, names
    /// scopes in a way that is not read.
    fn answer(&mut self, response: Response) -> Result<Step<Self::Output>, Error> {
        let scopes = match self.forge {
            Forge::GitLab if response.status == status::NOT_FOUND => TokenScopes::Untold,
            Forge::GitLab => token_scopes(checked(self.forge, &response)?)?
                .map_or(TokenScopes::Untold, TokenScopes::Told),
            Forge::GitHub | Forge::Forgejo => {
                if !response.succeeded() {
                    let refusal = refused(self.forge, &response);
                    if refusal.reason() != Kind::Forbidden {
                        return Err(refusal);
                    }
                }
                TokenScopes::of_github(&response.headers)?
            }
        };
        Ok(Step::Done(scopes))
    }
}

impl Api {
    /// The flow that reads the scopes of the token it asks with, in one
    /// request: GitHub is asked for the token's account, as
    /// [`login`](Self::login) asks, and its header alone is read; GitLab for
    /// the token itself, as [`token_self`](Self::token_self) asks.
    ///
    /// A caller that has an answer of GitHub's at hand reads its header with
    /// [`TokenScopes::of_github`], and asks nothing more.
    ///
    /// ```
    /// use lunarlight_forge::{Api, Flow, Step, TokenScopes};
    /// use lunarlight_http::{Headers, Response};
    ///
    /// let mut reading = Api::github().token_scopes()?;
    /// reading.start();
    /// let headers = Headers::received([("X-OAuth-Scopes", "repo, read:user")]);
    /// if let Step::Done(scopes) = reading.answer(Response::new(200, headers, "{}"))? {
    ///     // It can write to every repository of its account: `repo` is not taken.
    ///     assert!(!scopes.within(&["read:user", "user:email"]));
    /// }
    /// assert!(!TokenScopes::Untold.within(&["read:user"]));
    /// # Ok::<(), lunarlight_forge::Error>(())
    /// ```
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] on Forgejo, which tells a token nothing of its
    /// scopes.
    pub fn token_scopes(&self) -> Result<ReadingScopes, Error> {
        let tail = match self.forge() {
            Forge::GitHub => "/user",
            Forge::GitLab => "/personal_access_tokens/self",
            Forge::Forgejo => return Err(Error::new(Kind::Unsupported)),
        };
        Ok(ReadingScopes {
            forge: self.forge(),
            request: self.request(Method::Get, format!("{}{tail}", self.base())),
        })
    }
}

#[cfg(test)]
mod tests;
