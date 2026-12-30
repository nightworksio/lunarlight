//! `Lunarlight\OAuth\Vendors\Instance`, a forge's endpoints at its host,
//! `Forge`, which forge it is, and `TokenInfo`, what GitLab says of a token
//! it gave, over the crate's.

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::Zval;
use lunarlight_oauth::vendors::forge;

use super::{OAuthError, whole_seconds};
use crate::http::{Request, Response, held};
use crate::number::whole;
use crate::secret::Secret;
use crate::thrown::never_made;
use crate::time::date;

/// A forge a person signs in to, by the name each has in every language.
#[php_enum]
#[php(name = "Lunarlight\\OAuth\\Vendors\\Forge")]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Forge {
    /// GitHub, a GitHub Enterprise Server or a GHE.com tenant.
    #[default]
    #[php(value = "github")]
    GitHub,
    /// GitLab.com, or a self-managed GitLab.
    #[php(value = "gitlab")]
    GitLab,
    /// Forgejo, such as Codeberg, and Gitea, which reads and answers alike.
    #[php(value = "forgejo")]
    Forgejo,
}

impl Forge {
    /// The forge of the same name the crate knows.
    ///
    /// # Errors
    ///
    /// An `Error` where the crate knows none of the name, which no build of
    /// the extension's own crate makes.
    fn read(self) -> Result<lunarlight_gitconfig::Forge, PhpException> {
        let name: &'static str = self.into();
        let known = lunarlight_gitconfig::Forge::ALL
            .into_iter()
            .find(|forge| forge.name() == name);
        known.ok_or_else(|| crate::failure::uncased(name))
    }

    /// The case of the crate's `forge`.
    ///
    /// # Errors
    ///
    /// An `Error` where PHP has no case of its name, which no build of the
    /// extension's own crate makes.
    fn of(forge: lunarlight_gitconfig::Forge) -> Result<Self, PhpException> {
        let name = forge.name();
        Self::try_from(name).map_err(|_| crate::failure::uncased(name))
    }
}

/// A forge at a host, where a person signs in to it: its endpoints, each
/// below its root. It holds no credential.
#[php_class]
#[php(name = "Lunarlight\\OAuth\\Vendors\\Instance")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Instance(forge::Instance);

#[php_impl]
impl Instance {
    /// Refuses to make one: only its factories do (see `never_made`).
    ///
    /// # Errors
    ///
    /// An `Error`, always.
    #[php(vis = "private")]
    pub fn __construct() -> Result<Self, PhpException> {
        never_made()
    }

    /// The public instance of `forge`: github.com, GitLab.com or Codeberg.
    ///
    /// # Errors
    ///
    /// None a forge of the extension's makes.
    pub fn public(forge: Forge) -> Result<Self, PhpException> {
        Ok(Self(forge::Instance::public(forge.read()?)))
    }

    /// The instance of `forge` whose web pages are below `base`, such as
    /// `https://git.example`: a GitHub Enterprise Server or a GHE.com
    /// tenant, a self-managed GitLab, or a Forgejo. The base is written as
    /// the instance names itself, since that is its issuer, and a `/` at
    /// its end is left out.
    ///
    /// # Errors
    ///
    /// An `OAuthError` of `bad_url` where `base` is no `https` URL a
    /// credential may be sent below, and of `bad_setting` where its path is
    /// one a client would send as another, or where it has a path and the
    /// forge is GitHub.
    pub fn at(forge: Forge, base: &str) -> Result<Self, PhpException> {
        let made = forge::Instance::at(forge.read()?, base);
        made.map(Self).map_err(OAuthError::thrown)
    }

    /// Which forge it is.
    ///
    /// # Errors
    ///
    /// None a forge of the crate's makes.
    #[php(getter)]
    pub fn get_forge(&self) -> Result<Forge, PhpException> {
        Forge::of(self.0.forge())
    }

    /// Its root, with no `/` at the end.
    #[php(getter)]
    pub fn get_base(&self) -> String {
        self.0.base().to_owned()
    }

    /// Where a browser is sent to sign in (RFC 6749, section 3.1).
    #[php(getter)]
    pub fn get_authorize_url(&self) -> String {
        self.0.authorize_url()
    }

    /// Where a code is exchanged and a token refreshed (RFC 6749, section
    /// 3.2).
    #[php(getter)]
    pub fn get_token_url(&self) -> String {
        self.0.token_url()
    }

