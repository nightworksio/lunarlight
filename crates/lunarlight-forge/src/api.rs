//! A forge's API, as its client reaches it: which forge it is, where it
//! answers, with what token, and how much of each answer is read.

use lunarlight_http::{Base, Credential, Method, Plain, Request, media};
use lunarlight_secret::{Secret, SecretText};

use crate::error::{Error, Kind};

/// GitHub's own REST API. A GitHub Enterprise Server's is at
/// `https://<host>/api/v3`, and a GHE.com tenant's at
/// `https://api.<tenant>.ghe.com`.
pub const GITHUB_API: &str = "https://api.github.com";

/// GitLab.com's REST API. A self-managed GitLab's is at
/// `https://<host>/api/v4`, under any relative root it is served at.
pub const GITLAB_API: &str = "https://gitlab.com/api/v4";

/// Codeberg's API, the Forgejo most projects are on. Another Forgejo's, or
/// a Gitea's, is at `https://<host>/api/v1`.
pub const CODEBERG_API: &str = "https://codeberg.org/api/v1";

/// The version of GitHub's REST API the requests are written against, which
/// each names, so that GitHub answers them as that version does.
pub const GITHUB_VERSION: &str = "2022-11-28";

/// The media type GitHub's REST API answers JSON in.
pub const GITHUB_MEDIA: &str = "application/vnd.github+json";

/// Who asks, where the caller names no one: GitHub refuses a request that
/// does not say, and the others can only complain to a sender they can
/// name.
pub const AGENT: &str = "lunarlight-forge";

/// The most items a page asks for: GitHub and GitLab list no more.
pub const MOST_PAGE: usize = 100;

/// How many items a page of Forgejo's asks for, where the caller sets no
/// other: Forgejo and Gitea list at most 50 unless their operator raised
/// it.
pub const FORGEJO_PAGE: usize = 50;

/// The most items a listing reads, where the caller sets no other.
pub const MOST_ITEMS: usize = 1_000;

/// The most pages a listing reads, where the caller sets no other. A page
/// of issues on GitHub may hold nothing but pull requests, which are left
/// out, so the items alone do not bound the pages.
pub const MOST_PAGES: usize = 100;

/// The most bytes of an answer read, where the caller sets no other. A page
/// of a hundred pull requests runs to a megabyte or two.
pub const MOST_ANSWER_BYTES: usize = 8 << 20;

// A forge whose API is asked: GitHub, a GitHub Enterprise Server or a
// GHE.com tenant; GitLab.com or a self-managed GitLab; Forgejo, such as
// Codeberg, or Gitea, whose API is the same for what is asked here. It is
// `lunarlight_forges`'s, the one value every component names a forge
// by, so a forge read for a CODEOWNERS file is the forge asked here.
pub use lunarlight_forges::Forge;
pub(crate) use lunarlight_gitconfig::Forge;

/// The API of `forge`'s public instance.
#[must_use]
pub const fn public_api(forge: Forge) -> &'static str {
    match forge {
        Forge::GitHub => GITHUB_API,
        Forge::GitLab => GITLAB_API,
        Forge::Forgejo => CODEBERG_API,
    }
}

/// Whether `forge` is GitHub, where what is asked is GitHub's alone: a
/// sealed secret, an app, an Actions setting.
///
/// # Errors
///
/// [`Kind::Unsupported`] where it is not.
pub(crate) fn github_alone(forge: Forge) -> Result<(), Error> {
    if forge == Forge::GitHub {
        Ok(())
    } else {
        Err(Error::new(Kind::Unsupported))
    }
}

/// How many items a page of `forge`'s asks for where the caller sets no
/// other.
#[must_use]
pub const fn page_of(forge: Forge) -> usize {
    match forge {
        Forge::GitHub | Forge::GitLab => MOST_PAGE,
        Forge::Forgejo => FORGEJO_PAGE,
    }
}

/// The query parameter that sizes a page of `forge`'s.
pub(crate) const fn sized(forge: Forge) -> &'static str {
    match forge {
        Forge::GitHub | Forge::GitLab => "per_page",
        Forge::Forgejo => "limit",
    }
}

