//! Where GitHub, GitLab and Forgejo are asked for a sign-in, on their
//! public hosts and on an instance of one's own.
//!
//! An [`Instance`] is a forge at a host, and names the endpoint a browser
//! is sent to and the one a code is exchanged at, and where the forge has
//! them those that give a device its codes, revoke a token and say what a
//! token is, which [`TokenInfo`] reads. What a sign-in asks for
//! there is the caller's: the scopes that read whose account a token is
//! are what `identity_scopes` of `lunarlight-forge` answers for the same
//! [`Forge`], and its `Api::identity` reads the account with the token.
//!
//! What each forge does, as its own documentation says:
//!
//! | | GitHub | GitLab | Forgejo |
//! |---|---|---|---|
//! | PKCE by `S256` | yes, but on an Enterprise Server | yes | yes |
//! | The client's secret | in the body | in the body or in Basic, not both | in the body or in Basic |
//! | JSON answered | only where `Accept` asks | always | always |
//! | A token lasts | 8 hours, or until it is revoked | 2 hours | 1 hour, unless the instance says |
//! | A refresh token | with a token that expires | yes, used once | yes |
//! | An `OpenID` provider | no | yes | yes |
//! | A device's codes (RFC 8628) | yes | yes, from 17.2 | no |
//! | A token revoked (RFC 7009) | by its API alone | yes | no |
//!
//! - GitHub: <https://docs.github.com/en/apps/oauth-apps/building-oauth-apps/authorizing-oauth-apps>
//!   and, for a GitHub App,
//!   <https://docs.github.com/en/apps/creating-github-apps/authenticating-with-a-github-app/generating-a-user-access-token-for-a-github-app>.
//! - GitLab: <https://docs.gitlab.com/api/oauth2/>.
//! - Forgejo: <https://forgejo.org/docs/latest/user/oauth2-provider/>, and
//!   the `oauth2` section of
//!   <https://forgejo.org/docs/latest/admin/config-cheat-sheet/> for how
//!   long a token lasts.
//!
//! So one way of asking serves all three: a [`Client::post`](crate::Client::post),
//! whose secret goes in the body, and the
//! [`Verifier`](crate::Verifier) every [`Authorization`](crate::Authorization)
//! carries, whose challenge is `S256` (RFC 7636, section 4.2; RFC 9700,
//! section 2.1.1). Every [`Grant`](crate::Grant) asks for JSON by its
//! `Accept`, without which GitHub answers a form.
//!
//! GitHub's OAuth is not `OpenID` Connect. It publishes a discovery
//! document at `https://github.com/login/oauth` for clients of its MCP
//! server, and documents beside it that it issues no ID token to users or
//! apps
//! (<https://docs.github.com/en/apps/github-authentication-discovery-endpoints>),
//! so [`Instance::issuer`] names none.
//!
//! GitHub documents PKCE and expiring tokens for github.com and GHE.com, and
//! for no GitHub Enterprise Server. A server leaves out of account a
//! parameter it does not know (RFC 6749, section 3.1), so the same request
//! signs in there, and its code is held to the client's secret and the
//! [`State`](crate::State) alone.
//!
//! GitLab (<https://docs.gitlab.com/integration/openid_connect_provider/>)
//! and Forgejo are `OpenID` providers, and [`Instance::issuer`] is what
//! [`WellKnown::OpenIdConfiguration`](crate::WellKnown::OpenIdConfiguration)
//! is asked for: an application that signs people in with an ID token goes
//! by that document in place of the endpoints here.

mod info;

pub use info::TokenInfo;

use lunarlight_gitconfig::Forge;
use lunarlight_http::{Base, Plain};

use crate::error::{Error, Reason};

/// Where `forge`'s public instance is: github.com, GitLab.com, or Codeberg,
/// the largest instance of Forgejo anyone may join.
const fn public(forge: Forge) -> &'static str {
    match forge {
        Forge::GitHub => "https://github.com",
        Forge::GitLab => "https://gitlab.com",
        Forge::Forgejo => "https://codeberg.org",
    }
}