    /// Where a device asks for its codes (RFC 8628): GitHub's, for an app
    /// whose settings enable the device flow, and GitLab's. None for
    /// Forgejo, which has no such grant.
    #[php(getter)]
    pub fn get_device_authorization_url(&self) -> Option<String> {
        self.0.device_authorization_url()
    }

    /// Where a token is revoked (RFC 7009): GitLab's. None for GitHub and
    /// Forgejo, which revoke one otherwise.
    #[php(getter)]
    pub fn get_revocation_url(&self) -> Option<String> {
        self.0.revocation_url()
    }

    /// Where a token says what it is, as `TokenInfo` asks and reads it:
    /// GitLab's alone.
    #[php(getter)]
    pub fn get_token_info_url(&self) -> Option<String> {
        self.0.token_info_url()
    }

    /// The issuer its discovery document and its ID tokens name, where it
    /// is an `OpenID` provider: a GitLab's and a Forgejo's own root. None
    /// for GitHub, which issues no ID token to whoever signs a person in.
    #[php(getter)]
    pub fn get_issuer(&self) -> Option<String> {
        self.0.issuer().map(str::to_owned)
    }
}

/// What GitLab's `/oauth/token/info` says of an access token: whose it is,
/// what it may do, how long it still lasts, and which application it was
/// given to. It is asked with the token alone, so an API that is handed
/// tokens asks `$application` whose they are too. It holds no credential.
#[php_class]
#[php(name = "Lunarlight\\OAuth\\Vendors\\TokenInfo")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct TokenInfo(forge::TokenInfo);

#[php_impl]
impl TokenInfo {
    /// Refuses to make one: only `read()` does (see `never_made`).
    ///
    /// # Errors
    ///
    /// An `Error`, always.
    #[php(vis = "private")]
    pub fn __construct() -> Result<Self, PhpException> {
        never_made()
    }

    /// The request that asks `endpoint`, `Instance::$tokenInfoUrl`, what
    /// `token` is: a sealed `GET` that carries it as a bearer.
    ///
    /// # Errors
    ///
    /// An `OAuthError` of `bad_url` where `endpoint` is not one a
    /// credential may be sent to, and of `bad_setting` where a header
    /// cannot carry the token as it is; a `ValueError` where it is not
    /// UTF-8.
    #[php(sensitive(token))]
    pub fn request(endpoint: &str, token: &Secret) -> Result<Request, PhpException> {
        let written = forge::TokenInfo::request(endpoint, &token.text()?);
        written
            .map(|request| Request(Some(request)))
            .map_err(OAuthError::thrown)
    }

    /// What `response` says of the token.
    ///
    /// # Errors
    ///
    /// An `OAuthError` of `refused` where GitLab refuses it, named by its
    /// code, `invalid_token` for a token that expired, was revoked or is
    /// none; of `busy` for `429` and `503`; of `too_large` where the answer
    /// is longer than is read; and of `malformed` where it is not what a
    /// token is described by. An `Error` where the response was not made by
    /// the extension.
    pub fn read(response: &Response) -> Result<Self, PhpException> {
        let read = forge::TokenInfo::read(held(response.0.as_ref())?);
        read.map(Self).map_err(OAuthError::thrown)
    }

    /// The id on the instance of the account it was given for. None for a
    /// token an application was given for itself.
    #[php(getter)]
    pub fn get_owner(&self) -> Option<i64> {
        self.0.owner().map(whole)
    }

    /// The scopes it was granted, which may be fewer than were asked for.
    #[php(getter)]
    pub fn get_scopes(&self) -> Vec<String> {
        self.0.scopes().to_vec()
    }

    /// How many seconds it still lasts from when it was asked, where it
    /// expires at all.
    #[php(getter)]
    pub fn get_expires_in(&self) -> Option<i64> {
        self.0.expires_in().map(whole_seconds)
    }

    /// The id of the application it was given to: its `client_id`.
    #[php(getter)]
    pub fn get_application(&self) -> Option<String> {
        self.0.application().map(str::to_owned)
    }

    /// When it was given, as a `DateTimeImmutable`.
    ///
    /// # Errors
    ///
    /// Memory for the date.
    #[php(getter)]
    pub fn get_created(&self) -> Result<Option<Zval>, PhpException> {
        self.0.created().map(date).transpose()
    }
}
