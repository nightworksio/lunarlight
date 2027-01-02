//! `Lunarlight\Ci\IdToken`, the run's own ID token, where its CI hands it to
//! the job, and `Asking`, the request for it where the CI answers one.

use std::borrow::Cow;

use ext_php_rs::convert::IntoZval;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ZendHashTable, ZendStr, Zval};
use lunarlight_ci::{Found, Variables};
use lunarlight_http::Flow as _;

use super::{Ci, IdTokenError};
use crate::failure;
use crate::http::{HttpError, Request, Response, held};
use crate::secret::Secret;
use crate::thrown::made_by_factories;

/// What a job asks of its ID token, each part left out where its CI needs
/// none.
#[php_class]
#[php(name = "Lunarlight\\Ci\\Ask")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[derive(Default)]
pub struct Ask {
    audience: Option<String>,
    variable: Option<String>,
    service_connection: Option<String>,
}

#[php_impl]
impl Ask {
    /// The token meant for `audience`; read from `variable`, where the job
    /// names one itself, as GitLab CI's `id_tokens` does; made for
    /// `serviceConnection`, on Azure Pipelines.
    pub fn __construct(
        audience: Option<String>,
        variable: Option<String>,
        serviceConnection: Option<String>,
    ) -> Self {
        Self {
            audience,
            variable,
            service_connection: serviceConnection,
        }
    }

    /// Whom the token is meant for.
    #[php(getter)]
    pub fn get_audience(&self) -> Option<String> {
        self.audience.clone()
    }

    /// The name of the variable that holds it.
    #[php(getter)]
    pub fn get_variable(&self) -> Option<String> {
        self.variable.clone()
    }

    /// The service connection it is made for.
    #[php(getter)]
    pub fn get_service_connection(&self) -> Option<String> {
        self.service_connection.clone()
    }
}

impl Ask {
    /// What the crate is asked, nothing of it where PHP handed none.
    fn read(ask: Option<&Self>) -> lunarlight_ci::Ask {
        let none = Self::default();
        let ask = ask.unwrap_or(&none);
        let mut read = lunarlight_ci::Ask::new();
        if let Some(audience) = &ask.audience {
            read = read.audience(audience);
        }
        if let Some(variable) = &ask.variable {
            read = read.variable(variable);
        }
        if let Some(connection) = &ask.service_connection {
            read = read.service_connection(connection);
        }
        read
    }
}

/// The run's own OIDC ID token, by which a job proves to a cloud who it is
/// with no secret stored for it. Of static methods alone.
#[php_class]
#[php(name = "Lunarlight\\Ci\\IdToken")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct IdToken;

#[php_impl]
impl IdToken {
    /// The most bytes of a token that are read.
    const MOST_BYTES: i64 = 16_384;

    /// The token `variables` hold, a `Secret`, or the `Asking` that asks the CI
    /// for it. `variables` are the job's, as `getenv()` answers them.
    ///
    /// # Errors
    ///
    /// An `IdTokenError` where the CI hands the job no token, or one that is
    /// not for the audience asked, and a `TypeError` where a variable is no
    /// text.
    #[php(sensitive(variables))]
    pub fn find(variables: &ZendHashTable, ask: Option<&Ask>) -> Result<Zval, PhpException> {
        let variables = held_by_the_job(variables)?;
        let found = lunarlight_ci::id_token(&variables, &Ask::read(ask));
        let found = found.map_err(IdTokenError::thrown)?;
        let mut answer = None;
        if let Found::Held(token) = &found {
            answer = Some(Ok(Secret::object(token)));
        }
        if let Found::Asked(asking) = found {
            answer = Some(
                Asking(Some(asking))
                    .into_zval(false)
                    .map_err(PhpException::from),
            );
        }
        let neither = "a token that is neither held nor asked for";
        answer.ok_or(neither).map_err(failure::uncased)?
    }