/// The paths below an instance's root that a browser is sent to and that a
/// code is exchanged at.
const fn paths(forge: Forge) -> (&'static str, &'static str) {
    match forge {
        Forge::GitLab => ("/oauth/authorize", "/oauth/token"),
        Forge::GitHub | Forge::Forgejo => ("/login/oauth/authorize", "/login/oauth/access_token"),
    }
}

/// A forge at a host, where a person signs in to it.
///
/// ```
/// use lunarlight_gitconfig::Forge;
/// use lunarlight_oauth::vendors::forge::Instance;
///
/// let github = Instance::public(Forge::GitHub);
/// assert_eq!(github.token_url(), "https://github.com/login/oauth/access_token");
///
/// let own = Instance::at(Forge::GitLab, "https://example.com/gitlab/")?;
/// assert_eq!(own.authorize_url(), "https://example.com/gitlab/oauth/authorize");
/// assert_eq!(own.issuer(), Some("https://example.com/gitlab"));
/// # Ok::<(), lunarlight_oauth::Error>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Instance {
    forge: Forge,
    /// Its root, with no `/` at the end.
    base: String,
}

impl Instance {
    /// The public instance of `forge`: github.com, GitLab.com or Codeberg.
    #[must_use]
    pub fn public(forge: Forge) -> Self {
        Self {
            forge,
            base: public(forge).to_owned(),
        }
    }

    /// The instance of `forge` whose web pages are below `base`, such as
    /// `https://git.example`: a GitHub Enterprise Server or a GHE.com
    /// tenant, a self-managed GitLab, or a Forgejo.
    ///
    /// GitLab may be installed below a path of its host
    /// (<https://docs.gitlab.com/install/relative_url/>), and so may Forgejo,
    /// by its `ROOT_URL`. A GitHub Enterprise Server has a host of its own.
    /// The base is written as the instance names itself, since that is its
    /// issuer, which its discovery document and its ID tokens are held to
    /// letter for letter; a `/` at its end is left out, as each leaves it
    /// out.
    ///
    /// # Errors
    ///
    /// [`Reason::Url`] where `base` is no `https` URL a credential may be
    /// sent below: any other scheme, a login, a query or a fragment; and
    /// [`Reason::Setting`] where its path is one a client would send as
    /// another, as one with `..` in it, or where it has a path and the forge
    /// is GitHub.
    pub fn at(forge: Forge, base: &str) -> Result<Self, Error> {
        let root = Base::new(base, Plain::Refused).map_err(|error| Error::url(error.reason()))?;
        let instance = Self {
            forge,
            base: root.as_str().trim_end_matches('/').to_owned(),
        };
        let placed = forge != Forge::GitHub || root.is_origin();
        if placed && root.holds(&instance.token_url()) {
            Ok(instance)
        } else {
            Err(Error::new(Reason::Setting))
        }
    }

    /// The forge it is of.
    #[must_use]
    pub const fn forge(&self) -> Forge {
        self.forge
    }

    /// Its root, with no `/` at the end.
    #[must_use]
    pub fn base(&self) -> &str {
        &self.base
    }

    /// Where a browser is sent to sign in (RFC 6749, section 3.1).
    #[must_use]
    pub fn authorize_url(&self) -> String {
        format!("{}{}", self.base, paths(self.forge).0)
    }

    /// Where a code is exchanged and a token refreshed (RFC 6749, section
    /// 3.2).
    #[must_use]
    pub fn token_url(&self) -> String {
        format!("{}{}", self.base, paths(self.forge).1)
    }

    /// Where a device asks for its codes (RFC 8628, section 3.1), as a
    /// [`DeviceAuthorization`](crate::DeviceAuthorization) does, whose token
    /// is then asked for at [`token_url`](Self::token_url): GitHub's, for an
    /// app whose settings enable the device flow, and GitLab's, from its 17.2
    /// on. None for Forgejo, which has no such grant.
    #[must_use]
    pub fn device_authorization_url(&self) -> Option<String> {
        let path = match self.forge {
            Forge::GitHub => "/login/device/code",
            Forge::GitLab => "/oauth/authorize_device",
            Forge::Forgejo => return None,
        };
        Some(format!("{}{path}", self.base))
    }

