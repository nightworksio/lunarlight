//! The credentials the endpoint of an ECS task or an EKS pod answers.

use std::fmt;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

use jiff::Timestamp;
use lunarlight_http::{Base, Credential, Http, Method, Plain, Request, Response};
use lunarlight_secret::{Secret, SecretError, SecretText, Secrets};
use lunarlight_url::{Host, Url};
use zeroize::Zeroize;

use super::{
    CredentialsError, CredentialsKind, Dated, MOST_ANSWER_BYTES, Provide, answered, asked, object,
    refusal, text, unread,
};

/// The variable naming the path of the endpoint below
/// [`CONTAINER_ENDPOINT`], as ECS sets it for a task with a role.
pub const CONTAINER_CREDENTIALS_RELATIVE_URI: &str = "AWS_CONTAINER_CREDENTIALS_RELATIVE_URI";

/// The variable naming the endpoint whole, as EKS Pod Identity and a local
/// stand-in set it.
pub const CONTAINER_CREDENTIALS_FULL_URI: &str = "AWS_CONTAINER_CREDENTIALS_FULL_URI";

/// The secret the endpoint is asked with in `Authorization`, where there is
/// one: the variable of that name, or the file `…_FILE` names, which EKS
/// Pod Identity writes and rotates.
pub const CONTAINER_AUTHORIZATION_TOKEN: &str = "AWS_CONTAINER_AUTHORIZATION_TOKEN";

/// Where ECS answers a task's credentials, the path after it.
pub const CONTAINER_ENDPOINT: &str = "http://169.254.170.2";

/// The addresses a container's endpoint is at, which are asked over plain
/// HTTP as the platform serves them: ECS's, and EKS Pod Identity's in IPv4
/// and in IPv6.
pub const CONTAINER_ADDRESSES: [IpAddr; 3] = [
    IpAddr::V4(Ipv4Addr::new(169, 254, 170, 2)),
    IpAddr::V4(Ipv4Addr::new(169, 254, 170, 23)),
    IpAddr::V6(Ipv6Addr::new(0xfd00, 0x0ec2, 0, 0, 0, 0, 0, 0x23)),
];

/// Where a container's credentials are asked for: a URL over HTTPS, or one
/// over plain HTTP to one of the [`CONTAINER_ADDRESSES`] or to this machine,
/// and the address it is held to where its host is one.
///
/// The token it is asked with travels in the clear over plain HTTP, so no
/// other host is asked so, whatever a variable names. It holds no login,
/// so it is shown whole.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContainerEndpoint {
    url: String,
    address: Option<IpAddr>,
}

impl ContainerEndpoint {
    /// The endpoint the variables `var` reads name, as the AWS SDKs read
    /// them: [`CONTAINER_CREDENTIALS_RELATIVE_URI`] after
    /// [`CONTAINER_ENDPOINT`], or else [`CONTAINER_CREDENTIALS_FULL_URI`].
    /// A variable that is set and empty names none.
    ///
    /// # Errors
    ///
    /// [`CredentialsKind::Unset`] where neither is set, and what
    /// [`new`](Self::new) refuses.
    pub fn configured(var: impl Fn(&str) -> Option<String>) -> Result<Self, CredentialsError> {
        let set = |name: &str| var(name).filter(|value| !value.is_empty());
        if let Some(path) = set(CONTAINER_CREDENTIALS_RELATIVE_URI) {
            return Self::new(&format!("{CONTAINER_ENDPOINT}{path}"));
        }
        let unset = || {
            CredentialsError::new(
                CredentialsKind::Unset,
                format_args!(
                    "neither {CONTAINER_CREDENTIALS_RELATIVE_URI} nor {CONTAINER_CREDENTIALS_FULL_URI} is set"
                ),
            )
        };
        Self::new(&set(CONTAINER_CREDENTIALS_FULL_URI).ok_or_else(unset)?)
    }

    /// The endpoint at `url`.
    ///
    /// It is read as `lunarlight_http::Base` reads an endpoint, byte by
    /// byte, and its host as the client that sends to it reads one, so a
    /// path that would carry the URL to another host is read as that host.
    ///
    /// # Errors
    ///
    /// [`CredentialsKind::NotAllowed`] where `url` is not one of a host
    /// over `https://` or `http://` in lower case, holds a byte that is not
    /// printable ASCII, a login or a fragment, or is over plain HTTP to a
    /// host that is none of the [`CONTAINER_ADDRESSES`], a loopback address
    /// or `localhost`.
    pub fn new(url: &str) -> Result<Self, CredentialsError> {
        let not_allowed = || {
            CredentialsError::new(
                CredentialsKind::NotAllowed,
                "the credentials of a container are asked of a URL over HTTPS, or over plain HTTP of its endpoint or this machine alone",
            )
        };
        Base::endpoint(url, Plain::Allowed).map_err(|_| not_allowed())?;
        let read = Url::parse(url).map_err(|_| not_allowed())?;
        let address = match read.host() {
            Some(Host::Ipv4(address)) => Some(IpAddr::V4(address)),
            Some(Host::Ipv6(address)) => Some(IpAddr::V6(address)),
            _ => None,
        };
        let allowed = read.scheme() == "https"
            || match address {
                Some(address) => address.is_loopback() || CONTAINER_ADDRESSES.contains(&address),
                None => read.host() == Some(Host::Domain("localhost")),
            };
        if !allowed {
            return Err(not_allowed());
        }
        Ok(Self {
            url: url.to_owned(),
            address,
        })
    }

