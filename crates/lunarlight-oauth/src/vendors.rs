//! Where the services most callers ask for a token publish their endpoints,
//! and what each expects that OAuth itself does not say.
//!
//! The engine names no service's address, and asks for none: the caller
//! hands it the endpoint. A few services are asked so often that every caller
//! would copy the same addresses, and copying them is where mistakes are
//! made: a sovereign cloud's host, a tenant written into a path, a scope
//! Microsoft spells its own way, a forge below a path of its host. They are
//! written here once, each from the vendor's own documentation, which each
//! item cites.
//!
//! - [`microsoft`]: the Microsoft identity platform in each of Microsoft's
//!   clouds, its endpoints for a [`Tenant`](microsoft::Tenant) that is
//!   checked before it is written into a path.
//! - [`google`]: Google's token endpoint, its issuer, and how long it lets
//!   a token and an assertion last.
//! - [`forge`]: where GitHub, GitLab and Forgejo are asked for a sign-in, on
//!   their public hosts and on an [`Instance`](forge::Instance) of one's
//!   own, and what each expects of it.
//! - [`microsoft::token_form`], [`keycloak`], [`auth0`] and [`okta`]: how
//!   each writes the access tokens an API is handed, and what tells one from
//!   an ID token there, as a [`TokenForm`](crate::TokenForm).
//!
//! Nothing here sends a request or changes how an answer is read by itself:
//! a form is handed to
//! [`AccessTokens::with_form`](crate::AccessTokens::with_form), and the
//! addresses are handed to [`Grant::request`](crate::Grant::request),
//! [`Authorization::url`](crate::Authorization::url) and
//! [`WellKnown`](crate::WellKnown) like any other. The answers of other
//! services differ from RFC 6749 in ways the engine reads already, such as
//! a lifetime written as a string or a refusal answered with `200`, so they
//! have no row here.

pub mod auth0;
pub mod forge;
pub mod google;
pub mod keycloak;
pub mod microsoft;
pub mod okta;
