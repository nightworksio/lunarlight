//! How an issuer writes its access tokens, where it does not write them as
//! RFC 9068 does: what stands for each thing that is asked of one, and what
//! tells one from an ID token.

use lunarlight_json::Node;

use crate::answer::member;
use crate::error::{Error, Reason};
use crate::granted::AccessToken;

/// What a JWT access token's header says it is (RFC 9068, section 2.1).
const ACCESS_TOKEN: &str = "at+jwt";

/// What the header of any JWT may say it is (RFC 7519, section 5.1).
const JWT: &str = "jwt";

/// What a media type may be written with before it, which a `typ` may leave
/// out (RFC 7515, section 4.1.9).
const APPLICATION: &str = "application/";

/// The claims that say a token is an ID token: the `nonce` of the sign-in
/// it answers, and the hashes of the token and the code it came with
/// (`OpenID` Connect Core 1.0, sections 2 and 3.3.2.11).
pub(crate) const OF_AN_ID_TOKEN: [&str; 3] = ["at_hash", "c_hash", "nonce"];

/// The claims an ID token may make (`OpenID` Connect Core 1.0, sections 2,
/// 3.3.2.11 and 5.1), the `sid` of its session, and those any JWT may make
/// (RFC 7519, section 4.1). One of them tells nobody that a token is an
/// access token.
pub(crate) const IN_AN_ID_TOKEN: [&str; 34] = [
    "acr",
    "address",
    "amr",
    "at_hash",
    "aud",
    "auth_time",
    "azp",
    "birthdate",
    "c_hash",
    "email",
    "email_verified",
    "exp",
    "family_name",
    "gender",
    "given_name",
    "iat",
    "iss",
    "jti",
    "locale",
    "middle_name",
    "name",
    "nbf",
    "nickname",
    "nonce",
    "phone_number",
    "phone_number_verified",
    "picture",
    "preferred_username",
    "profile",
    "sid",
    "sub",
    "updated_at",
    "website",
    "zoneinfo",
];

/// How one issuer writes its access tokens.
///
/// RFC 9068 is how one is written unless an API says otherwise
/// ([`rfc9068`](Self::rfc9068)): its `typ` says it is an access token, and
/// each claim has its place. Many a sign-in server writes them its own way,
/// with a `typ` that says no more than `JWT`, so an API that takes the
/// tokens of one says how that one writes them, for that issuer alone
/// ([`AccessTokens::with_form`](crate::AccessTokens::with_form)). The
/// `vendors` feature has the forms of the servers most APIs meet.
///
/// An ID token of the same issuer is signed by the same key, and its `typ`
/// is `JWT` too. So a [`plain`](Self::plain) form also says what tells an
/// access token from it, and is refused where it says nothing, or names a
/// claim an ID token may make. A token is an access token where one of
/// these holds, so each has to be enough alone:
///
/// - [`told_by_claim`](Self::told_by_claim): it makes a claim the issuer
///   writes into no ID token.
/// - [`told_by_text`](Self::told_by_text): a claim says it in a word.
/// - [`told_by_audience`](Self::told_by_audience): it is not meant for the
///   client it was given to, as every ID token is.
///
/// A token with a `nonce`, an `at_hash` or a `c_hash` is taken for an ID
/// token whatever else it says. A form changes nothing else: the audience,
/// the times, the algorithm and the signature are asked of every token.
///
/// ```
/// use lunarlight_oauth::TokenForm;
///
/// // An issuer that names the client in `azp`, writes its scopes as a list
/// // in `scp`, and marks each access token with a `use` of `access`.
/// let form = TokenForm::plain("azp")
///     .scopes_listed_in("scp")
///     .told_by_text("use", "access");
/// assert_ne!(form, TokenForm::rfc9068());
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TokenForm {
    /// Whether its `typ` has to say it is an access token.
    typed: bool,
    client: String,
    id: Option<String>,
    scopes: String,
    /// Whether `scopes` is a list, and not one text cut at each space.
    listed: bool,
    /// The names that lead to the list of roles, the outermost first.
    roles: Vec<String>,
    tells: Vec<Tell>,
    /// The one issuer it is of, where it is of one alone.
    issuer: Option<String>,
    /// The audiences whose tokens nobody else can check.
    apart: Vec<String>,
}