    /// Its URL, as it was written.
    #[must_use]
    pub fn url(&self) -> &str {
        &self.url
    }

    /// The address its host is, where it is one: what its request is held
    /// to, so that nothing that looks names up leads it elsewhere.
    #[must_use]
    pub const fn address(&self) -> Option<IpAddr> {
        self.address
    }

    /// The request for the credentials, with `token` in `Authorization`
    /// where there is one, held to the endpoint's address where it has one,
    /// and reading at most [`MOST_ANSWER_BYTES`]. It changes nothing, so it
    /// may be sent again where it went unanswered.
    ///
    /// # Errors
    ///
    /// [`CredentialsKind::Unreadable`] where the token is empty or is not
    /// one a header carries as it is, as `http`'s [`Credential`] checks one.
    pub fn request(&self, token: Option<&Secret<String>>) -> Result<Request, CredentialsError> {
        let mut request = Request::new(Method::Get, SecretText::plain(self.url.as_str()))
            .at_most(MOST_ANSWER_BYTES);
        if let Some(token) = token {
            let carried = Credential::new(token.clone());
            let refused =
                |_| CredentialsError::new(CredentialsKind::Unreadable, Credential::REFUSED);
            request = request.header("Authorization", carried.map_err(refused)?.value());
        }
        request.addresses = self.address.map(|address| vec![address]);
        Ok(request)
    }
}

/// The credentials `response`, a container's endpoint's answer, holds: its
/// `AccessKeyId` and `SecretAccessKey`, its `Token` where they are
/// temporary, and its `Expiration` where they expire. The body it came in
/// is wiped once it is read, whatever is read from it.
///
/// # Errors
///
/// [`CredentialsKind::Unavailable`] where the status is 429 or 500 and
/// more; [`CredentialsKind::Refused`] where it is any other that is no
/// success; and [`CredentialsKind::Malformed`] where the body is no JSON
/// object, names a member twice, has no id or secret or an empty one, holds
/// one of the four as anything but a string, or an `Expiration` that is no
/// instant in RFC 3339.
pub fn container_answer(mut response: Response) -> Result<Dated, CredentialsError> {
    let read = read(&response);
    if let Some(body) = response.body.as_mut() {
        body.zeroize();
    }
    read
}

/// What [`container_answer`] reads, the body left as it is.
fn read(response: &Response) -> Result<Dated, CredentialsError> {
    if !response.succeeded() {
        return Err(refusal(response.status, None, &[]));
    }
    let malformed = CredentialsError::new(
        CredentialsKind::Malformed,
        "the answer is not credentials as a container's endpoint writes them",
    );
    let body = response.body.as_deref().ok_or_else(|| malformed.clone())?;
    let document = object(body).ok_or_else(|| malformed.clone())?;
    let root = document.root();
    let member = |name: &str| text(&root, name, &malformed);
    let id = member("AccessKeyId")?.unwrap_or_default();
    let secret = member("SecretAccessKey")?.unwrap_or_default();
    let token = member("Token")?;
    let until = member("Expiration")?
        .map(|until| until.parse::<Timestamp>().map_err(|_| malformed.clone()))
        .transpose()?;
    let credentials = answered(id, secret, token).ok_or(malformed)?;
    Ok(Dated::new(credentials, until))
}

/// The credentials a container's endpoint answers, asked with the token
/// `S` holds where it holds one, through `H`.
///
/// Its `Debug` shows the endpoint, and neither the token nor the client.
pub struct Container<S, H> {
    endpoint: ContainerEndpoint,
    secrets: S,
    http: H,
}

impl<S, H> Container<S, H> {
    /// The credentials of the endpoint `endpoint`, asked with the token
    /// `secrets` holds under [`CONTAINER_AUTHORIZATION_TOKEN`], where it
    /// holds one, through `http`.
    #[must_use]
    pub const fn new(endpoint: ContainerEndpoint, secrets: S, http: H) -> Self {
        Self {
            endpoint,
            secrets,
            http,
        }
    }

    /// The credentials of the endpoint the variables `var` reads name, as
    /// [`ContainerEndpoint::configured`] reads it.
    ///
    /// # Errors
    ///
    /// As [`ContainerEndpoint::configured`].
    pub fn configured(
        var: impl Fn(&str) -> Option<String>,
        secrets: S,
        http: H,
    ) -> Result<Self, CredentialsError> {
        let endpoint = ContainerEndpoint::configured(var)?;
        Ok(Self::new(endpoint, secrets, http))
    }
}

impl<S, H> fmt::Debug for Container<S, H> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Container")
            .field("endpoint", &self.endpoint.url)
            .finish_non_exhaustive()
    }
}

impl<S: Secrets, H: Http> Provide for Container<S, H> {
    async fn credentials(&self) -> Result<Dated, CredentialsError> {
        let token = match self.secrets.get(CONTAINER_AUTHORIZATION_TOKEN).await {
            Ok(token) => Some(token),
            // ECS asks for none.
            Err(SecretError::Missing { .. }) => None,
            Err(error) => return Err(unread(&error)),
        };
        let request = self.endpoint.request(token.as_ref())?;
        container_answer(asked(&self.http, request).await?)
    }
}
