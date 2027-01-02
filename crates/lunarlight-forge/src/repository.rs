//! One repository on a forge, and the URLs below it.

use lunarlight_http::{Method, Request, encode_segment, is_segment_value, media};
#[cfg(feature = "admin")]
use lunarlight_secret::Secret;
use lunarlight_secret::SecretText;
use serde_json::Value;

use crate::api::{Api, Forge};
use crate::error::{Error, Kind};

/// The most bytes of a repository's path read. GitLab's longest, a top
/// group and twenty subgroups each of 255 bytes, would be longer, and is
/// not one anybody names.
pub const MOST_PATH: usize = 1024;

/// The most names a GitLab project's path holds: its top group, 20
/// subgroups and its own name.
pub const MOST_GITLAB_NAMES: usize = 22;

/// The most bytes of a tag, a branch or a commit read where it is named in a
/// request.
pub const MOST_NAME: usize = 1024;

/// The largest number of an issue, a pull request, a comment, a label or a
/// GitLab project that is read or asked for: 2^53 − 1, the largest whole
/// number every language holds exactly, as JavaScript's numbers hold none
/// larger. No forge numbers anything past it.
pub const MOST_NUMBER: u64 = (1 << 53) - 1;

/// One repository, as its forge's API names it: `owner/name` on GitHub and
/// Forgejo, a project's full path such as `group/subgroup/name` or its
/// number on GitLab.
///
/// Every request its flows ask for is below it, with what its [`Api`]
/// holds.
#[derive(Debug, Clone)]
pub struct Repository {
    api: Api,
    path: String,
    base: String,
}

impl Api {
    /// The repository `path` names.
    ///
    /// Each of its names is written in the URL as one segment, every byte
    /// but a letter, a digit and `-._~` escaped, so no name reaches another
    /// path of the API; GitLab's is written as one segment whole, `/`
    /// escaped too, as GitLab names a project by its path.
    ///
    /// # Errors
    ///
    /// [`Kind::BadRepository`] where `path` is longer than [`MOST_PATH`],
    /// holds a name that is empty, `.` or `..`, or holds other than two
    /// names, or on GitLab two to [`MOST_GITLAB_NAMES`].
    pub fn repository(&self, path: &str) -> Result<Repository, Error> {
        // The length is asked first, so a path of millions of slashes is
        // never cut into its names.
        if path.len() > MOST_PATH {
            return Err(Error::new(Kind::BadRepository));
        }
        let names: Vec<&str> = path.split('/').collect();
        let counted = match self.forge() {
            Forge::GitLab => (2..=MOST_GITLAB_NAMES).contains(&names.len()),
            Forge::GitHub | Forge::Forgejo => names.len() == 2,
        };
        if !counted || !names.iter().all(|name| is_segment_value(name)) {
            return Err(Error::new(Kind::BadRepository));
        }
        let base = match self.forge() {
            Forge::GitLab => format!("{}/projects/{}", self.base(), encode_segment(path)),
            Forge::GitHub | Forge::Forgejo => {
                let names: Vec<String> = names.into_iter().map(encode_segment).collect();
                format!("{}/repos/{}", self.base(), names.join("/"))
            }
        };
        Ok(Repository {
            api: self.clone(),
            path: path.to_owned(),
            base,
        })
    }

    /// The GitLab project numbered `id`, as GitLab names a project by its
    /// number as well as by its path: a number stays the same where a
    /// project is renamed or moved to another group, and is what a CI job
    /// is handed, as `CI_PROJECT_ID`. Its [`path`](Repository::path) is the
    /// number, written in decimal.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] on GitHub and Forgejo, whose repositories are
    /// asked by their owner and name, and [`Kind::BadRepository`] where `id`
    /// is larger than [`MOST_NUMBER`].
    pub fn project(&self, id: u64) -> Result<Repository, Error> {
        if self.forge() != Forge::GitLab {
            return Err(Error::new(Kind::Unsupported));
        }
        if id > MOST_NUMBER {
            return Err(Error::new(Kind::BadRepository));
        }
        let path = id.to_string();
        Ok(Repository {
            api: self.clone(),
            base: format!("{}/projects/{path}", self.base()),
            path,
        })
    }
}

impl Repository {
    /// The API it is asked through.
    #[must_use]
    pub const fn api(&self) -> &Api {
        &self.api
    }

