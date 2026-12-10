//! Layer 2, engines: GitHub's, GitLab's and Forgejo's REST APIs as
//! requests and answers, for the issues, pull requests, commits and
//! releases of a repository, the files on its branches, and what its checks
//! came to.
//!
//! Nothing here sends a request. A [`Flow`] asks for each request it needs
//! sent and reads each answer, so the same code runs on any client, in any
//! runtime and against a recording: [`run`] sends each request through an
//! [`Http`](lunarlight_http::Http), and a caller that sends in its own way
//! answers the flow itself.
//!
//! ```
//! use lunarlight_forge::{Api, Flow, Forge, Token, Which};
//! use lunarlight_secret::Secret;
//!
//! let api = Api::at(Forge::GitLab, "https://git.example/api/v4")?
//!     .token(Token::Access(Secret::new("glpat-example".to_owned())));
//! let repository = api.repository("group/subgroup/app")?;
//! let mut issues = repository.issues(Which::Open);
//! let first = issues.start();
//! assert_eq!(
//!     first.url.expose().as_str(),
//!     "https://git.example/api/v4/projects/group%2Fsubgroup%2Fapp/issues\
//!      ?state=opened&order_by=updated_at&sort=desc&per_page=100"
//! );
//! // `lunarlight_forge::run(issues, &client).await` reads them, page by page.
//! # Ok::<(), lunarlight_forge::Error>(())
//! ```
//!
//! What is here:
//!
//! - [`Api`], a [`Forge`]'s API at its public instance or at the base a
//!   self-hosted one answers at, with the [`Token`] its requests carry,
//!   each forge's own way, and the [`Limits`] its answers are read within;
//!   and [`Repository`], one repository on it, named by its path, or on
//!   GitLab by its number.
//! - The flows a repository starts: [`List`] of [`Issue`]s, [`PullRequest`]s,
//!   [`Commit`]s and [`Release`]s, page by page, as [`Listed`]; [`Get`] of
//!   one of them; and [`Create`], which opens a [`NewIssue`] or a
//!   [`NewPull`], publishes a [`NewRelease`], or writes a [`Comment`].
//! - Files on a branch: [`ReadFile`] reads a [`File`] with the
//!   [`Revision`] a write names to replace it, and [`Committing`] writes a
//!   [`Change`] of one file or several as one commit, each file made only
//!   where none is and replaced or removed only at the revision it names,
//!   which is the compare-and-set; a [`Branch`] read, or made from a
//!   commit; and the [`Entry`]s of a tree, however deep, as a [`List`].
//! - What CI said: [`Checking`] lists a commit's [`Check`]s, GitHub's check
//!   runs and every forge's statuses, each read into one [`CheckState`];
//!   [`Requiring`] reads what a branch [`Required`] of them, GitHub's
//!   branch protection and rulesets together; and [`Keeping`] keeps a
//!   comment up to date, found by a marker it carries and the account that
//!   wrote it, and edited in place, or made where there is none.
//! - The answers, read into one shape whichever forge wrote them: an
//!   issue's or a pull request's [`State`], its [`Account`]s, a commit's
//!   [`Person`]s. A forge that has no word for something says nothing of
//!   it, and a request it has no way to take is refused before it is sent.
//!
//! A write is refused as a [`Kind::Conflict`] where the branch does not
//! hold what it expects, as each forge tells by its own statuses, and
//! nothing is written. A blob sha is the hash of a file's content, so a file written
//! back as it was carries the sha it had before: a caller that must tell
//! every write from every other writes something new into each, such as a
//! count or a random id beside its value. GitLab compares the last commit
//! that changed a file in place of its sha, and GitHub takes several files
//! only through its Git data API, which compares each at the branch's head
//! and moves the branch on from that head alone. A file's content is sent
//! as a sealed body, shown by its length alone, and no `Debug` shows it.
//!
//! A listing follows each page's `Link` to the next, as RFC 8288 writes it,
//! only below the API it was asked of, where its token may go; a link
//! anywhere else is refused as [`Kind::Elsewhere`]. A rate limit reached is
//! told from a token refused, as GitHub answers both with `403`, and says
//! when it resets. A refusal keeps what the forge said of it, with anything
//! that reads as a credential withheld, and a token is held as a secret, so
//! no `Debug` or error shows one. An error says what went wrong by its
//! [`Kind`].
//!
//! With the `problem` feature, which is off by default, an [`Error`]
//! explains itself as a `lunarlight_problem::Problem`.
//!
//! The answers are shared with any other implementation in `vectors/forge/`.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so each
// sum is checked or saturating, and says why it cannot pass its bound.
#![deny(clippy::arithmetic_side_effects)]

mod account;
mod answer;
mod api;
mod branch;
mod check;
mod comment;
mod commit;
mod error;
mod file;
mod issue;
mod keep;
mod list;
#[cfg(feature = "problem")]
mod problem;
mod pull;
mod release;
mod repository;
mod single;
mod state;
#[cfg(test)]
mod testing;
mod tree;

pub use account::Account;
pub use answer::MOST_SAID;
pub use api::{
    AGENT, Api, CODEBERG_API, FORGEJO_PAGE, Forge, GITHUB_API, GITHUB_MEDIA, GITHUB_VERSION,
    GITLAB_API, Limits, MOST_ANSWER_BYTES, MOST_ITEMS, MOST_PAGE, MOST_PAGES, Token,
};
pub use branch::Branch;
pub use check::{Check, CheckKind, CheckState, Checking, Required, Requiring};
pub use comment::Comment;
pub use commit::{Commit, Person};
pub use error::{Error, Kind};
pub use file::{
    Change, Committed, Committing, File, MOST_CHANGED, MOST_FILE_PATH, ReadFile, Revision,
};
pub use issue::{Issue, NewIssue};
pub use keep::{Keeping, Kept, On};
pub use list::{List, Listed};
pub use lunarlight_http::{Flow, Step, run};
pub use pull::{NewPull, PullRequest};
pub use release::{NewRelease, Release};
pub use repository::{MOST_GITLAB_NAMES, MOST_NAME, MOST_NUMBER, MOST_PATH, Repository};
pub use single::{Create, Get};
pub use state::{State, Which};
pub use tree::{Entry, EntryKind};