/// The token a request carries.
///
/// Each holds a [`Secret`], so its `Debug` shows none. [`Api::token`]
/// checks it as `http`'s [`Credential`] checks one, so that the header it
/// is written into carries it as it is.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub enum Token {
    /// A personal, project, OAuth or app installation access token: sent as
    /// a bearer token to GitHub and GitLab, and as `token` to Forgejo, as
    /// each documents.
    Access(Secret<String>),
    /// A CI job's own token, such as `GITHUB_TOKEN` or GitLab's
    /// `CI_JOB_TOKEN`: sent as GitLab's `JOB-TOKEN` header there, which is
    /// how GitLab takes one, and as an access token elsewhere. A job token
    /// reaches only what the forge lets jobs reach.
    Job(Secret<String>),
}

/// How much of what a forge answers is read, and where a listing stops.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    page: Option<usize>,
    items: usize,
    pages: usize,
    answer: usize,
    outside: bool,
}

/// Each forge's own page, [`MOST_ITEMS`], [`MOST_PAGES`] and
/// [`MOST_ANSWER_BYTES`].
impl Default for Limits {
    fn default() -> Self {
        Self::new()
    }
}

impl Limits {
    /// The reader's own limits: a page of each forge's own size,
    /// [`MOST_ITEMS`] of a listing over at most [`MOST_PAGES`] of its pages,
    /// and [`MOST_ANSWER_BYTES`] of an answer.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            page: None,
            items: MOST_ITEMS,
            pages: MOST_PAGES,
            answer: MOST_ANSWER_BYTES,
            outside: false,
        }
    }

    /// The same limits, asking for `items` on each page of a listing: at
    /// least one, and at most [`MOST_PAGE`].
    #[must_use]
    pub fn page(self, items: usize) -> Self {
        Self {
            page: Some(items.clamp(1, MOST_PAGE)),
            ..self
        }
    }

    /// The same limits, reading at most `items` of a listing, and at least
    /// one.
    #[must_use]
    pub fn items(self, items: usize) -> Self {
        Self {
            items: items.max(1),
            ..self
        }
    }

    /// The same limits, reading at most `pages` of a listing, and at least
    /// one.
    #[must_use]
    pub fn pages(self, pages: usize) -> Self {
        Self {
            pages: pages.max(1),
            ..self
        }
    }

    /// The same limits, reading at most `bytes` of an answer.
    #[must_use]
    pub const fn answer(self, bytes: usize) -> Self {
        Self {
            answer: bytes,
            ..self
        }
    }

    /// The same limits, a listing ending at a page whose next page is
    /// outside the API, as one that is not whole, in place of refusing it
    /// as [`Kind::Elsewhere`]: for a caller that reads what a forge lists
    /// below its API and takes a listing cut there for one cut at its
    /// limits. Nothing is asked of that page, as the token would go with
    /// it. A `Link` that cannot be read is refused all the same, as
    /// [`Kind::BadLink`]: it says nothing of where the next page is.
    #[must_use]
    pub const fn stop_outside(self) -> Self {
        Self {
            outside: true,
            ..self
        }
    }

    /// Whether a listing ends at a next page outside the API, as
    /// [`stop_outside`](Self::stop_outside) says, rather than refusing it.
    #[must_use]
    pub const fn stops_outside(self) -> bool {
        self.outside
    }

    /// How many items a page of `forge`'s asks for.
    #[must_use]
    pub fn page_on(&self, forge: Forge) -> usize {
        self.page.unwrap_or(page_of(forge))
    }

    /// The most items a page of a listing asks for, where it is set; each
    /// forge's own number otherwise, which [`page_on`](Self::page_on)
    /// answers.
    #[must_use]
    pub const fn most_page(self) -> Option<usize> {
        self.page
    }

    /// The most items of a listing read.
    #[must_use]
    pub const fn most_items(self) -> usize {
        self.items
    }

    /// The most pages of a listing read.
    #[must_use]
    pub const fn most_pages(self) -> usize {
        self.pages
    }

    /// The most bytes of an answer read.
    #[must_use]
    pub const fn most_answer(self) -> usize {
        self.answer
    }
}