    /// The forge it is on.
    #[must_use]
    pub const fn forge(&self) -> Forge {
        self.api.forge()
    }

    /// Its path, as it was given.
    #[must_use]
    pub fn path(&self) -> &str {
        &self.path
    }

    /// The URL of its API, below which every request of it goes.
    #[must_use]
    pub fn url(&self) -> &str {
        &self.base
    }

    /// The URL of `tail` below it.
    pub(crate) fn below(&self, tail: &str) -> String {
        format!("{}{tail}", self.base)
    }

    /// A request reading `tail` below it.
    pub(crate) fn get(&self, tail: &str) -> Request {
        self.api.request(Method::Get, self.below(tail))
    }

    /// A request sending `body` as JSON to `tail` below it with `method`.
    pub(crate) fn send(&self, method: Method, tail: &str, body: &Value) -> Request {
        self.api
            .request(method, self.below(tail))
            .header("Content-Type", SecretText::plain(media::JSON))
            .body(body.to_string())
    }

    /// A request sending `body`, which holds what a file holds, as JSON to
    /// `tail` below it with `method`: shown by its length alone where
    /// bodies are shown, since a file may hold anything, a credential
    /// among it.
    pub(crate) fn sealed(&self, method: Method, tail: &str, body: &Value) -> Request {
        self.api
            .request(method, self.below(tail))
            .header("Content-Type", SecretText::plain(media::JSON))
            .sealed_body(body.to_string())
    }

    /// A request [sealed](Self::sealed) as that one is, whose `body` holds
    /// the value of `secret`. The body is bytes, so a secret bound to hosts
    /// holds the request to them by its name and hosts, kept beside the
    /// body: a forge at another host is not sent it.
    #[cfg(feature = "admin")]
    pub(crate) fn sealed_with(
        &self,
        method: Method,
        tail: &str,
        body: &Value,
        secret: &Secret<String>,
    ) -> Request {
        let mut request = self.sealed(method, tail, body);
        request.carries = secret.carried().into_iter().collect();
        request
    }
}

/// `number`, an issue's, a pull request's or a label's, where it is one that
/// is asked for.
///
/// # Errors
///
/// [`Kind::BadName`] where it is larger than [`MOST_NUMBER`].
pub(crate) const fn numbered(number: u64) -> Result<u64, Error> {
    if number > MOST_NUMBER {
        return Err(Error::new(Kind::BadName));
    }
    Ok(number)
}

/// `name`, a tag, a branch or a commit, as one segment of a path.
///
/// # Errors
///
/// [`Kind::BadName`] where it is empty, `.` or `..`, or longer than
/// [`MOST_NAME`].
pub(crate) fn segment(name: &str) -> Result<String, Error> {
    if !is_segment_value(name) || name.len() > MOST_NAME {
        return Err(Error::new(Kind::BadName));
    }
    Ok(encode_segment(name))
}

