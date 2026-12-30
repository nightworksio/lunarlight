//! The API a forge's host answers at, the forge a host is, and whether an
//! API is a server of its own rather than the forge's public instance, and
//! the host of the container registry beside an API.
//!
//! A person names a forge by the host its web pages are at, as a remote's
//! URL or a link to an issue does; a client asks the forge's API. These
//! read one into the other, as each forge places its API: the public
//! instances at their own, a GHE.com tenant at `api.` before its host, and
//! a server of its own below its host, at `/api/v3` (GitHub Enterprise
//! Server), `/api/v4` (GitLab) or `/api/v1` (Forgejo).

use lunarlight_http::{Base, Plain};

use crate::api::{Api, Forge, public_api};
use crate::error::{Error, Kind};

/// The host of GitHub's public instance, github.com.
pub const GITHUB_HOST: &str = "github.com";

/// The host of GitLab's public instance, gitlab.com.
pub const GITLAB_HOST: &str = "gitlab.com";

/// The host of Codeberg, the public instance of Forgejo.
pub const CODEBERG_HOST: &str = "codeberg.org";

/// What the host of every GHE.com tenant ends with: GitHub's cloud for a
/// company of its own, `<tenant>.ghe.com`, whose API is at
/// `api.<tenant>.ghe.com`.
pub const GHE_COM: &str = ".ghe.com";

/// The host of the container registry of github.com.
const GITHUB_REGISTRY: &str = "ghcr.io";

/// The host of the container registry of GitLab.com.
const GITLAB_REGISTRY: &str = "registry.gitlab.com";

/// The host of `forge`'s public instance.
const fn public_host(forge: Forge) -> &'static str {
    match forge {
        Forge::GitHub => GITHUB_HOST,
        Forge::GitLab => GITLAB_HOST,
        Forge::Forgejo => CODEBERG_HOST,
    }
}

/// `host` as origins compare it, in lower case and without the port where
/// it is `https`'s own, where it is a host alone, with any port: no scheme,
/// path, query, fragment or login, which a URL would have and a host has
/// not.
fn host_alone(host: &str) -> Option<String> {
    if host.contains(['/', '\\', '?', '#', '@']) {
        return None;
    }
    let base = Base::new(&format!("https://{host}"), Plain::Refused).ok()?;
    base.origin()
        .strip_prefix("https://")
        .map(ToOwned::to_owned)
}

/// Whether `host`, as [`host_alone`] gives it, is a GHE.com tenant's: a
/// name of its own before [`GHE_COM`].
fn tenant(host: &str) -> bool {
    host.strip_suffix(GHE_COM)
        .is_some_and(|name| !name.is_empty())
}

/// The API `forge` answers at on the host `host`, where its web pages are:
/// the public instance's own API for its host ([`GITHUB_HOST`],
/// [`GITLAB_HOST`] or [`CODEBERG_HOST`]); a GHE.com tenant's
/// `https://api.<host>`; and a server of its own's `https://<host>/api/v3`
/// on GitHub, `/api/v4` on GitLab and `/api/v1` on Forgejo. The host is
/// read in lower case, and with no port where it names `https`'s own.
///
/// # Errors
///
/// [`Kind::BadUrl`] where `host` is no host, with any port: a URL, a host
/// with a path, a query, a fragment or a login, or one no client reads as
/// a host.
pub fn api_of(forge: Forge, host: &str) -> Result<String, Error> {
    let host = host_alone(host).ok_or_else(|| Error::new(Kind::BadUrl))?;
    if host == public_host(forge) {
        return Ok(public_api(forge).to_owned());
    }
    Ok(match forge {
        Forge::GitHub if tenant(&host) => format!("https://api.{host}"),
        Forge::GitHub => format!("https://{host}/api/v3"),
        Forge::GitLab => format!("https://{host}/api/v4"),
        Forge::Forgejo => format!("https://{host}/api/v1"),
    })
}