/// A forge's API: which forge, where it answers, the token its requests
/// carry, who they say asks, and what of each answer is read.
///
/// Its `Debug` shows no token.
#[derive(Debug, Clone)]
pub struct Api {
    forge: Forge,
    base: String,
    access: Option<Access>,
    agent: String,
    limits: Limits,
    graphql: Option<String>,
}

impl Api {
    /// GitHub's own API.
    #[must_use]
    pub fn github() -> Self {
        Self::public(Forge::GitHub)
    }

    /// GitLab.com's API.
    #[must_use]
    pub fn gitlab() -> Self {
        Self::public(Forge::GitLab)
    }

    /// Codeberg's API.
    #[must_use]
    pub fn codeberg() -> Self {
        Self::public(Forge::Forgejo)
    }

    fn public(forge: Forge) -> Self {
        Self {
            forge,
            base: public_api(forge).to_owned(),
            access: None,
            agent: AGENT.to_owned(),
            limits: Limits::new(),
            graphql: None,
        }
    }

    /// The API of `forge` at `base`: a GitHub Enterprise Server's
    /// `https://ghe.example/api/v3`, a self-managed GitLab's
    /// `https://git.example/api/v4`, a Forgejo's
    /// `https://git.example/api/v1`.
    ///
    /// The base is kept as written, but for a `/` at its end, so a request
    /// goes to the host as the caller spelled it.
    ///
    /// # Errors
    ///
    /// [`Kind::BadUrl`] where `base` is not an `https` URL of a host, or has
    /// a login, a query or a fragment, as `http`'s [`Base`] reads one: a
    /// token goes with every request, and over plain HTTP anyone between
    /// would read it.
    pub fn at(forge: Forge, base: &str) -> Result<Self, Error> {
        Self::reached(forge, base, Plain::Refused)
    }

    /// The API of `forge` at `base`, which may be plain `http` to any host:
    /// for a forge reached over a network the caller trusts that serves no
    /// TLS, such as one a test starts or one on a private network beside
    /// it. Its token crosses that network as it was given, to be read by
    /// whoever is on the way.
    ///
    /// # Errors
    ///
    /// As [`at`](Self::at) refuses, but for plain `http`.
    pub fn at_allowing_http(forge: Forge, base: &str) -> Result<Self, Error> {
        Self::reached(forge, base, Plain::Allowed)
    }

    fn reached(forge: Forge, base: &str, plain: Plain) -> Result<Self, Error> {
        let base = Base::new(base, plain).map_err(|_| Error::new(Kind::BadUrl))?;
        Ok(Self {
            base: base.as_str().trim_end_matches('/').to_owned(),
            ..Self::public(forge)
        })
    }

    /// The same API, each request carrying `token`.
    ///
    /// # Errors
    ///
    /// [`Kind::BadToken`] where `token` is empty, or holds a byte that is
    /// not printable ASCII or a space, or a space at an end: its header
    /// would not carry it as it is, and a line end in it would end the
    /// header and write another.
    pub fn token(mut self, token: Token) -> Result<Self, Error> {
        self.access = Some(Access::of(token)?);
        Ok(self)
    }

    /// The same API, each request saying it is sent by `agent`, in place of
    /// [`AGENT`].
    #[must_use]
    pub fn identified(mut self, agent: &str) -> Self {
        agent.clone_into(&mut self.agent);
        self
    }

    /// The same API, read within `limits`.
    #[must_use]
    pub const fn limits(mut self, limits: Limits) -> Self {
        self.limits = limits;
        self
    }

    /// The forge.
    #[must_use]
    pub const fn forge(&self) -> Forge {
        self.forge
    }

    /// Where it answers, with no `/` at the end: every request goes below
    /// it.
    #[must_use]
    pub fn base(&self) -> &str {
        &self.base
    }