    /// The CI that runs the job whose variables are `variables`, as
    /// `getenv()` answers them, or nothing where it is none known here.
    ///
    /// # Errors
    ///
    /// A `TypeError` where a variable is no text.
    #[php(sensitive(variables))]
    pub fn detect(variables: &ZendHashTable) -> Result<Option<Ci>, PhpException> {
        let variables = held_by_the_job(variables)?;
        Ok(lunarlight_ci::Ci::detect(&variables).and_then(Ci::of))
    }
}

/// The variables PHP handed over, as the crate reads them: one that is not
/// UTF-8 with U+FFFD for what is not, as another program may set one, and a
/// name PHP keeps as an integer key as its digits.
///
/// # Errors
///
/// A `TypeError` where one is no string, which says nothing of it.
fn held_by_the_job(given: &ZendHashTable) -> Result<Variables<'_>, PhpException> {
    let refused = || failure::type_error("a variable of a job is a name and a text");
    given
        .iter()
        .map(|(name, value)| {
            let value = value.zend_str().map(ZendStr::as_bytes);
            let value = value.map(String::from_utf8_lossy).ok_or_else(refused)?;
            Ok((Cow::<str>::Owned(name.to_string()), value))
        })
        .collect()
}

/// The request for the run's ID token, and how its answer is read. A dump
/// shows the CI alone: the address and the token it is asked with are
/// `Secret`s of its request.
#[php_class]
#[php(name = "Lunarlight\\Ci\\Asking")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct Asking(Option<lunarlight_ci::Asking>);

#[php_impl]
impl Asking {
    /// The request GitHub Actions answers, for a caller that holds its address
    /// `url` and its request token `token` itself.
    ///
    /// # Errors
    ///
    /// An `IdTokenError` where the address or the token is refused, and a
    /// `ValueError` where either is no text.
    pub fn github(url: &Secret, token: &Secret, ask: Option<&Ask>) -> Result<Self, PhpException> {
        let (url, token) = (url.text()?, token.text()?);
        let asking = lunarlight_ci::Asking::github(&url, token, &Ask::read(ask));
        let asking = asking.map_err(IdTokenError::thrown)?;
        Ok(Self(Some(asking)))
    }

    /// The CI it asks.
    ///
    /// # Errors
    ///
    /// An `Error` where PHP made it with no constructor, which it never does,
    /// or has no case for its CI, which every build of the crate's own has.
    #[php(getter)]
    pub fn get_ci(&self) -> Result<Ci, PhpException> {
        let ci = held(self.0.as_ref())?.ci();
        let unknown = ci.name();
        Ci::of(ci).ok_or(unknown).map_err(failure::uncased)
    }

    /// The request, for the application's client to send.
    ///
    /// # Errors
    ///
    /// An `Error` where PHP made it with no constructor, which it never does.
    pub fn request(&self) -> Result<Request, PhpException> {
        Ok(Request(Some(held(self.0.as_ref())?.request())))
    }

    /// The token `response`, the CI's answer to the request, holds.
    ///
    /// # Errors
    ///
    /// An `IdTokenError` where the CI refused, or answered with no token, one
    /// that cannot be read or one not for the audience asked.
    pub fn read(&self, response: &Response) -> Result<Zval, PhpException> {
        let asking = held(self.0.as_ref())?;
        let token = asking.read(held(response.0.as_ref())?);
        let token = token.map_err(IdTokenError::thrown)?;
        Ok(Secret::object(&token))
    }

    /// The `IdTokenError` of a request nothing answered, with `error`, what the
    /// client said of it, before it.
    ///
    /// # Errors
    ///
    /// An `Error` where PHP made it with no constructor, which it never does.
    pub fn unanswered(&self, error: &HttpError) -> Result<Zval, PhpException> {
        let error = held(error.0.as_ref())?.clone();
        let refusal = held(self.0.as_ref())?.unanswered(error);
        let made = IdTokenError::made(refusal)?.object()?;
        made.into_zval(false).map_err(PhpException::from)
    }
}
