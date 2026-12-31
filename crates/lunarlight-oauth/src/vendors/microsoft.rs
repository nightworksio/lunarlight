//! The Microsoft identity platform (Microsoft Entra ID) in each of
//! Microsoft's clouds, and the tenant a sign-in is made under.
//!
//! Every endpoint of the platform has the tenant in its path:
//! `{login}/{tenant}/oauth2/v2.0/token` and `…/authorize`, and the
//! discovery document at `{login}/{tenant}/v2.0/.well-known/openid-configuration`
//! (<https://learn.microsoft.com/en-us/entra/identity-platform/v2-protocols-oidc>,
//! where it finds an app's configuration document). The tenant is
//! what the caller is given, often from a setting, so it is checked before
//! it is written into a path: a tenant of `..` or with a `/` in it would
//! send the credential to another path of the host than the token
//! endpoint.
//!
//! Two things Microsoft does differently from what OAuth leads a caller to
//! expect, each of which a caller trips on:
//!
//! - An app's own sign-in, the client credentials grant, is made under one
//!   tenant, by its id or one of its domains, and never under `common`,
//!   `organizations` or `consumers`
//!   (<https://learn.microsoft.com/en-us/entra/identity-platform/v2-oauth2-client-creds-grant-flow>,
//!   the `tenant` parameter). [`Tenant::is_one`] says which a tenant is.
//! - The resource a token is for is named in its scope, as the resource's
//!   address and `/.default`, and not by RFC 8707's `resource` parameter
//!   (the same page, the `scope` parameter). [`default_scope`] writes it.
//!
//! The issuer a discovery document names is not the address it was asked
//! at, as `OpenID` Connect Discovery 1.0 (section 4.3) would have it, in
//! two ways:
//!
//! - It names the tenant by its id: a document asked for by a domain names
//!   the id of the tenant that owns it, `consumers` the id of the tenant of
//!   personal accounts, and `common` and `organizations` the template
//!   `{tenantid}`, which each token fills with its own tenant's.
//! - In China it names another host than the one signed in at:
//!   `login.partner.microsoftonline.cn`, while the documents and the
//!   endpoints are served at `login.chinacloudapi.cn` too.
//!
//! [`Cloud::issuer`] is the issuer a tenant's documents and tokens name,
//! which [`Metadata::read`](crate::Metadata::read) is handed, and it is
//! known beforehand only for a tenant named by its id.
//!
//! An API that is handed access tokens names the tenant it takes them of by
//! that id too: [`token_form`] is how the platform writes them.

use std::fmt;
use std::str::FromStr;

use lunarlight_http::HostName;
use lunarlight_http::idempotency::is_uuid;

use crate::error::{Error, Reason};
use crate::token_form::TokenForm;

/// The id Microsoft Graph has as an application, in every tenant
/// (<https://learn.microsoft.com/en-us/graph/permissions-grant-via-msgraph>,
/// step 1), by which a token may name it as its audience.
const GRAPH: &str = "00000003-0000-0000-c000-000000000000";

/// A Microsoft cloud, each with its own sign-in host, its own Microsoft
/// Graph and its own audience for a federated credential
/// (<https://learn.microsoft.com/en-us/entra/identity-platform/authentication-national-cloud>;
/// <https://learn.microsoft.com/en-us/graph/deployments>). Office 365 GCC
/// signs in and reaches Graph at the public cloud's hosts, so it is
/// [`Public`](Self::Public).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum Cloud {
    /// Microsoft's public, global cloud.
    #[default]
    Public,
    /// Azure Government, for Office 365 GCC High (US Government L4).
    UsGovernment,
    /// Azure Government, for the Department of Defense's environment (US
    /// Government L5), whose Microsoft Graph is a host of its own.
    UsGovernmentDod,
    /// Microsoft's cloud in China, operated by 21Vianet.
    China,
}

impl Cloud {
    /// Every cloud, in the order they are declared.
    pub const ALL: [Self; 4] = [
        Self::Public,
        Self::UsGovernment,
        Self::UsGovernmentDod,
        Self::China,
    ];