/// `name`, a branch or a commit, as a value of a query.
///
/// # Errors
///
/// [`Kind::BadName`] where it is empty or longer than [`MOST_NAME`].
pub(crate) fn queried(name: &str) -> Result<String, Error> {
    if name.is_empty() || name.len() > MOST_NAME {
        return Err(Error::new(Kind::BadName));
    }
    Ok(lunarlight_encoding::percent::form(name.as_bytes()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_repository_is_named_below_its_api_one_segment_to_a_name() {
        let github = Api::github().repository("acme/app.rs").unwrap();
        assert_eq!(github.url(), "https://api.github.com/repos/acme/app.rs");
        assert_eq!(github.path(), "acme/app.rs");
        assert_eq!(github.forge(), Forge::GitHub);
        assert_eq!(github.api().base(), "https://api.github.com");
        let spaced = Api::codeberg().repository("a b/c%d").unwrap();
        assert_eq!(
            spaced.url(),
            "https://codeberg.org/api/v1/repos/a%20b/c%25d"
        );
        let gitlab = Api::gitlab().repository("group/sub/app").unwrap();
        assert_eq!(
            gitlab.url(),
            "https://gitlab.com/api/v4/projects/group%2Fsub%2Fapp"
        );
        assert_eq!(gitlab.below("/issues"), format!("{}/issues", gitlab.url()));
        let deepest = ["g"].repeat(MOST_GITLAB_NAMES).join("/");
        assert!(Api::gitlab().repository(&deepest).is_ok());
        let longest = format!("a/{}", "b".repeat(MOST_PATH - 2));
        assert!(Api::github().repository(&longest).is_ok());
    }

    #[test]
    fn a_gitlab_project_is_named_by_its_number_as_well() {
        let project = Api::gitlab().project(42).unwrap();
        assert_eq!(project.url(), "https://gitlab.com/api/v4/projects/42");
        assert_eq!(project.path(), "42");
        assert_eq!(project.forge(), Forge::GitLab);
        for api in [Api::github(), Api::codeberg()] {
            assert_eq!(api.project(42).unwrap_err().reason(), Kind::Unsupported);
        }
    }

    #[test]
    fn a_path_that_names_nothing_or_another_path_is_refused() {
        let deeper = ["g"].repeat(MOST_GITLAB_NAMES + 1).join("/");
        let long = format!("a/{}", "b".repeat(MOST_PATH));
        for (api, path) in [
            (Api::github(), "acme"),
            (Api::github(), "acme/app/more"),
            (Api::github(), "acme/.."),
            (Api::codeberg(), "./app"),
            (Api::codeberg(), "acme/"),
            (Api::gitlab(), "app"),
            (Api::gitlab(), "group//app"),
            (Api::gitlab(), deeper.as_str()),
            (Api::github(), long.as_str()),
        ] {
            assert_eq!(
                api.repository(path).map(|_| ()).map_err(|e| e.reason()),
                Err(Kind::BadRepository),
                "{path}"
            );
        }
    }

    #[test]
    fn a_name_in_a_path_or_a_query_is_written_as_itself() {
        assert_eq!(segment("v1.0/rc").unwrap(), "v1.0%2Frc");
        assert_eq!(queried("feature/a b&c").unwrap(), "feature%2Fa+b%26c");
        let longest = "a".repeat(MOST_NAME);
        assert_eq!(segment(&longest).unwrap(), longest);
        assert_eq!(queried(&longest).unwrap(), longest);
        let long = "a".repeat(MOST_NAME + 1);
        for refused in ["", ".", "..", long.as_str()] {
            assert_eq!(segment(refused).unwrap_err().reason(), Kind::BadName);
        }
        assert_eq!(queried("").unwrap_err().reason(), Kind::BadName);
        assert_eq!(queried(&long).unwrap_err().reason(), Kind::BadName);
        assert_eq!(queried("..").unwrap(), "..");
    }

    #[test]
    fn a_body_is_sent_as_json() {
        let repository = Api::github().repository("acme/app").unwrap();
        let request = repository.send(Method::Post, "/issues", &serde_json::json!({"title": "t"}));
        assert_eq!(request.method, Method::Post);
        assert_eq!(request.body, br#"{"title":"t"}"#);
        assert_eq!(
            request
                .headers
                .get("content-type")
                .map(|value| value.expose().to_string()),
            Some("application/json".to_owned())
        );
        assert_eq!(repository.get("").url.expose().as_str(), repository.url());
    }

    #[test]
    fn a_number_past_what_every_language_holds_is_refused() {
        use crate::issue::NewIssue;
        let most = MOST_NUMBER;
        assert_eq!(most, 9_007_199_254_740_991);
        let github = Api::github().repository("a/b").unwrap();
        let forgejo = Api::codeberg().repository("a/b").unwrap();
        assert!(github.issue(most).is_ok());
        assert!(github.pull(most).is_ok());
        assert!(github.comment_on_issue(most, "hi").is_ok());
        assert!(
            forgejo
                .open_issue(&NewIssue::new("t").label_ids([most]))
                .is_ok()
        );
        assert!(Api::gitlab().project(most).is_ok());
        let past = most + 1;
        assert_eq!(github.issue(past).unwrap_err().reason(), Kind::BadName);
        assert_eq!(github.pull(past).unwrap_err().reason(), Kind::BadName);
        let comment = github.comment_on_pull(past, "hi").unwrap_err();
        assert_eq!(comment.reason(), Kind::BadName);
        let labelled = NewIssue::new("t").label_ids([1, past]);
        assert_eq!(
            forgejo.open_issue(&labelled).unwrap_err().reason(),
            Kind::BadName
        );
        let elsewhere = github.open_issue(&labelled).unwrap_err();
        assert_eq!(elsewhere.reason(), Kind::Unsupported);
        let project = Api::gitlab().project(past).unwrap_err();
        assert_eq!(project.reason(), Kind::BadRepository);
    }
}
