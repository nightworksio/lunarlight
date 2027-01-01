//! What a step's or a job's `uses:` names, read by the grammar the runner
//! reads it with.
//!
//! GitHub's runner reads `owner/repository[/path]@ref`, `./path` and
//! `docker://image`
//! (<https://docs.github.com/en/actions/reference/workflows-and-actions/workflow-syntax#jobsjob_idstepsuses>).
//! Forgejo's reads those and an action by its whole URL,
//! `https://host/owner/repository[/path]@ref`, which it recommends over a
//! name it resolves against the instance's own default
//! (<https://forgejo.org/docs/latest/user/actions/reference/#jobsjob_idstepsuses>):
//! its runner takes what follows `http://` or `https://` up to the first
//! `/` as the host, and reads the rest as a name.

use lunarlight_bytes::is_lower_hex;

use crate::messages;

/// The schemes Forgejo's runner reads an action's whole URL by.
const SCHEMES: [&str; 2] = ["https://", "http://"];

/// How many hexadecimal digits name a commit in full: in a repository
/// of SHA-1, and in one of SHA-256.
const COMMIT_DIGITS: [usize; 2] = [40, 64];

/// How many hexadecimal digits a `sha256:` digest has.
const DIGEST_DIGITS: usize = 64;

/// What `uses:` names: an action or a reusable workflow in a repository,
/// one in the workflow's own repository, or a container image.
///
/// ```
/// use lunarlight_ci::workflow::Uses;
///
/// let pinned = Uses::read("actions/checkout@8e5e7e5ab8b370d6c329ec480221332ada57f0ab")?;
/// assert!(pinned.pinned());
/// let tagged = Uses::read("github/codeql-action/init@v3")?;
/// assert!(!tagged.pinned());
/// let Uses::Action(action) = tagged else { unreachable!() };
/// assert_eq!((action.owner(), action.repository()), ("github", "codeql-action"));
/// assert_eq!((action.path(), action.reference()), (Some("init"), "v3"));
/// # Ok::<(), lunarlight_ci::workflow::UsesError>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Uses {
    /// `owner/repository[/path]@ref`: an action, or at a job a reusable
    /// workflow, in a repository at a ref; on Forgejo also by its whole
    /// URL, `https://host/owner/repository[/path]@ref`.
    Action(Action),
    /// `./path`: one in the repository the workflow runs from, at the
    /// commit it runs at.
    Local(Local),
    /// `docker://image`: a container image, by its tag or its digest.
    Docker(Docker),
}

impl Uses {
    /// What `text` names, as a runner reads it.
    ///
    /// A runner reads `uses:` before any expression is evaluated, so an
    /// expression in it is refused, as it is by the runner. A name is read
    /// strictly: every part between its `/`s is there, and its ref follows
    /// its one `@`. A name after `https://` or `http://` and a host is an
    /// action by its whole URL, as Forgejo reads one; GitHub's runner
    /// refuses it, and a check that holds a workflow to GitHub's grammar
    /// asks [`Action::host`]. A host that holds an `@`, which would carry a
    /// user and a password, is refused.
    ///
    /// # Errors
    ///
    /// [`UsesKind::Empty`] where `text` is empty; [`UsesKind::Expression`]
    /// where it holds `${{`; [`UsesKind::NoReference`] where a repository's
    /// action names no ref after an `@`; and [`UsesKind::Malformed`] where
    /// it holds white space or a control character, or is none of the
    /// forms.
    pub fn read(text: &str) -> Result<Self, UsesError> {
        let refused = |kind| Err(UsesError { kind });
        if text.is_empty() {
            return refused(UsesKind::Empty);
        }
        if text.contains("${{") {
            return refused(UsesKind::Expression);
        }
        if text
            .chars()
            .any(|character| character.is_whitespace() || character.is_control())
        {
            return refused(UsesKind::Malformed);
        }
        if let Some(image) = text.strip_prefix("docker://") {
            if image.is_empty() {
                return refused(UsesKind::Malformed);
            }
            return Ok(Self::Docker(Docker {
                image: image.to_owned(),
            }));
        }
        if text.starts_with("./") {
            return Ok(Self::Local(Local {
                path: text.to_owned(),
            }));
        }
        let (origin, named) = match SCHEMES
            .iter()
            .find_map(|scheme| Some((*scheme, text.strip_prefix(scheme)?)))
        {
            Some((scheme, rest)) => {
                let Some((host, rest)) = rest.split_once('/') else {
                    return refused(UsesKind::Malformed);
                };
                if host.is_empty() || host.contains(['@', '\\']) {
                    return refused(UsesKind::Malformed);
                }
                (Some((scheme, host)), rest)
            }
            None => (None, text),
        };
        let Some((named, reference)) = named.split_once('@') else {
            return refused(UsesKind::NoReference);
        };
        if reference.contains('@') {
            return refused(UsesKind::Malformed);
        }
        if reference.is_empty() {
            return refused(UsesKind::NoReference);
        }
        let mut parts = named.split('/');
        let (Some(owner), Some(repository)) = (parts.next(), parts.next()) else {
            return refused(UsesKind::Malformed);
        };
        let path: Vec<&str> = parts.collect();
        let empty = [owner, repository]
            .iter()
            .chain(&path)
            .any(|part| part.is_empty());
        if empty || named.contains('\\') {
            return refused(UsesKind::Malformed);
        }
        Ok(Self::Action(Action {
            origin: origin.map(|(scheme, host)| format!("{scheme}{host}")),
            owner: owner.to_owned(),
            repository: repository.to_owned(),
            path: (!path.is_empty()).then(|| path.join("/")),
            reference: reference.to_owned(),
        }))
    }

