//! `Lunarlight\OAuth\Vendors\`: what the services that write OAuth their
//! own way need, Microsoft Entra's clouds and tenants, Google's endpoints,
//! and the token forms of Keycloak, Auth0 and Okta, over the crate's.

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use lunarlight_oauth::vendors::{auth0, google, keycloak, microsoft, okta};

use super::{OAuthError, TokenForm};
use crate::enumeration;
use crate::thrown::made_by_factories;

/// A Microsoft cloud, which has endpoints of its own, by the name each has
/// in every language. `Public` is a word of PHP's, which `#[php_enum]`
/// refuses, so it is made by `enumeration!`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cloud {
    /// Microsoft's public, global cloud.
    Public,
    /// Azure Government, for Office 365 GCC High (US Government L4).
    UsGovernment,
    /// Azure Government, for the Department of Defense's environment (US
    /// Government L5), whose Microsoft Graph is a host of its own.
    UsGovernmentDod,
    /// Microsoft's cloud in China, operated by 21Vianet.
    China,
}

enumeration::enumeration!(Cloud, "Lunarlight\\OAuth\\Vendors\\Cloud", [
    Public = "Public": "public",
    UsGovernment = "UsGovernment": "us_government",
    UsGovernmentDod = "UsGovernmentDod": "us_government_dod",
    China = "China": "china",
]);

impl Cloud {
    /// The crate's cloud this case is.
    const fn read(self) -> microsoft::Cloud {
        match self {
            Self::Public => microsoft::Cloud::Public,
            Self::UsGovernment => microsoft::Cloud::UsGovernment,
            Self::UsGovernmentDod => microsoft::Cloud::UsGovernmentDod,
            Self::China => microsoft::Cloud::China,
        }
    }
}

/// Registers `Cloud`, whose case `Public` `#[php_enum]` refuses.
///
/// # Errors
///
/// Where PHP refuses the enum, which it does only for a name in use.
pub(super) fn startup() -> ext_php_rs::error::Result<()> {
    crate::cases::plain::<Cloud>()
}

/// What a tenant names, by the name each has in every language.
#[php_enum]
#[php(name = "Lunarlight\\OAuth\\Vendors\\TenantKind")]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TenantKind {
    /// One tenant, by its id: a GUID.
    #[default]
    #[php(value = "id")]
    Id,
    /// One tenant, by one of its domains.
    #[php(value = "domain")]
    Domain,
    /// Any tenant, and any personal account.
    #[php(value = "common")]
    Common,
    /// Any tenant's work or school account.
    #[php(value = "organizations")]
    Organizations,
    /// Personal Microsoft accounts alone.
    #[php(value = "consumers")]
    Consumers,
}

/// A Microsoft Entra tenant, as an endpoint names it: one tenant, by its id
/// or a domain, or one of the names that let several sign in.
#[php_class]
#[php(name = "Lunarlight\\OAuth\\Vendors\\Tenant")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Tenant(microsoft::Tenant);

#[php_impl]
impl Tenant {
    /// The tenant `text` names: a GUID, a domain, `common`,
    /// `organizations` or `consumers`.
    ///
    /// # Errors
    ///
    /// An `OAuthError` of `bad_setting` where it is none of them.
    pub fn __construct(text: &str) -> Result<Self, PhpException> {
        microsoft::Tenant::new(text)
            .map(Self)
            .map_err(OAuthError::thrown)
    }

    /// As it is written in an endpoint.
    #[php(getter)]
    pub fn get_text(&self) -> String {
        self.0.as_str().to_owned()
    }

    /// What it names, the case of the crate's kind matched whole.
    #[php(getter)]
    pub fn get_kind(&self) -> TenantKind {
        match self.0.kind() {
            microsoft::TenantKind::Id => TenantKind::Id,
            microsoft::TenantKind::Domain => TenantKind::Domain,
            microsoft::TenantKind::Common => TenantKind::Common,
            microsoft::TenantKind::Organizations => TenantKind::Organizations,
            microsoft::TenantKind::Consumers => TenantKind::Consumers,
        }
    }

    /// Whether it is one tenant, by its id or a domain, and not one of the
    /// three words that let several sign in.
    #[php(getter)]
    pub fn get_one(&self) -> bool {
        self.0.is_one()
    }
}

/// Microsoft Entra ID: the endpoints of each cloud and tenant, and how its
/// access tokens are written. Only its static methods are called.
#[php_class]
#[php(name = "Lunarlight\\OAuth\\Vendors\\Microsoft")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct Microsoft;