    /// The same API, its GraphQL API at `endpoint` rather than beside its
    /// REST API, where its operator put it elsewhere: every query, the
    /// crate's own and a caller's, is asked there, with the same token.
    ///
    /// # Errors
    ///
    /// [`Kind::BadUrl`] where `endpoint` is no URL a request is sent to, or
    /// is at another origin than the API's, where its token would go to
    /// another server than the one it was given for.
    pub fn graphql_at(self, endpoint: &str) -> Result<Self, Error> {
        let refused = |_| Error::new(Kind::BadUrl);
        let at = Base::endpoint(endpoint, Plain::Allowed).map_err(refused)?;
        let base = Base::new(&self.base, Plain::Allowed).map_err(refused)?;
        if at.origin() != base.origin() {
            return Err(Error::at(Kind::BadUrl, Some(at.origin())));
        }
        Ok(Self {
            graphql: Some(at.as_str().to_owned()),
            ..self
        })
    }

    /// Where its GraphQL API is, where [`graphql_at`](Self::graphql_at) put
    /// it elsewhere than beside its REST API.
    pub(crate) fn graphql_endpoint(&self) -> Option<&str> {
        self.graphql.as_deref()
    }

    /// The limits it is read within.
    #[must_use]
    pub const fn read_within(&self) -> &Limits {
        &self.limits
    }

    /// A request with `method` to `path` below the API, with the headers the
    /// forge reads and the token, for an endpoint this crate has no flow
    /// for. `path` is written as the forge's documentation writes one,
    /// `/repos/acme/app/actions/caches?per_page=100`, each name in it
    /// escaped by the caller, as [`encode_segment`](lunarlight_http::encode_segment)
    /// escapes one. A body, with its `Content-Type`, is the caller's to add.
    ///
    /// The token goes wherever the request does, so a path is taken only
    /// where every client sends it below the API's own base: it begins with
    /// one `/`, holds no empty name and no `.` or `..` name, a dot or a `/`
    /// escaped or not, as a server may read an escaped one as it is, and is
    /// printable ASCII with no `\` and no `#`. No URL, no other host and no
    /// login can be written so. The URL is shown where the request is, so a
    /// secret does not go in it.
    ///
    /// ```
    /// use lunarlight_forge::Api;
    /// use lunarlight_http::Method;
    ///
    /// let api = Api::github();
    /// let request = api.asking(Method::Get, "/rate_limit")?;
    /// assert_eq!(request.url.expose().as_str(), "https://api.github.com/rate_limit");
    /// assert!(api.asking(Method::Get, "https://evil.example/").is_err());
    /// assert!(api.asking(Method::Get, "//evil.example/").is_err());
    /// # Ok::<(), lunarlight_forge::Error>(())
    /// ```
    ///
    /// # Errors
    ///
    /// [`Kind::BadPath`] where `path` is not such a path.
    pub fn asking(&self, method: Method, path: &str) -> Result<Request, Error> {
        let url = format!("{}{path}", self.base);
        let below = Base::new(&self.base, Plain::Allowed).is_ok_and(|base| base.holds(&url));
        if !below || !stays_below(path) {
            return Err(Error::new(Kind::BadPath));
        }
        Ok(self.request(method, url))
    }

    /// Whether the token its requests carry is a CI job's.
    pub(crate) const fn job_token(&self) -> bool {
        matches!(&self.access, Some(Access { job: true, .. }))
    }

    /// A request to `url`, with the headers the forge reads and the token.
    /// A URL the forge led to is held as it was given, its signed query a
    /// secret; one written here is plain.
    pub(crate) fn request(&self, method: Method, url: impl Into<SecretText>) -> Request {
        let request = Request::new(method, url.into()).at_most(self.limits.answer);
        let request = match self.forge {
            Forge::GitHub => request
                .accepting(GITHUB_MEDIA)
                .header("X-GitHub-Api-Version", SecretText::plain(GITHUB_VERSION)),
            Forge::GitLab | Forge::Forgejo => request.accepting(media::JSON),
        };
        let request = request.identified(&self.agent);
        match (&self.access, self.forge) {
            (None, _) => request,
            (
                Some(Access {
                    job: true,
                    credential,
                }),
                Forge::GitLab,
            ) => request.header("JOB-TOKEN", credential.value()),
            (Some(Access { credential, .. }), Forge::Forgejo) => {
                request.header("Authorization", credential.under("token"))
            }
            (Some(Access { credential, .. }), _) => request.bearer(credential),
        }
    }
}