/// The API `forge` answers at for the instance whose web pages are below
/// `root`, written as `lunarlight-oauth`'s `Instance::at` takes the same
/// instance: `https://git.example`, or `https://example.com/gitlab` for a
/// GitLab or a Forgejo installed below a path of its host. A root that is
/// an origin alone is read as its host is by [`api_of`]; one with a path
/// keeps it as it is written, but for a `/` at its end, and its API is
/// below it, at `/api/v4` on GitLab and `/api/v1` on Forgejo. So every URL
/// of that API keeps the path.
///
/// # Errors
///
/// [`Kind::BadUrl`] where `root` is no `https` URL a token may be sent
/// below: any other scheme, a login, a query or a fragment; where its path
/// is one a client would send as another, as one with `..` in it; and
/// where it has a path and the forge is GitHub, whose servers each have a
/// host of their own.
pub fn api_at(forge: Forge, root: &str) -> Result<String, Error> {
    let refused = || Error::new(Kind::BadUrl);
    let read = Base::new(root, Plain::Refused).map_err(|_| refused())?;
    if read.is_origin() {
        let origin = read.origin();
        let host = origin.strip_prefix("https://").ok_or_else(refused)?;
        return api_of(forge, host);
    }
    let below = match forge {
        Forge::GitHub => return Err(refused()),
        Forge::GitLab => "/api/v4",
        Forge::Forgejo => "/api/v1",
    };
    let api = format!("{}{below}", read.as_str().trim_end_matches('/'));
    if read.holds(&api) {
        Ok(api)
    } else {
        Err(refused())
    }
}

impl Api {
    /// The API of the instance of `forge` whose web pages are below `root`,
    /// as [`api_at`] finds it: the same instance address a sign-in to it is
    /// asked at, its path kept on every request.
    ///
    /// # Errors
    ///
    /// As [`api_at`] refuses.
    pub fn instance(forge: Forge, root: &str) -> Result<Self, Error> {
        Self::at(forge, &api_at(forge, root)?)
    }
}

/// The forge whose web pages are at `host`, where it is known by its host
/// alone: a public instance's, and GitHub for a GHE.com tenant's. None for
/// any other host, whose forge only its owner can say, nor for what is no
/// host.
#[must_use]
pub fn forge_of(host: &str) -> Option<Forge> {
    let host = host_alone(host)?;
    if tenant(&host) {
        return Some(Forge::GitHub);
    }
    [Forge::GitHub, Forge::GitLab, Forge::Forgejo]
        .into_iter()
        .find(|forge| public_host(*forge) == host)
}

/// Where the host of an API stands among its forge's: what
/// [`is_server`] and [`container_registry_of`] both tell by.
enum Placed {
    /// The forge's public instance.
    Public,
    /// Any other instance, by the host of its web pages, with any port:
    /// a `tenant` of GHE.com, which GitHub runs, or a server run by whoever
    /// runs it.
    At { host: String, tenant: bool },
}

/// Where the API of `forge` at `api` stands, by its origin; nothing where
/// it is no API's URL.
fn placed(forge: Forge, api: &str) -> Option<Placed> {
    let origin = Base::new(api, Plain::Allowed).ok()?.origin();
    let public = Base::new(public_api(forge), Plain::Refused).ok()?.origin();
    if origin == public {
        return Some(Placed::Public);
    }
    let (_, host) = origin.split_once("://")?;
    let web = host
        .strip_prefix("api.")
        .filter(|web| forge == Forge::GitHub && tenant(web));
    Some(Placed::At {
        host: web.unwrap_or(host).to_owned(),
        tenant: web.is_some(),
    })
}

/// Whether the API at `api` is a server of `forge`'s own, run by whoever
/// runs it, rather than the forge's public instance or, on GitHub, a
/// GHE.com tenant, which GitHub runs: what a caller tells apart where a
/// server may lag the public instance, as GitHub Enterprise Server does.
/// It is told by the API's origin, so a path, a `/` at its end or a case
/// of its host does not change it; what is no API's URL is no server.
#[must_use]
pub fn is_server(forge: Forge, api: &str) -> bool {
    matches!(placed(forge, api), Some(Placed::At { tenant: false, .. }))
}