/// What tells an access token from an ID token of the same issuer.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Tell {
    /// It makes this claim.
    Claim(String),
    /// This claim is this text.
    Text(String, String),
    /// Its client is not among its audiences.
    Audience,
}

impl TokenForm {
    /// As RFC 9068 (section 2) has it: a `typ` of `at+jwt`, the client in
    /// `client_id`, the token's id in `jti`, its scopes in `scope`, cut at
    /// each space, and the roles in `roles`.
    #[must_use]
    pub fn rfc9068() -> Self {
        Self {
            typed: true,
            ..Self::plain("client_id")
        }
    }

    /// One whose `typ` is `JWT`, or is not there, and tells nothing, and
    /// whose client is in the claim `client`. The rest is where RFC 9068 has
    /// it until it is said to be elsewhere. A token that does say `at+jwt`
    /// is read the same way.
    ///
    /// It is refused until it says what tells its access tokens from ID
    /// tokens.
    #[must_use]
    pub fn plain(client: &str) -> Self {
        Self {
            typed: false,
            client: client.to_owned(),
            id: Some("jti".to_owned()),
            scopes: "scope".to_owned(),
            listed: false,
            roles: vec!["roles".to_owned()],
            tells: Vec::new(),
            issuer: None,
            apart: Vec::new(),
        }
    }

    /// It, with the token's own id in `claim`, in place of `jti`.
    #[must_use]
    pub fn id_in(mut self, claim: &str) -> Self {
        self.id = Some(claim.to_owned());
        self
    }

    /// It, where a token has no id of its own.
    #[must_use]
    pub fn without_id(mut self) -> Self {
        self.id = None;
        self
    }

    /// It, with its scopes in `claim`, one text cut at each space.
    #[must_use]
    pub fn scopes_in(mut self, claim: &str) -> Self {
        claim.clone_into(&mut self.scopes);
        self.listed = false;
        self
    }

    /// It, with its scopes in `claim`, a list with a text for each.
    #[must_use]
    pub fn scopes_listed_in(mut self, claim: &str) -> Self {
        claim.clone_into(&mut self.scopes);
        self.listed = true;
        self
    }

    /// It, with the roles in the list `path` leads to, the outermost claim
    /// first: `["realm_access", "roles"]` is the `roles` of the object
    /// `realm_access`. A token without that list has no roles.
    #[must_use]
    pub fn roles_in(mut self, path: &[&str]) -> Self {
        self.roles = path.iter().map(|&name| name.to_owned()).collect();
        self
    }

    /// It, where a token that makes the claim `claim` is an access token, as
    /// the issuer writes it into no ID token.
    #[must_use]
    pub fn told_by_claim(mut self, claim: &str) -> Self {
        self.tells.push(Tell::Claim(claim.to_owned()));
        self
    }

    /// It, where a token whose claim `claim` is `text` is an access token,
    /// as the issuer writes another text there into an ID token.
    #[must_use]
    pub fn told_by_text(mut self, claim: &str, text: &str) -> Self {
        self.tells
            .push(Tell::Text(claim.to_owned(), text.to_owned()));
        self
    }

    /// It, where a token whose client is not among its audiences is an
    /// access token. An ID token names the client it was given to in its
    /// `aud` (`OpenID` Connect Core 1.0, section 2), so this is for an issuer
    /// that knows an API by another name than any client's.
    #[must_use]
    pub fn told_by_audience(mut self) -> Self {
        self.tells.push(Tell::Audience);
        self
    }

    /// It, for `issuer` alone: the keys of any other are refused with it.
    #[must_use]
    pub fn of_issuer(mut self, issuer: &str) -> Self {
        self.issuer = Some(issuer.to_owned());
        self
    }

