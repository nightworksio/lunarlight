//! Where a remote's URL points: the host of a forge and a repository's
//! path there.

use std::fmt;

/// Where a remote is: the host of its forge and the repository's path
/// there, as a forge's API names them.
///
/// It holds nothing of the URL's user or password: a URL a checkout was
/// cloned from may carry a token, and this is what a program shows.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Remote {
    host: String,
    path: String,
}

impl Remote {
    /// Where the remote URL `url` points, in each form git takes one in:
    /// `scheme://[user@]host[:port]/path` and the shorter
    /// `[user@]host:path`, which git reads so only where no `/` comes
    /// before the `:`. `None` for a path on this machine, a `file://` URL,
    /// and a URL that names no repository: a path of fewer than two names,
    /// or with an empty one.
    #[must_use]
    pub fn read(url: &str) -> Option<Self> {
        let (authority, path) = match url.split_once("://") {
            Some((_, rest)) => rest.split_once('/')?,
            None => url
                .split_once(':')
                .filter(|(authority, _)| !authority.contains('/'))?,
        };
        let host = host(authority)?.to_ascii_lowercase();
        let path = path.trim_matches('/');
        let path = path.strip_suffix(".git").unwrap_or(path);
        if host.is_empty() || path.split('/').nth(1).is_none() || path.split('/').any(str::is_empty)
        {
            return None;
        }
        Some(Self {
            host,
            path: path.to_owned(),
        })
    }

    /// The host, in lower case, without a port: `github.com`, or `[::1]`
    /// for an address of IPv6, in its brackets.
    #[must_use]
    pub fn host(&self) -> &str {
        &self.host
    }

    /// The repository's path, without a `.git` at its end or a `/` at
    /// either: `owner/name`, `group/subgroup/name`.
    #[must_use]
    pub fn path(&self) -> &str {
        &self.path
    }
}

/// The host and the path, as a forge's web address writes them.
impl fmt::Display for Remote {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}/{}", self.host, self.path)
    }
}

/// The host `authority` names, `[user[:password]@]host[:port]`: what
/// follows its last `@`, up to a `:`, or an address of IPv6 in brackets.
fn host(authority: &str) -> Option<&str> {
    let host = authority.rsplit('@').next()?;
    match host.strip_prefix('[') {
        Some(inner) => {
            let end = inner.find(']')?;
            host.get(..end.checked_add(2)?)
        }
        None => host.split(':').next(),
    }
}

/// The directory a `.git` file names, as a linked worktree or a submodule
/// writes one in place of a directory: `gitdir: <path>`, with the line ends
/// after it left out. The config of a linked worktree is in the directory
/// that directory's `commondir` file names. `None` for a text git does not
/// read as one.
#[must_use]
pub fn git_dir(text: &str) -> Option<&str> {
    let path = text
        .strip_prefix("gitdir: ")?
        .trim_end_matches(['\n', '\r']);
    (!path.is_empty()).then_some(path)
}

#[cfg(test)]
mod tests;