/// The token an API's requests carry, checked when it was given: whether
/// it is a job's, which GitLab takes in a header of its own, and the token.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Access {
    job: bool,
    credential: Credential,
}

impl Access {
    /// `token`, checked as `http`'s [`Credential`] checks one.
    ///
    /// # Errors
    ///
    /// [`Kind::BadToken`] as [`Api::token`] says.
    pub(crate) fn of(token: Token) -> Result<Self, Error> {
        let (job, secret) = match token {
            Token::Access(secret) => (false, secret),
            Token::Job(secret) => (true, secret),
        };
        let credential = Credential::new(secret).map_err(|_| Error::new(Kind::BadToken))?;
        Ok(Self { job, credential })
    }

    /// `request` carrying the token as `forge` takes one, in place of any
    /// it carried in the same header.
    pub(crate) fn written(&self, forge: Forge, request: Request) -> Request {
        let credential = &self.credential;
        match (self.job, forge) {
            (true, Forge::GitLab) => request.replacing("JOB-TOKEN", credential.value()),
            (_, Forge::Forgejo) => request.replacing("Authorization", credential.under("token")),
            _ => request.replacing("Authorization", credential.under("Bearer")),
        }
    }
}

/// Whether `path`, one a client sends below the base it is written after, is
/// read there by the server too: its bytes are printable ASCII to its end,
/// with no `\` a reader takes for a `/` and no `#` a client cuts it at; none
/// of its names is empty, so that nothing reads its beginning as a host; and
/// none is a dot segment once its escaped `/`, `\` and `.` are read as they
/// are, as a server that reads them so before it walks the path does. An
/// escaped `/` stands otherwise, since GitLab names a project so.
fn stays_below(path: &str) -> bool {
    let named = path.split('?').next().unwrap_or_default();
    let read = named
        .to_ascii_lowercase()
        .replace("%2e", ".")
        .replace("%2f", "/")
        .replace("%5c", "/");
    path.bytes()
        .all(|byte| byte.is_ascii_graphic() && !matches!(byte, b'\\' | b'#'))
        && !named.contains("//")
        && !read.split('/').any(|name| matches!(name, "." | ".."))
}

#[cfg(test)]
mod tests {
    use lunarlight_testkit::exchange::headers;

    use super::*;

    #[test]
    fn each_forge_is_named_and_reached_at_its_public_instance() {
        for (forge, name, api, page, parameter) in [
            (Forge::GitHub, "github", GITHUB_API, 100, "per_page"),
            (Forge::GitLab, "gitlab", GITLAB_API, 100, "per_page"),
            (Forge::Forgejo, "forgejo", CODEBERG_API, 50, "limit"),
        ] {
            assert_eq!(forge.name(), name);
            assert_eq!(Forge::named(name), Some(forge));
            assert_eq!(public_api(forge), api);
            assert_eq!(page_of(forge), page);
            assert_eq!(sized(forge), parameter);
        }
        assert_eq!(Forge::named("gitea"), None);
        assert_eq!(Api::github().base(), GITHUB_API);
        assert_eq!(Api::gitlab().forge(), Forge::GitLab);
        assert_eq!(Api::codeberg().base(), CODEBERG_API);
    }