    /// Whether what it names cannot change under the workflow: an action
    /// at a full commit id, an image by its digest, or one of the
    /// workflow's own repository, which runs at the workflow's own commit.
    /// A tag or a branch is moved by whoever can push to it.
    #[must_use]
    pub fn pinned(&self) -> bool {
        match self {
            Self::Action(action) => action.pinned(),
            Self::Local(_) => true,
            Self::Docker(docker) => docker.digest().is_some(),
        }
    }

    /// The form's name, in `snake_case`: `action`, `local` or `docker`.
    #[must_use]
    pub const fn form(&self) -> &'static str {
        match self {
            Self::Action(_) => "action",
            Self::Local(_) => "local",
            Self::Docker(_) => "docker",
        }
    }
}

/// An action or a reusable workflow in a repository, at a ref.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Action {
    origin: Option<String>,
    owner: String,
    repository: String,
    path: Option<String>,
    reference: String,
}

impl Action {
    /// The scheme and the host it is named at, `https://code.forgejo.org`,
    /// where it is named by its whole URL; else the runner's own forge, or
    /// on Forgejo the default the instance names.
    #[must_use]
    pub fn origin(&self) -> Option<&str> {
        self.origin.as_deref()
    }

    /// The host it is named at, `code.forgejo.org`, with its port where it
    /// is written with one, where it is named by its whole URL.
    #[must_use]
    pub fn host(&self) -> Option<&str> {
        let origin = self.origin.as_deref()?;
        SCHEMES
            .iter()
            .find_map(|scheme| origin.strip_prefix(scheme))
    }

    /// The owner of the repository.
    #[must_use]
    pub fn owner(&self) -> &str {
        &self.owner
    }

    /// The repository's name.
    #[must_use]
    pub fn repository(&self) -> &str {
        &self.repository
    }

    /// The directory of the action in the repository, or the path of the
    /// reusable workflow, where it is not at the root.
    #[must_use]
    pub fn path(&self) -> Option<&str> {
        self.path.as_deref()
    }

    /// The ref: a tag, a branch or a commit id, as written.
    #[must_use]
    pub fn reference(&self) -> &str {
        &self.reference
    }

    /// Whether the ref is a commit id in full: forty hexadecimal digits in
    /// lower case, as `git` writes one, or sixty-four in a repository of
    /// SHA-256. A shorter one names whichever
    /// commit it comes to match, and a tag or a branch moves. An action
    /// by its whole URL is pinned the same way: the host is the
    /// workflow's to trust.
    #[must_use]
    pub fn pinned(&self) -> bool {
        COMMIT_DIGITS
            .iter()
            .any(|digits| lower_hex(&self.reference, *digits))
    }
}

/// An action or a reusable workflow in the workflow's own repository.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Local {
    path: String,
}

impl Local {
    /// Its path, as written, from `./`.
    #[must_use]
    pub fn path(&self) -> &str {
        &self.path
    }
}

/// A container image a step runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Docker {
    image: String,
}

impl Docker {
    /// The image, as written after `docker://`.
    #[must_use]
    pub fn image(&self) -> &str {
        &self.image
    }

    /// The digest it is named by, `sha256:` and sixty-four hexadecimal
    /// digits in lower case after its `@`, where it is named by one.
    #[must_use]
    pub fn digest(&self) -> Option<&str> {
        digest(&self.image)
    }
}

/// The digest `image` is named by, `sha256:` and its hexadecimal digits in
/// lower case after the last `@`, where it is named by one.
pub(super) fn digest(image: &str) -> Option<&str> {
    let (_, digest) = image.rsplit_once('@')?;
    let hex = digest.strip_prefix("sha256:")?;
    lower_hex(hex, DIGEST_DIGITS).then_some(digest)
}

/// Whether `text` is `digits` hexadecimal digits in lower case.
fn lower_hex(text: &str, digits: usize) -> bool {
    text.len() == digits && is_lower_hex(text)
}

/// Why a `uses:` names nothing a runner runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum UsesKind {
    /// It is empty.
    Empty,
    /// It holds an expression, which a runner does not evaluate there.
    Expression,
    /// A repository's action names no ref.
    NoReference,
    /// It holds white space or a control character, a part of its name is
    /// empty, it has more than one `@`, its URL names no host or a host
    /// with an `@`, or it is in none of the forms.
    Malformed,
}

impl UsesKind {
    /// The kind's name, in `snake_case`: what a caller logs and matches on,
    /// whatever the message is worded as, and what a vector expects.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Empty => "empty",
            Self::Expression => "expression",
            Self::NoReference => "no_reference",
            Self::Malformed => "malformed",
        }
    }
}

/// Why a `uses:` names nothing a runner runs. It holds its kind alone, and
/// nothing of the text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UsesError {
    kind: UsesKind,
}

impl UsesError {
    /// A refusal of `kind`, for the tables the twins read.
    #[cfg(test)]
    pub(crate) const fn of(kind: UsesKind) -> Self {
        Self { kind }
    }

    /// Why.
    #[must_use]
    pub const fn reason(&self) -> UsesKind {
        self.kind
    }

    /// Why, in `snake_case`, as [`UsesKind::name`] says it.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        self.kind.name()
    }
}

impl UsesError {
    const fn message(self) -> lunarlight_said::Message<'static> {
        match self.kind {
            UsesKind::Empty => messages::uses_empty(),
            UsesKind::Expression => messages::uses_expression(),
            UsesKind::NoReference => messages::uses_no_reference(),
            UsesKind::Malformed => messages::uses_malformed(),
        }
    }
}

lunarlight_said::says!(UsesError);

impl std::error::Error for UsesError {}

#[cfg(test)]
mod tests;