    /// The cloud's name, in `snake_case`: the word a vector names it by,
    /// the same in every language.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Public => "public",
            Self::UsGovernment => "us_government",
            Self::UsGovernmentDod => "us_government_dod",
            Self::China => "china",
        }
    }

    /// The base URL of its sign-in service, without a `/` at its end.
    #[must_use]
    pub const fn login(self) -> &'static str {
        match self {
            Self::Public => "https://login.microsoftonline.com",
            Self::UsGovernment | Self::UsGovernmentDod => "https://login.microsoftonline.us",
            Self::China => "https://login.chinacloudapi.cn",
        }
    }

    /// The base URL of its Microsoft Graph, without a `/` at its end: the
    /// resource whose [`default_scope`] a token for Graph asks for.
    #[must_use]
    pub const fn graph(self) -> &'static str {
        match self {
            Self::Public => "https://graph.microsoft.com",
            Self::UsGovernment => "https://graph.microsoft.us",
            Self::UsGovernmentDod => "https://dod-graph.microsoft.us",
            Self::China => "https://microsoftgraph.chinacloudapi.cn",
        }
    }

    /// The audience a federated identity credential expects of the token
    /// it trusts in place of a secret, such as a CI job's, which the job
    /// asks its own issuer for and hands over as the client's assertion
    /// (<https://learn.microsoft.com/en-us/entra/workload-id/workload-identity-federation-create-trust>,
    /// "audiences").
    #[must_use]
    pub const fn federation_audience(self) -> &'static str {
        match self {
            Self::Public => "api://AzureADTokenExchange",
            Self::UsGovernment | Self::UsGovernmentDod => "api://AzureADTokenExchangeUSGov",
            Self::China => "api://AzureADTokenExchangeChina",
        }
    }

    /// The base URL its issuers are named under, without a `/` at its end:
    /// its sign-in host, but in China, whose documents name another.
    const fn issuer_host(self) -> &'static str {
        match self {
            Self::China => "https://login.partner.microsoftonline.cn",
            Self::Public | Self::UsGovernment | Self::UsGovernmentDod => self.login(),
        }
    }

    /// The issuer `tenant`'s discovery document and its tokens name, the
    /// v2.0 one, where `tenant` is an id: `{host}/{id}/v2.0`
    /// (<https://learn.microsoft.com/en-us/entra/identity-platform/access-token-claims-reference>,
    /// the `iss` claim). None for a domain or one of the three words, whose
    /// documents name a tenant id the caller is not given here, as the
    /// module says.
    #[must_use]
    pub fn issuer(self, tenant: &Tenant) -> Option<String> {
        (tenant.kind == TenantKind::Id).then(|| format!("{}/{tenant}/v2.0", self.issuer_host()))
    }

    /// The token endpoint of `tenant`, the v2.0 one.
    #[must_use]
    pub fn token_url(self, tenant: &Tenant) -> String {
        format!("{}/{tenant}/oauth2/v2.0/token", self.login())
    }

    /// The authorization endpoint of `tenant`, the v2.0 one, which a
    /// browser is sent to for a code.
    #[must_use]
    pub fn authorize_url(self, tenant: &Tenant) -> String {
        format!("{}/{tenant}/oauth2/v2.0/authorize", self.login())
    }

    /// Where the discovery document of `tenant` is published. The issuer
    /// it names is [`issuer`](Self::issuer), and not this address, as the
    /// module says.
    #[must_use]
    pub fn openid_configuration(self, tenant: &Tenant) -> String {
        format!(
            "{}/{tenant}/v2.0/.well-known/openid-configuration",
            self.login()
        )
    }
}

/// What a [`Tenant`] names.
///
/// The set is the platform's own and closed, so it is not
/// `non_exhaustive`: a binding matches it whole, and a kind added here is
/// one the compiler names in each.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TenantKind {
    /// One tenant, by its id: a GUID.
    Id,
    /// One tenant, by a domain verified for it, such as
    /// `contoso.onmicrosoft.com`.
    Domain,
    /// Any work or school account, or any personal Microsoft account.
    Common,
    /// Any work or school account.
    Organizations,
    /// Any personal Microsoft account.
    Consumers,
}

impl TenantKind {
    /// The kind's name, in `snake_case`: the word a vector names it by, the
    /// same in every language.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Id => "id",
            Self::Domain => "domain",
            Self::Common => "common",
            Self::Organizations => "organizations",
            Self::Consumers => "consumers",
        }
    }
}

/// The tenant a sign-in is made under, checked to be one a path may hold.
///
/// It is a tenant's id, a GUID in hexadecimal of either case; a domain of
/// it, a host name as [`HostName`] reads one, of two labels or more and
/// without the root's dot; or one of the words `common`, `organizations`
/// and `consumers`, in lower case
/// (<https://learn.microsoft.com/en-us/entra/identity-platform/v2-protocols-oidc>,
/// the `{tenant}` values). Each of these is letters, digits, `-` and `.`
/// alone, so it is written into a path as it is and names one segment of
/// it. It is kept as it was written.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Tenant {
    written: String,
    kind: TenantKind,
}