    #[test]
    fn a_base_is_where_a_token_may_be_sent() {
        for (given, base) in [
            ("https://ghe.example/api/v3/", "https://ghe.example/api/v3"),
            (
                "https://Git.Example:443/api/v4",
                "https://Git.Example:443/api/v4",
            ),
            ("https://git.example", "https://git.example"),
        ] {
            assert_eq!(Api::at(Forge::Forgejo, given).unwrap().base(), base);
            let plain = Api::at_allowing_http(Forge::Forgejo, given).unwrap();
            assert_eq!(plain.base(), base);
        }
        for (given, base) in [
            (
                "http://localhost:3000/api/v1",
                "http://localhost:3000/api/v1",
            ),
            ("http://127.0.0.1/api/v1", "http://127.0.0.1/api/v1"),
            ("http://[::1]:8080/", "http://[::1]:8080"),
            ("http://git.example/api/v4", "http://git.example/api/v4"),
        ] {
            let refused = Api::at(Forge::GitLab, given).map(|_| ());
            assert_eq!(refused.map_err(|e| e.reason()), Err(Kind::BadUrl));
            let plain = Api::at_allowing_http(Forge::GitLab, given).unwrap();
            assert_eq!(plain.base(), base);
        }
        for refused in [
            "HTTPS://git.example/api/v4",
            "ftp://git.example",
            "https://user@git.example",
            "https://:pass@git.example",
            "https://git.example/api?x",
            "https://git.example/api#x",
            "mailto:a@git.example",
            "not a url",
        ] {
            for at in [Api::at, Api::at_allowing_http] {
                assert_eq!(
                    at(Forge::GitLab, refused)
                        .map(|_| ())
                        .map_err(|e| e.reason()),
                    Err(Kind::BadUrl),
                    "{refused}"
                );
            }
        }
    }

    #[test]
    fn limits_stay_within_what_a_forge_lists() {
        let limits = Limits::default();
        assert_eq!(limits, Limits::new());
        assert_eq!(limits.most_page(), None);
        assert_eq!(limits.page(30).most_page(), Some(30));
        assert_eq!(limits.page_on(Forge::GitHub), 100);
        assert_eq!(limits.page_on(Forge::Forgejo), 50);
        assert_eq!(limits.most_items(), MOST_ITEMS);
        assert_eq!(limits.most_pages(), MOST_PAGES);
        assert_eq!(limits.most_answer(), MOST_ANSWER_BYTES);
        let set = limits.page(500).items(0).pages(0).answer(9);
        assert_eq!(set.page_on(Forge::Forgejo), MOST_PAGE);
        assert_eq!(set.most_items(), 1);
        assert_eq!(set.most_pages(), 1);
        assert_eq!(set.most_answer(), 9);
        assert!(!limits.stops_outside());
        let stopping = set.stop_outside();
        assert!(stopping.stops_outside());
        assert_eq!(stopping.most_answer(), 9);
        assert_eq!(stopping.page(2).most_page(), Some(2));
        assert_eq!(limits.page(0).page_on(Forge::GitLab), 1);
        let api = Api::github().limits(set);
        assert_eq!(api.read_within(), &set);
    }

    #[test]
    fn a_token_a_header_cannot_carry_as_it_is_is_refused_when_it_is_given() {
        for given in [
            "",
            "t0ken\n",
            "t0ken\r\nX-Other: 1",
            " t0ken",
            "t0ken ",
            "t\u{f6}ken",
        ] {
            for token in [
                Token::Access(Secret::new(given.to_owned())),
                Token::Job(Secret::new(given.to_owned())),
            ] {
                let refused = Api::gitlab().token(token).map(|_| ());
                assert_eq!(
                    refused.map_err(|e| e.reason()),
                    Err(Kind::BadToken),
                    "{given:?}"
                );
            }
        }
        assert!(
            Api::github()
                .token(Token::Access(Secret::new("a t0ken".to_owned())))
                .is_ok()
        );
    }

