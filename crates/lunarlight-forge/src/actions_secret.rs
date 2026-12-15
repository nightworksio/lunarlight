//! CI secrets: the key a value is sealed to, whether one is set, and one
//! written, its value held as a secret and sent in a sealed body.
//!
//! No forge shows a secret's value once it is written, so a secret is
//! read by its name and when it was written alone. GitHub takes a value
//! only sealed to the repository's public key, as libsodium's sealed box
//! seals one, which the caller does through `lunarlight-crypto`'s port,
//! so no value is handed here; Forgejo takes the value itself; and GitLab,
//! which keeps no secrets apart from its variables, keeps one as a masked
//! variable.

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use jiff::Timestamp;
use lunarlight_crypto::BoxPublicKey;
use lunarlight_http::{Flow, Method, Request, Response, Step, status};
use lunarlight_secret::Secret;
use serde::Deserialize;
use serde_json::json;

use crate::answer::{at_any, json};
use crate::api::{Forge, sized};
use crate::error::{Error, Kind};
use crate::list::List;
use crate::repository::{Repository, segment};
use crate::single::{Acting, Get};
use crate::variable::VariableOptions;

/// Where a repository's Actions secrets are, below it.
const SECRETS: &str = "/actions/secrets";

/// The public key a repository's secrets are sealed to before GitHub takes
/// them, and the id that names it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SecretKey {
    key_id: String,
    key: BoxPublicKey,
}

impl SecretKey {
    /// The id GitHub names the key by, which a sealed value is written
    /// with.
    #[must_use]
    pub fn key_id(&self) -> &str {
        &self.key_id
    }

    /// The key a value is sealed to.
    #[must_use]
    pub const fn key(&self) -> &BoxPublicKey {
        &self.key
    }
}

/// An Actions secret, as a forge lists it: its name and when it was
/// written, never its value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActionsSecret {
    name: String,
    created: Option<Timestamp>,
    updated: Option<Timestamp>,
}

impl ActionsSecret {
    /// Its name, as the forge writes it, in upper case.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// When it was made, where the forge says.
    #[must_use]
    pub const fn created(&self) -> Option<Timestamp> {
        self.created
    }

    /// When it was last written, on GitHub, which alone says.
    #[must_use]
    pub const fn updated(&self) -> Option<Timestamp> {
        self.updated
    }
}

/// A public key, as GitHub writes one.
#[derive(Deserialize)]
struct HubKey {
    key_id: String,
    key: String,
}

/// A secret, as GitHub and Forgejo write one.
#[derive(Deserialize)]
struct HubSecret {
    name: String,
    created_at: Option<String>,
    updated_at: Option<String>,
}

impl HubSecret {
    fn read(self) -> Result<ActionsSecret, Error> {
        Ok(ActionsSecret {
            name: self.name,
            created: at_any(self.created_at.as_deref())?,
            updated: at_any(self.updated_at.as_deref())?,
        })
    }
}

/// A page of GitHub's secrets.
#[derive(Deserialize)]
struct HubSecrets {
    secrets: Vec<HubSecret>,
}

/// The key `body` holds.
///
/// # Errors
///
/// [`Kind::Malformed`] where it is no key, or its key is not the base64 of
/// a sealed box's public key.
fn key(_: Forge, body: &[u8]) -> Result<Option<SecretKey>, Error> {
    let read: HubKey = json(body)?;
    let bytes = STANDARD
        .decode(read.key)
        .map_err(|_| Error::new(Kind::Malformed))?;
    let key = BoxPublicKey::new(&bytes).map_err(|_| Error::new(Kind::Malformed))?;
    Ok(Some(SecretKey {
        key_id: read.key_id,
        key,
    }))
}

/// The secret `body` holds.
fn one(_: Forge, body: &[u8]) -> Result<Option<ActionsSecret>, Error> {
    json::<HubSecret>(body)?.read().map(Some)
}

/// The secrets one page of `forge`'s lists, GitHub's as its `secrets`, and
/// how many.
fn page(forge: Forge, body: &[u8]) -> Result<(Vec<ActionsSecret>, usize), Error> {
    let read = match forge {
        Forge::GitHub => json::<HubSecrets>(body)?.secrets,
        Forge::GitLab | Forge::Forgejo => json::<Vec<HubSecret>>(body)?,
    };
    let read = read
        .into_iter()
        .map(HubSecret::read)
        .collect::<Result<Vec<_>, _>>()?;
    let listed = read.len();
    Ok((read, listed))
}

/// The flow that writes a secret, made where it is not there and replaced
/// where it is, and reads only whether the forge did: on GitLab the
/// variable is replaced, and made where GitLab answers that there is none
/// to replace.
///
/// Its requests are not said to be repeatable, though each writes the same
/// value again.
#[derive(Debug)]
pub struct Putting {
    /// What reads whether the forge wrote it.
    acting: Acting,
    first: Request,
    then: Option<Request>,
    second: bool,
}

impl Flow for Putting {
    type Output = ();
    type Error = Error;

    fn start(&mut self) -> Request {
        self.second = false;
        self.first.clone()
    }