impl Tenant {
    /// `text`, where it is a tenant.
    ///
    /// # Errors
    ///
    /// [`Reason::Setting`] where it is no tenant's id, no domain and none of
    /// the three words.
    pub fn new(text: &str) -> Result<Self, Error> {
        let kind = match text {
            "common" => TenantKind::Common,
            "organizations" => TenantKind::Organizations,
            "consumers" => TenantKind::Consumers,
            _ if is_uuid(text) => TenantKind::Id,
            _ if is_domain(text) => TenantKind::Domain,
            _ => return Err(Error::new(Reason::Setting)),
        };
        Ok(Self {
            written: text.to_owned(),
            kind,
        })
    }

    /// The tenant as it was written.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.written
    }

    /// What it names.
    #[must_use]
    pub const fn kind(&self) -> TenantKind {
        self.kind
    }

    /// Whether it names one tenant, by its id or a domain, as an app's own
    /// sign-in with the client credentials grant needs.
    #[must_use]
    pub const fn is_one(&self) -> bool {
        matches!(self.kind, TenantKind::Id | TenantKind::Domain)
    }
}

impl FromStr for Tenant {
    type Err = Error;

    fn from_str(text: &str) -> Result<Self, Error> {
        Self::new(text)
    }
}

impl AsRef<str> for Tenant {
    fn as_ref(&self) -> &str {
        &self.written
    }
}

impl fmt::Display for Tenant {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.written)
    }
}

/// The scope of a token for `resource`, such as [`Cloud::graph`]: its
/// address without a `/` at its end, and `/.default`, which asks for every
/// permission the app was granted on it.
#[must_use]
pub fn default_scope(resource: &str) -> String {
    format!("{}/.default", resource.trim_end_matches('/'))
}

/// How `cloud` writes the v2.0 access tokens of `tenant` for an API that is
/// registered there, for
/// [`AccessTokens::with_form`](crate::AccessTokens::with_form)
/// (<https://learn.microsoft.com/en-us/entra/identity-platform/access-token-claims-reference>).
///
/// The `typ` of every token is `JWT`, an ID token's too. The client is in
/// `azp`, the token's id in `uti`, and the scopes in `scp`, one text cut at
/// each space; a token of an application itself has no `scp`, and its
/// permissions in `roles`.
///
/// **What tells one from an ID token** is `azpacr`, how the client proved
/// itself, or `scp`. Neither is a claim of an ID token
/// (<https://learn.microsoft.com/en-us/entra/identity-platform/id-token-claims-reference>),
/// and no policy of a tenant writes either into one, as both are restricted
/// (<https://learn.microsoft.com/en-us/entra/identity-platform/reference-claims-customization>).
/// The audience does not tell them apart: an API's v2.0 tokens name its
/// client id in `aud`, as an ID token does where one registration is both.
/// So the audience an API names here is its client id, and not its
/// `api://` address.
///
/// It is of one tenant, named by its id, and an API that takes the tokens
/// of several names each with its own keys. The document of `common` and of
/// `organizations` names a template, `{tenantid}`, in place of an issuer,
/// and is refused. A token for Microsoft Graph is refused whatever audience
/// the API names: Graph's have a form of their own, which others cannot
/// check
/// (<https://learn.microsoft.com/en-us/entra/identity-platform/access-tokens>,
/// "Validate tokens").
///
/// An API is given v1.0 tokens, of another issuer and with other claims,
/// unless its registration sets `requestedAccessTokenVersion` to `2` (the
/// same page, "Token formats"). Those are refused here, by their issuer.
///
/// ```
/// use lunarlight_oauth::vendors::microsoft::{Cloud, Tenant, token_form};
///
/// let contoso = Tenant::new("aaaabbbb-0000-cccc-1111-dddd2222eeee")?;
/// assert!(token_form(Cloud::Public, &contoso).is_ok());
/// assert!(token_form(Cloud::Public, &Tenant::new("common")?).is_err());
/// # Ok::<(), lunarlight_oauth::Error>(())
/// ```
///
/// # Errors
///
/// [`Reason::Setting`] where `tenant` is not named by its id: one named by
/// a domain has the id its discovery document names.
pub fn token_form(cloud: Cloud, tenant: &Tenant) -> Result<TokenForm, Error> {
    let issuer = cloud
        .issuer(tenant)
        .ok_or_else(|| Error::new(Reason::Setting))?;
    let graph = cloud.graph();
    Ok(TokenForm::plain("azp")
        .id_in("uti")
        .scopes_in("scp")
        .told_by_claim("azpacr")
        .told_by_claim("scp")
        .of_issuer(&issuer)
        .never_for(GRAPH)
        .never_for(graph)
        .never_for(&format!("{graph}/")))
}

/// Whether `text` is a domain a tenant may have verified: a host name of
/// two labels or more, without the root's dot, which would make it another
/// segment than the one Microsoft knows.
fn is_domain(text: &str) -> bool {
    HostName::new(text).is_ok_and(|name| !name.is_rooted() && name.labels().nth(1).is_some())
}

#[cfg(test)]
mod tests;