    #[test]
    fn each_forge_is_sent_its_headers_and_the_token_as_it_takes_one() {
        let token = || Secret::new("t0ken".to_owned());
        let github = Api::github().token(Token::Access(token())).unwrap();
        let request = github.request(Method::Get, format!("{GITHUB_API}/x"));
        assert_eq!(
            headers(&request.headers),
            [
                "Accept: application/vnd.github+json",
                "X-GitHub-Api-Version: 2022-11-28",
                "User-Agent: lunarlight-forge",
                "Authorization: Bearer t0ken",
            ]
        );
        assert_eq!(request.most, Some(MOST_ANSWER_BYTES));
        let job = Api::github().token(Token::Job(token())).unwrap();
        assert!(
            headers(&job.request(Method::Get, "u").headers)
                .contains(&"Authorization: Bearer t0ken".to_owned())
        );

        let gitlab = Api::gitlab()
            .identified("bot/1")
            .token(Token::Access(token()))
            .unwrap();
        assert_eq!(
            headers(&gitlab.request(Method::Get, "u").headers),
            [
                "Accept: application/json",
                "User-Agent: bot/1",
                "Authorization: Bearer t0ken"
            ]
        );
        let job = Api::gitlab().token(Token::Job(token())).unwrap();
        assert_eq!(
            headers(&job.request(Method::Get, "u").headers)
                .last()
                .map(String::as_str),
            Some("JOB-TOKEN: t0ken")
        );
        for token in [Token::Access(token()), Token::Job(token())] {
            let forgejo = Api::codeberg().token(token).unwrap();
            assert_eq!(
                headers(&forgejo.request(Method::Get, "u").headers)
                    .last()
                    .map(String::as_str),
                Some("Authorization: token t0ken")
            );
            assert!(!format!("{forgejo:?}").contains("t0ken"));
        }
        assert_eq!(
            headers(&Api::codeberg().request(Method::Get, "u").headers).len(),
            2
        );
    }

    #[test]
    fn a_path_is_asked_below_the_api_with_its_token() {
        let api = Api::at(Forge::GitLab, "https://git.example/api/v4/")
            .unwrap()
            .token(Token::Access(Secret::new("t0ken".to_owned())))
            .unwrap();
        for path in [
            "/",
            "/version",
            "/projects/acme%2Fapp/jobs?per_page=100&scope[]=failed&at=a//b/../c",
            "/projects/1/repository/files/a..b%2F.c%2F...",
            "/user@host:80/a",
            "/groups/a/",
        ] {
            let request = api.asking(Method::Get, path).unwrap();
            assert_eq!(
                request.url.expose().as_str(),
                format!("https://git.example/api/v4{path}")
            );
            assert!(headers(&request.headers).contains(&"Authorization: Bearer t0ken".to_owned()));
            assert!(!format!("{request:?}").contains("t0ken"));
        }
        let made = api.asking(Method::Delete, "/projects/1").unwrap();
        assert_eq!(made.method, Method::Delete);
    }

    #[test]
    fn a_path_that_leads_the_token_elsewhere_is_refused() {
        // A base of no path of its own is the one a host could be written on to.
        for api in [
            Api::github(),
            Api::at(Forge::GitHub, "https://ghe.example/api/v3").unwrap(),
        ] {
            for path in [
                "",
                "rate_limit",
                "?a=b",
                "https://evil.example/",
                "//evil.example/",
                "/a//b",
                "/\\evil.example/",
                "\\evil.example/",
                "@evil.example/",
                ":t0ken@evil.example/",
                ".evil.example/",
                ":8443/a",
                "/..",
                "/../v4/user",
                "/a/./b",
                "/a/%2e%2E/b",
                "/a/.%2e",
                "/a%2f..%2Fb",
                "/a%5C..%5cb",
                "/a%2f%2e",
                "/a#b",
                "/a?b#c",
                "/a?b\\c",
                "/a b",
                "/a?b c",
                "/a\r\nHost: evil.example",
                "/a?b\n",
                "/a\tb",
                "/a\u{0}",
                "/a?\u{7f}",
                "/\u{e9}",
                "/a?\u{e9}",
            ] {
                let refused = api.asking(Method::Get, path).unwrap_err();
                assert_eq!(refused.reason(), Kind::BadPath, "{path:?}");
            }
        }
    }
}