    /// # Errors
    ///
    /// [`Kind::Missing`] where the repository is not there, or the token
    /// may not see it, and as the forge refuses otherwise.
    fn answer(&mut self, response: Response) -> Result<Step<Self::Output>, Error> {
        if response.status == status::NOT_FOUND
            && let Some(then) = self.then.as_ref().filter(|_| !self.second)
        {
            self.second = true;
            return Ok(Step::Send(then.clone()));
        }
        self.acting.answer(response)
    }
}

/// Where a repository's secret `name` is, below it.
///
/// # Errors
///
/// [`Kind::BadName`] where `name` is empty, `.` or `..`, or longer than is
/// read.
fn secret_at(name: &str) -> Result<String, Error> {
    Ok(format!("{SECRETS}/{}", segment(name)?))
}

impl Repository {
    /// Whether it is on GitHub, the one forge whose secret's value is
    /// sealed by its caller.
    fn sealing(&self) -> Result<(), Error> {
        if self.forge() == Forge::GitHub {
            Ok(())
        } else {
            Err(Error::new(Kind::Unsupported))
        }
    }

    /// The flow that reads the public key its GitHub secrets are sealed to:
    /// it, or nothing where GitHub shows the token none.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] on GitLab and Forgejo, which take a value as
    /// it is.
    pub fn secret_key(&self) -> Result<Get<SecretKey>, Error> {
        self.sealing()?;
        let tail = format!("{SECRETS}/public-key");
        Ok(Get::new(Forge::GitHub, self.get(&tail), key))
    }

    /// The flow that reads its GitHub secret `name`: its name and when it
    /// was written, or nothing where there is none.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] on GitLab and Forgejo, which read no secret
    /// by its name, and [`Kind::BadName`] where `name` is empty, `.` or
    /// `..`, or longer than is read.
    pub fn secret(&self, name: &str) -> Result<Get<ActionsSecret>, Error> {
        self.sealing()?;
        let tail = secret_at(name)?;
        Ok(Get::new(Forge::GitHub, self.get(&tail), one))
    }

    /// The flow that lists its Actions secrets, GitHub's and Forgejo's,
    /// each by its name and when it was written.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] on GitLab, whose secrets are its variables,
    /// which [`variables`](Self::variables) lists.
    pub fn secrets(&self) -> Result<List<ActionsSecret>, Error> {
        let forge = self.forge();
        if forge == Forge::GitLab {
            return Err(Error::new(Kind::Unsupported));
        }
        let size = self.api().read_within().page_on(forge);
        let tail = format!("{SECRETS}?{}={size}", sized(forge));
        Ok(List::new(self, &tail, page))
    }

    /// The flow that writes the GitHub secret `name`, made or replaced,
    /// holding `sealed`, its value sealed to the key `key_id` names, as
    /// [`secret_key`](Self::secret_key) reads it: sent in base64 in a
    /// sealed body.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] on GitLab and Forgejo, which take a value as
    /// it is, as [`put_secret`](Self::put_secret) sends one;
    /// [`Kind::BadName`] where `name` is empty, `.` or `..`, or longer than
    /// is read; and [`Kind::Empty`] where `key_id` or `sealed` is.
    pub fn put_sealed_secret(
        &self,
        name: &str,
        key_id: &str,
        sealed: &[u8],
    ) -> Result<Acting, Error> {
        self.sealing()?;
        let tail = secret_at(name)?;
        if key_id.is_empty() || sealed.is_empty() {
            return Err(Error::new(Kind::Empty));
        }
        let body = json!({ "encrypted_value": STANDARD.encode(sealed), "key_id": key_id });
        let request = self.sealed(Method::Put, &tail, &body);
        Ok(Acting::new(Forge::GitHub, request))
    }

    /// The flow that writes the secret `name`, made or replaced, holding
    /// `value`, sent in a sealed body: Forgejo's Actions secret, and on
    /// GitLab a variable masked in a job's log, read as it is and handed to
    /// every job, which GitLab replaces, or makes where there is none.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] on GitHub, which takes a value only sealed, as
    /// [`put_sealed_secret`](Self::put_sealed_secret) sends one; and
    /// [`Kind::BadName`] where `name` is empty, `.` or `..`, or longer than
    /// is read.
    pub fn put_secret(&self, name: &str, value: &Secret<String>) -> Result<Putting, Error> {
        let forge = self.forge();
        let value = value.expose().as_str();
        let (first, then) = match forge {
            Forge::GitHub => return Err(Error::new(Kind::Unsupported)),
            Forge::Forgejo => {
                let tail = secret_at(name)?;
                (
                    self.sealed(Method::Put, &tail, &json!({ "data": value })),
                    None,
                )
            }
            Forge::GitLab => {
                let kept = VariableOptions::new().masked().raw();
                let replaced = kept.flagging(forge, json!({ "value": value }))?;
                let made = kept.flagging(forge, json!({ "key": name, "value": value }))?;
                let tail = self.variable_at(name)?;
                (
                    self.sealed(Method::Put, &tail, &replaced),
                    Some(self.sealed(Method::Post, self.variables_at(), &made)),
                )
            }
        };
        Ok(Putting {
            acting: Acting::new(forge, first.clone()),
            first,
            then,
            second: false,
        })
    }
}

#[cfg(test)]
mod tests;