#[php_impl]
impl Microsoft {
    /// Where `cloud` signs in.
    pub fn login(cloud: Cloud) -> &'static str {
        cloud.read().login()
    }

    /// Where `cloud`'s Microsoft Graph is.
    pub fn graph(cloud: Cloud) -> &'static str {
        cloud.read().graph()
    }

    /// The audience a token another party issued is exchanged under, for a
    /// federated credential of `cloud`.
    pub fn federation_audience(cloud: Cloud) -> &'static str {
        cloud.read().federation_audience()
    }

    /// The v2.0 issuer `tenant`'s tokens name in `cloud`, where it is named
    /// by its id: one named by a domain or one of the three words has the
    /// id its discovery document names.
    pub fn issuer(cloud: Cloud, tenant: &Tenant) -> Option<String> {
        cloud.read().issuer(&tenant.0)
    }

    /// The token endpoint of `tenant` in `cloud`.
    pub fn token_url(cloud: Cloud, tenant: &Tenant) -> String {
        cloud.read().token_url(&tenant.0)
    }

    /// The authorization endpoint of `tenant` in `cloud`.
    pub fn authorize_url(cloud: Cloud, tenant: &Tenant) -> String {
        cloud.read().authorize_url(&tenant.0)
    }

    /// Where the metadata of `tenant` in `cloud` is published.
    pub fn openid_configuration(cloud: Cloud, tenant: &Tenant) -> String {
        cloud.read().openid_configuration(&tenant.0)
    }

    /// The scope that asks for every permission an application was granted
    /// on `resource`: `{resource}/.default`.
    pub fn default_scope(resource: &str) -> String {
        microsoft::default_scope(resource)
    }

    /// How `tenant`'s v2.0 access tokens are written in `cloud`, for its own
    /// issuer: v1.0 tokens are refused, by their issuer.
    ///
    /// # Errors
    ///
    /// An `OAuthError` of `bad_setting` where `tenant` is not named by its
    /// id.
    pub fn token_form(cloud: Cloud, tenant: &Tenant) -> Result<TokenForm, PhpException> {
        microsoft::token_form(cloud.read(), &tenant.0)
            .map(TokenForm)
            .map_err(OAuthError::thrown)
    }
}

/// Google's endpoints, and the audience a workload identity provider is
/// asked under. Only its constants and its static methods are read.
#[php_class]
#[php(name = "Lunarlight\\OAuth\\Vendors\\Google")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct Google;

#[php_impl]
impl Google {
    /// Its token endpoint.
    const TOKEN_URL: &str = google::TOKEN_URL;

    /// The issuer of its tokens, as its metadata names it.
    const ISSUER: &str = google::ISSUER;

    /// The most seconds an assertion of a service account lasts.
    const LIFETIME: u64 = google::LIFETIME.as_secs();

    /// The token endpoint of its security token service, where a token
    /// another party issued is exchanged.
    const STS_TOKEN_URL: &str = google::STS_TOKEN_URL;

    /// The issuers its ID tokens name: `ISSUER`, and the same without its
    /// scheme, as older tokens write it.
    pub fn id_token_issuers() -> Vec<&'static str> {
        google::ID_TOKEN_ISSUERS.to_vec()
    }

    /// The audience a token is exchanged under for the workload identity
    /// provider `provider`, its full resource name.
    pub fn workload_audience(provider: &str) -> String {
        google::workload_audience(provider)
    }
}

/// Keycloak, whose access tokens are told from its ID tokens by their claim
/// `typ`, `Bearer` and not `ID`, and hold their roles in `realm_access`.
/// Only its static method is called.
#[php_class]
#[php(name = "Lunarlight\\OAuth\\Vendors\\Keycloak")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct Keycloak;

#[php_impl]
impl Keycloak {
    /// How its access tokens are written.
    pub fn token_form() -> TokenForm {
        TokenForm(keycloak::token_form())
    }
}

/// Auth0, whose access tokens are told from its ID tokens by their
/// audience, and name their client in `azp`. Only its static method is
/// called.
#[php_class]
#[php(name = "Lunarlight\\OAuth\\Vendors\\Auth0")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct Auth0;

#[php_impl]
impl Auth0 {
    /// How its access tokens are written.
    pub fn token_form() -> TokenForm {
        TokenForm(auth0::token_form())
    }
}

/// Okta, whose authorization servers write access tokens their own way.
/// Only its static method is called.
#[php_class]
#[php(name = "Lunarlight\\OAuth\\Vendors\\Okta")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct Okta;

#[php_impl]
impl Okta {
    /// How the access tokens of the authorization server `issuer` are
    /// written.
    ///
    /// # Errors
    ///
    /// An `OAuthError` of `bad_setting` where `issuer` is no custom
    /// authorization server's, `https://{domain}/oauth2/{id}`: the
    /// organization's own server's tokens are for Okta to check alone.
    pub fn token_form(issuer: &str) -> Result<TokenForm, PhpException> {
        okta::token_form(issuer)
            .map(TokenForm)
            .map_err(OAuthError::thrown)
    }
}
