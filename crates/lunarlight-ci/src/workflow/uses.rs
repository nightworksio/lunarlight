//! What a step's or a job's `uses:` names, read by the grammar the runner
//! reads it with.

use std::fmt;

/// How many hexadecimal digits name a commit in full.
const COMMIT_DIGITS: usize = 40;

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
    /// workflow, in a repository at a ref.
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
    /// its one `@`.
    ///
    /// # Errors
    ///
    /// [`UsesKind::Empty`] where `text` is empty; [`UsesKind::Expression`]
    /// where it holds `${{`; [`UsesKind::NoReference`] where a repository's
    /// action names no ref after an `@`; and [`UsesKind::Malformed`] where
    /// it holds white space or a control character, or is none of the
    /// three forms.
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
        let Some((named, reference)) = text.split_once('@') else {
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
    owner: String,
    repository: String,
    path: Option<String>,
    reference: String,
}

impl Action {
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
    /// lower case, as `git` writes one. A shorter one names whichever
    /// commit it comes to match, and a tag or a branch moves.
    #[must_use]
    pub fn pinned(&self) -> bool {
        lower_hex(&self.reference, COMMIT_DIGITS)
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
        let (_, digest) = self.image.rsplit_once('@')?;
        let hex = digest.strip_prefix("sha256:")?;
        lower_hex(hex, DIGEST_DIGITS).then_some(digest)
    }
}

/// Whether `text` is `digits` hexadecimal digits in lower case.
fn lower_hex(text: &str, digits: usize) -> bool {
    text.len() == digits
        && text
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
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
    /// empty, it has more than one `@`, or it is in none of the forms.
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

impl fmt::Display for UsesError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self.kind {
            UsesKind::Empty => "uses names nothing",
            UsesKind::Expression => {
                "uses holds an expression, which a runner does not evaluate there"
            }
            UsesKind::NoReference => "uses names an action with no ref after an @",
            UsesKind::Malformed => {
                "uses is not owner/repository[/path]@ref, ./path or docker://image"
            }
        })
    }
}

impl std::error::Error for UsesError {}

#[cfg(test)]
mod tests;