    /// It, where a token that is for `audience` is not one others can
    /// check, and so is refused though the API names that audience.
    #[must_use]
    pub fn never_for(mut self, audience: &str) -> Self {
        self.apart.push(audience.to_owned());
        self
    }

    /// That the tokens of `issuer` can be read by it.
    ///
    /// An issuer that holds a `{` or a `}` is a template, as a server that
    /// signs for many tenants publishes one, and is the issuer of no token.
    ///
    /// # Errors
    ///
    /// [`Reason::Setting`] where `issuer` is a template, or not the one the
    /// form is of; where a claim it names has no name; and where nothing it
    /// says tells an access token from an ID token.
    pub(crate) fn suits(&self, issuer: &str) -> Result<(), Error> {
        let named = [&self.client, &self.scopes]
            .into_iter()
            .chain(&self.id)
            .chain(&self.roles)
            .all(|name| !name.is_empty());
        let told = self.typed || !self.tells.is_empty();
        let ours = self.issuer.as_deref().is_none_or(|of| of == issuer);
        if named
            && told
            && self.tells.iter().all(Tell::tells)
            && ours
            && !issuer.contains(['{', '}'])
        {
            Ok(())
        } else {
            Err(Error::new(Reason::Setting))
        }
    }

    /// Whether a token whose header has `typ` may be of this form: it says
    /// it is an access token, or, where the form is a plain one, a JWT or
    /// nothing.
    pub(crate) fn takes(&self, typ: Option<&str>) -> bool {
        let Some(typ) = typ else {
            return !self.typed;
        };
        let typ = typ.to_ascii_lowercase();
        let typ = typ.strip_prefix(APPLICATION).unwrap_or(&typ);
        typ == ACCESS_TOKEN || (!self.typed && typ == JWT)
    }

    /// Whether the token whose claims are `root`, read as `says`, is an
    /// access token and no ID token. One whose `typ` had to say so has said
    /// it.
    pub(crate) fn tells(&self, root: &Node<'_>, says: &AccessToken) -> bool {
        self.typed
            || (OF_AN_ID_TOKEN
                .iter()
                .all(|claim| member(root, claim).is_none())
                && self.tells.iter().any(|tell| tell.holds(root, says)))
    }

    /// Whether one of `audiences` is one whose tokens nobody else can check.
    pub(crate) fn is_apart(&self, audiences: &[String]) -> bool {
        audiences
            .iter()
            .any(|audience| self.apart.contains(audience))
    }

    /// The claim its client is in.
    pub(crate) fn client(&self) -> &str {
        &self.client
    }

    /// The claim its id is in, where it has one.
    pub(crate) fn id(&self) -> Option<&str> {
        self.id.as_deref()
    }

    /// The claim its scopes are in, and whether they are a list.
    pub(crate) fn scopes(&self) -> (&str, bool) {
        (&self.scopes, self.listed)
    }

    /// The names that lead to its roles, the outermost first.
    pub(crate) fn roles(&self) -> &[String] {
        &self.roles
    }
}

impl Tell {
    /// Whether it can tell one at all: a claim that an ID token may make
    /// cannot, nor one with no name.
    fn tells(&self) -> bool {
        match self {
            Self::Claim(claim) | Self::Text(claim, _) => {
                !claim.is_empty() && !IN_AN_ID_TOKEN.contains(&claim.as_str())
            }
            Self::Audience => true,
        }
    }

    /// Whether it holds of the claims `root`, read as `says`.
    fn holds(&self, root: &Node<'_>, says: &AccessToken) -> bool {
        match self {
            Self::Claim(claim) => member(root, claim).is_some(),
            Self::Text(claim, text) => says.claim(claim) == Some(text.as_str()),
            Self::Audience => says.client_id().is_some_and(|client| {
                !client.is_empty() && !says.audiences().iter().any(|one| one == client)
            }),
        }
    }
}

#[cfg(test)]
mod tests;