/// The host of the container registry beside `forge`'s API at `api`, with
/// any port, as an image's name begins with it: `ghcr.io` for github.com,
/// `containers.<host>` for a GHE.com tenant and for a GitHub Enterprise
/// Server, which has one where its administrator turned on subdomain
/// isolation; `registry.gitlab.com` for GitLab.com; and on Forgejo the
/// instance's own host. Nothing for a self-managed GitLab, whose
/// administrator chooses the host and the port and whose API names them
/// with each [`Image`](crate::Image), and for what is no API's URL.
#[must_use]
pub fn container_registry_of(forge: Forge, api: &str) -> Option<String> {
    match (forge, placed(forge, api)?) {
        (Forge::GitHub, Placed::Public) => Some(GITHUB_REGISTRY.to_owned()),
        (Forge::GitHub, Placed::At { host, .. }) => Some(format!("containers.{host}")),
        (Forge::GitLab, Placed::Public) => Some(GITLAB_REGISTRY.to_owned()),
        (Forge::GitLab, Placed::At { .. }) => None,
        (Forge::Forgejo, Placed::Public) => Some(CODEBERG_HOST.to_owned()),
        (Forge::Forgejo, Placed::At { host, .. }) => Some(host),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::{CODEBERG_API, GITHUB_API, GITLAB_API};

    #[test]
    fn a_public_instance_s_host_names_its_forge_and_its_own_api() {
        for (forge, host, api) in [
            (Forge::GitHub, GITHUB_HOST, "https://api.github.com"),
            (Forge::GitLab, GITLAB_HOST, "https://gitlab.com/api/v4"),
            (Forge::Forgejo, CODEBERG_HOST, "https://codeberg.org/api/v1"),
        ] {
            assert_eq!(forge_of(host), Some(forge));
            assert_eq!(api_of(forge, host).unwrap(), api);
            assert!(!is_server(forge, api));
            assert!(!is_server(forge, &format!("{api}/")));
        }
        assert_eq!(forge_of("GitHub.com:443"), Some(Forge::GitHub));
    }

    #[test]
    fn a_ghe_com_tenant_is_github_with_its_api_before_its_host() {
        assert_eq!(forge_of("acme.ghe.com"), Some(Forge::GitHub));
        assert_eq!(
            api_of(Forge::GitHub, "Acme.GHE.com").unwrap(),
            "https://api.acme.ghe.com"
        );
        assert!(!is_server(Forge::GitHub, "https://api.acme.ghe.com"));
        assert_eq!(forge_of(".ghe.com"), None);
        assert_eq!(forge_of("ghe.com"), None);
        // A GHE.com host on another forge is a server of that forge's own.
        assert_eq!(
            api_of(Forge::GitLab, "acme.ghe.com").unwrap(),
            "https://acme.ghe.com/api/v4"
        );
        assert!(is_server(Forge::GitLab, "https://api.acme.ghe.com"));
    }

    #[test]
    fn a_server_of_its_own_answers_below_its_host() {
        assert_eq!(forge_of("git.example"), None);
        for (forge, api) in [
            (Forge::GitHub, "https://git.example:8443/api/v3"),
            (Forge::GitLab, "https://git.example:8443/api/v4"),
            (Forge::Forgejo, "https://git.example:8443/api/v1"),
        ] {
            assert_eq!(api_of(forge, "git.example:8443").unwrap(), api);
            assert!(is_server(forge, api));
        }
        // The public host of one forge is a server of its own on another.
        assert_eq!(
            api_of(Forge::GitHub, GITLAB_HOST).unwrap(),
            "https://gitlab.com/api/v3"
        );
        assert!(is_server(Forge::GitHub, "http://localhost:3000/api/v3"));
    }

    #[test]
    fn an_instance_below_a_path_keeps_it_on_its_api() {
        for (forge, root, api) in [
            (
                Forge::GitLab,
                "https://example.com/gitlab",
                "https://example.com/gitlab/api/v4",
            ),
            (
                Forge::GitLab,
                "https://example.com/gitlab/",
                "https://example.com/gitlab/api/v4",
            ),
            (
                Forge::Forgejo,
                "https://Example.com:8443/git",
                "https://Example.com:8443/git/api/v1",
            ),
            (Forge::GitLab, "https://gitlab.com", GITLAB_API),
            (Forge::GitHub, "https://github.com/", GITHUB_API),
            (
                Forge::GitHub,
                "https://acme.ghe.com",
                "https://api.acme.ghe.com",
            ),
            (
                Forge::GitHub,
                "https://ghe.example",
                "https://ghe.example/api/v3",
            ),
            (Forge::Forgejo, "https://codeberg.org", CODEBERG_API),
        ] {
            assert_eq!(api_at(forge, root).unwrap(), api, "{root}");
            assert_eq!(Api::instance(forge, root).unwrap().base(), api, "{root}");
        }
        let api = Api::instance(Forge::GitLab, "https://example.com/gitlab").unwrap();
        let request = api
            .asking(lunarlight_http::Method::Get, "/version")
            .unwrap();
        assert_eq!(
            request.url.expose().as_str(),
            "https://example.com/gitlab/api/v4/version"
        );
        for (forge, refused) in [
            (Forge::GitHub, "https://ghe.example/github"),
            (Forge::GitLab, "http://example.com/gitlab"),
            (Forge::GitLab, "https://user@example.com/gitlab"),
            (Forge::GitLab, "https://example.com/gitlab?x"),
            (Forge::GitLab, "https://example.com/gitlab#x"),
            (Forge::GitLab, "https://example.com/a/../gitlab"),
            (Forge::GitLab, "example.com/gitlab"),
            (Forge::Forgejo, "ftp://example.com/git"),
        ] {
            assert_eq!(
                api_at(forge, refused).unwrap_err().reason(),
                Kind::BadUrl,
                "{refused}"
            );
            let made = Api::instance(forge, refused).map(|_| ());
            assert_eq!(made.map_err(|e| e.reason()), Err(Kind::BadUrl), "{refused}");
        }
    }

    #[test]
    fn what_is_no_host_is_refused() {
        for written in [
            "",
            "https://github.com",
            "git.example/acme",
            "git.example/",
            "git.example?x",
            "git.example#x",
            "user@git.example",
            "git.example\\x",
            "git example",
            "git.example:x",
        ] {
            let refused = api_of(Forge::GitLab, written).unwrap_err();
            assert_eq!(refused.reason(), Kind::BadUrl, "{written:?}");
            assert_eq!(forge_of(written), None, "{written:?}");
        }
        assert!(!is_server(Forge::GitHub, "git.example"));
        assert!(!is_server(Forge::GitHub, "ftp://git.example"));
    }

    #[test]
    fn a_registry_is_beside_its_api_where_the_forge_places_it() {
        for (forge, api, registry) in [
            (Forge::GitHub, GITHUB_API, Some("ghcr.io")),
            (
                Forge::GitHub,
                "https://api.Acme.ghe.com/",
                Some("containers.acme.ghe.com"),
            ),
            (
                Forge::GitHub,
                "https://ghe.example/api/v3",
                Some("containers.ghe.example"),
            ),
            (Forge::GitLab, GITLAB_API, Some("registry.gitlab.com")),
            (Forge::GitLab, "https://git.example/api/v4", None),
            (Forge::Forgejo, CODEBERG_API, Some("codeberg.org")),
            (
                Forge::Forgejo,
                "http://git.example:3000/api/v1",
                Some("git.example:3000"),
            ),
            // A host of GHE.com's form is a server of another forge's own.
            (
                Forge::Forgejo,
                "https://api.acme.ghe.com/api/v1",
                Some("api.acme.ghe.com"),
            ),
            (Forge::GitHub, "ghe.example", None),
        ] {
            assert_eq!(
                container_registry_of(forge, api).as_deref(),
                registry,
                "{api}"
            );
        }
    }
}