    /// Where a token is revoked, as a [`Revocation`](crate::Revocation)
    /// revokes one (RFC 7009): GitLab's. None for GitHub, which revokes an
    /// app's token through its REST API, and for Forgejo, where a person
    /// takes an application's access back in their settings.
    #[must_use]
    pub fn revocation_url(&self) -> Option<String> {
        self.on_gitlab("/oauth/revoke")
    }

    /// Where a token says what it is, as [`TokenInfo`] asks and reads it:
    /// GitLab's alone.
    #[must_use]
    pub fn token_info_url(&self) -> Option<String> {
        self.on_gitlab("/oauth/token/info")
    }

    /// The URL of `path` below its root, on GitLab alone.
    fn on_gitlab(&self, path: &str) -> Option<String> {
        (self.forge == Forge::GitLab).then(|| format!("{}{path}", self.base))
    }

    /// The issuer its discovery document and its ID tokens name, where it is
    /// an `OpenID` provider: a GitLab's and a Forgejo's own root. None for
    /// GitHub, which issues no ID token to whoever signs a person in.
    #[must_use]
    pub fn issuer(&self) -> Option<&str> {
        match self.forge {
            Forge::GitHub => None,
            Forge::GitLab | Forge::Forgejo => Some(&self.base),
        }
    }
}

#[cfg(test)]
mod tests {
    use lunarlight_http::base::Fault;

    use super::*;

    #[test]
    fn each_public_instance_is_asked_at_its_own_endpoints() {
        for (forge, authorize, token, issuer) in [
            (
                Forge::GitHub,
                "https://github.com/login/oauth/authorize",
                "https://github.com/login/oauth/access_token",
                None,
            ),
            (
                Forge::GitLab,
                "https://gitlab.com/oauth/authorize",
                "https://gitlab.com/oauth/token",
                Some("https://gitlab.com"),
            ),
            (
                Forge::Forgejo,
                "https://codeberg.org/login/oauth/authorize",
                "https://codeberg.org/login/oauth/access_token",
                Some("https://codeberg.org"),
            ),
        ] {
            let instance = Instance::public(forge);
            assert_eq!(instance.forge(), forge);
            assert_eq!(instance.authorize_url(), authorize);
            assert_eq!(instance.token_url(), token);
            assert_eq!(instance.issuer(), issuer);
            assert_eq!(Instance::at(forge, public(forge)), Ok(instance));
        }
    }

    #[test]
    fn an_instance_is_below_its_root_and_a_path_where_its_forge_has_one() {
        for forge in [Forge::GitLab, Forge::Forgejo] {
            let below = Instance::at(forge, "https://example.com:8443/a/git//").unwrap();
            assert_eq!(below.base(), "https://example.com:8443/a/git");
            assert_eq!(below.issuer(), Some("https://example.com:8443/a/git"));
        }
        let server = Instance::at(Forge::GitHub, "https://github.example/").unwrap();
        assert_eq!(server.base(), "https://github.example");
        assert_eq!(server.issuer(), None);
        assert_eq!(
            Instance::at(Forge::GitHub, "https://example.com/github"),
            Err(Error::new(Reason::Setting))
        );
    }

    #[test]
    fn a_base_no_credential_is_sent_below_is_refused() {
        for (base, fault) in [
            ("http://git.example", Fault::Plain),
            ("http://localhost:3000", Fault::Plain),
            ("git.example", Fault::Scheme),
            ("https://user@git.example", Fault::Login),
            ("https://git.example/?a", Fault::Query),
            ("https://git.example/#a", Fault::Fragment),
            ("https:///git", Fault::Host),
        ] {
            assert_eq!(
                Instance::at(Forge::Forgejo, base),
                Err(Error::url(fault)),
                "{base}"
            );
        }
        for path in ["https://git.example/a/../b", "https://git.example/a\\b"] {
            assert_eq!(
                Instance::at(Forge::GitLab, path),
                Err(Error::new(Reason::Setting)),
                "{path}"
            );
        }
    }
}
