//! Layer 2, engines: GitHub's, GitLab's and Forgejo's REST APIs as
//! requests and answers, for the issues, pull requests, commits, releases,
//! tags, milestones, deployments, variables and security alerts of a
//! repository, the files on its branches, and what its checks came to; for
//! the packages and the activity of its owner; and their webhook
//! deliveries, read into one model.
//!
//! Nothing here sends a request. A [`Flow`] asks for each request it needs sent
//! and reads each answer, so the same code runs on any client, in any runtime
//! and against a recording: `lunarlight-http`'s [`run`](lunarlight_http::run)
//! sends each request through an [`Http`](lunarlight_http::Http), and a caller
//! that sends in its own way answers the flow itself.
//!
//! ```
//! use lunarlight_forge::{Api, Flow, Forge, Token, Which};
//! use lunarlight_secret::Secret;
//!
//! let api = Api::at(Forge::GitLab, "https://git.example/api/v4")?
//!     .token(Token::Access(Secret::new("glpat-example".to_owned())))?;
//! let repository = api.repository("group/subgroup/app")?;
//! let mut issues = repository.issues(Which::Open);
//! let first = issues.start();
//! assert_eq!(
//!     first.url.expose().as_str(),
//!     "https://git.example/api/v4/projects/group%2Fsubgroup%2Fapp/issues\
//!      ?state=opened&order_by=updated_at&sort=desc&per_page=100"
//! );
//! // `lunarlight_http::run(issues, &client).await` reads them, page by page.
//! # Ok::<(), lunarlight_forge::Error>(())
//! ```
//!
//! What is here:
//!
//! - [`Api`], a [`Forge`]'s API at its public instance or at the base a
//!   self-hosted one answers at, with the [`Token`] its requests carry,
//!   each forge's own way, or one a [`Renewing`] client writes on them
//!   from a [`Tokens`] source and asks for again before it ends, a
//!   [`Fixed`] one the simple case; and the [`Limits`] its answers are read within;
//!   and [`Repository`], one repository on it, named by its path, or on
//!   GitLab by its number. A [`Forge`] is `lunarlight_forges`'s, the one
//!   value every component names a forge by; [`public_api`] and
//!   [`page_of`] say where each forge's public API is and how many items a
//!   page of it asks for, [`api_at`] where an instance's API is below the
//!   path its web pages are at, which [`Api::instance`] asks, and
//!   [`container_registry_of`] the host of the container registry beside an
//!   API.
//! - The flows a repository starts: [`List`] of [`Issue`]s, [`PullRequest`]s,
//!   [`Commit`]s and [`Release`]s, page by page, as [`Listed`]; [`Get`] of
//!   one of them; and [`Create`], which opens a [`NewIssue`] or a
//!   [`NewPull`], changes a pull request by a [`PullEdit`] or closes it,
//!   publishes a [`NewRelease`], or writes a [`Comment`].
//! - A listing a service polls: [`List::read_back`] makes a [`Poll`] of
//!   any [`Pollable`] listing, of issues, pull requests, commits,
//!   releases, an owner's activity or a repository's alerts, which reads
//!   it back to where the poll that
//!   left a [`Cursor`] stopped, through `lunarlight_http`'s
//!   [`ReadBack`](lunarlight_http::ReadBack), up to the most pages the
//!   caller reads, and finds them [`Polled`]: the items made or changed
//!   since, the next cursor, and whether the read was cut, or with
//!   [`Poll::every`] each item the pages listed, [`Judged`] fresh or not,
//!   for a caller that sorts them by a record of its own. A cursor is kept
//!   by its parts, its [`Validators`], its mark and the ids it has seen.
//!   GitHub's packages and their versions, whose order it does not name, are
//!   read whole unless the caller says they are the newest first.
//! - A listing the caller stops by a rule of its own: [`List::until`]
//!   hands each page's items to the rule, which answers [`Go::On`] or
//!   [`Go::Stop`], and the [`Until`] flow finds them [`Sought`]: whole,
//!   stopped by the rule, or cut before either, at the most pages the
//!   caller reads.
//! - Files on a branch: [`ReadFile`] reads a [`File`] with the [`Revision`]
//!   a write names to replace it, and [`Committing`] writes a [`Change`] of
//!   one file or several as one commit, which names an [`Author`] and a
//!   committer where the forge takes them, each file made only where none is
//!   and replaced or removed only at the revision it names, which is the
//!   compare-and-set, from the head a caller read where it names one, and
//!   on GitHub [`CommittingGraphed`] in two requests of its GraphQL API
//!   whatever the files; [`Files`] as a caller that knows the head leaves
//!   them, no revision named and no bound on how many, some of them written
//!   by [`CommittingAt`] in one request or the whole tree replaced by
//!   [`Replacing`], the branch moved from that head alone; a [`Branch`]
//!   read, or made from a commit, or by
//!   [`Orphaning`] with no history, its first commit a change of files each
//!   made where none is, or by [`Founding`] from [`Files`], however many,
//!   in one step, which [`Ensuring`] makes only where it is not
//!   there, removed, or on GitHub moved to a commit, forced or only
//!   forward, or by [`MovingFrom`] to any commit only from the one its caller names; a set of files written by [`Writing`], which reads each, asks
//!   the caller what is [`Wanted`] of it, and commits those that change,
//!   each only where it is still as it was read, [`MOST_CHANGED`] a commit;
//!   many files read in one GraphQL query by [`ReadingTexts`], each
//!   [`FileAt`] a reference; many read at one commit by [`ReadingFiles`],
//!   each with the revision a write names, what is no file or too long
//!   to read told of its own path as a [`FileRead`]; and the [`Entry`]s of a tree, however deep, as
//!   a [`List`], or by [`Confirming`], which finds nothing only where
//!   nothing is there, for a caller that acts on an empty tree.
//! - What CI said: [`Checking`] lists a commit's [`Check`]s, GitHub's check
//!   runs and every forge's statuses, each read into one [`CheckState`];
//!   [`Requiring`] reads what a branch [`Required`] of them, GitHub's
//!   branch protection and rulesets together; and [`Keeping`] keeps a
//!   comment or a pull request up to date, found by a marker it carries
//!   and the account that wrote it, and edited in place, or made where
//!   there is none.
//! - The rest of a repository: [`Tag`]s, listed, the newest first by
//!   [`tags_newest_first`](Repository::tags_newest_first), or read one at a
//!   time by [`Tagging`], which follows an annotated tag to its [`TagTarget`], a
//!   commit or another object, and completes one a listing named;
//!   [`Milestone`]s; GitHub's and GitLab's [`Deployment`]s, and a GitHub
//!   deployment's [`DeploymentStatus`]es, each read into one
//!   [`DeploymentState`].
//! - CI [`Variable`]s, listed, read and written, kept as
//!   [`VariableOptions`] say on GitLab, a value shown by its length alone;
//!   and a run or a job started again, as an [`Acting`] that reads only
//!   whether the forge did it.
//! - A merge queue: a pull request handed to it or taken out of it by
//!   [`Queueing`], and the [`QueueEntry`]s that wait in a branch's queue,
//!   each read into one [`QueueState`].
//! - The alerts of a repository's security tools, GitHub's code scanning,
//!   Dependabot and secret scanning alerts and GitLab's vulnerabilities, as
//!   one [`List`]. Each is an [`Alert`] read into one [`AlertTool`],
//!   [`AlertState`] and [`Severity`], a secret's value never read.
//! - An [`Owner`], an organization, a GitLab group or a user, lists its
//!   [`OwnedRepository`]s, each of one [`Visibility`], its [`Package`]s,
//!   each with what the forge says of the repository it is linked to, and
//!   its [`Activity`].
//! - GraphQL where a forge answers only there: GitHub's merge queue,
//!   GitHub's and GitLab's listings of an owner's repositories and GitLab's
//!   vulnerabilities are asked through each forge's GraphQL API, with the
//!   same token, a connection a page at a time by the cursor each page ends
//!   at. A refusal a GraphQL answer lists is [`Kind::Declined`]. One that
//!   is the rate limit's, which GitHub answers with `200`, is
//!   [`Kind::RateLimited`], told by the error's type
//!   [`GRAPHQL_RATE_LIMITED`] where [`GRAPHQL_RATE_LIMITED_AT`] says.
//! - Pull requests past opening one: a [`PullRequest`] read in detail,
//!   with its node id, head repository, reviewers, milestone, merge state
//!   and auto-merge, and on GitLab its [`HeadPipeline`]; one merged by a
//!   [`Merge`] of one [`MergeMethod`], brought up to date by an [`Update`],
//!   or approved, each only at the head the caller saw, a moved head a
//!   [`Kind::Conflict`] and one that cannot be merged [`Kind::Declined`];
//!   its [`Review`]s, each of one [`ReviewState`], its [`LabelEvent`]s, its
//!   comments, GitLab's system notes kept and marked, and its
//!   [`PushRecord`]s; and an owner's open pull requests across its
//!   repositories, each [`Located`] in its repository.
//! - CI past a commit's checks: a repository's [`Run`]s, asked by a
//!   [`RunQuery`], a run's [`Job`]s, GitHub's [`CheckSuite`]s and every
//!   forge's [`CommitStatus`]es, each read into one [`CheckState`] beside
//!   the forge's own word; a commit's checks asked again by their
//!   [`CheckValidators`]; and two references [`Compared`] by the commits
//!   each holds past the other, of one [`CompareStatus`], and a pull
//!   request's [`ChangedFile`]s, each of one [`FileStatus`].
//! - What a check came to, written: [`Repository::set_status`] sets a
//!   [`NewStatus`] on a commit, of a [`StatusState`] that each forge has
//!   a word for or is refused, and reads the [`CommitStatus`] made. On
//!   GitHub, with an app's token that has the `checks: write` permission,
//!   [`Repository::create_check_run`] makes a [`NewCheckRun`] at one
//!   [`Progress`], done with a [`Conclusion`], showing a [`CheckOutput`],
//!   and [`Repository::update_check_run`] changes one by a
//!   [`CheckRunEdit`], [`Annotating`] it with each [`Annotation`] of one
//!   [`AnnotationLevel`], [`MOST_ANNOTATIONS`] to a request, an
//!   [`AnnotateError`] counting those sent before a refusal. Each is
//!   [`Reporting`] a status or a [`CheckRun`]. A text is held to what
//!   GitHub documents, [`MOST_CHECK_SUMMARY`], [`MOST_CHECK_TEXT`],
//!   [`MOST_ANNOTATION_MESSAGE`], [`MOST_ANNOTATION_TITLE`] and
//!   [`MOST_ANNOTATION_DETAILS`], and a status's to [`most_status_text`],
//!   on GitLab [`GITLAB_MOST_STATUS_TEXT`]; a longer one is
//!   [`Kind::TooLong`].
//! - A repository's contents and how it is kept: its [`Details`], who may
//!   see it, its topics, its default branch and the [`MergeMethods`] it
//!   lets, with GitLab's [`SquashOption`] and [`MergeTrains`]; the
//!   [`IssueCounts`] of a GitLab milestone; the issues in a milestone or
//!   across a GitLab group; an organization's or a group's alerts; a GitLab
//!   project's container [`Image`]s and their [`ImageTag`]s; one directory
//!   with each blob's size; the last commit of a reference that changed a
//!   path, whose time is when the path last changed; and a file at any
//!   reference with its `ETag`, or as its [`Raw`] bytes alone.
//! - Administration: an app's installations and an app by its slug, an
//!   [`AppInfo`]; a GitLab namespace's [`NamespaceKind`] and a [`Group`] by
//!   its path; an account's
//!   access as one [`AccessLevel`] of a [`Permission`]; a GitLab token's
//!   account and scopes in its [`TokenInfo`], each [`GranularScope`] with
//!   what it reaches; GitHub's [`WorkflowPermissions`] and
//!   [`ActionsPermissions`]; an owner's [`Team`]s and their members by
//!   [`Membership`], and its repositories in a [`RepositoryOrder`] and
//!   their [`RepositoryProperties`]; [`Hook`]s, their address and secret
//!   held as secrets, and GitLab's [`Integration`]s; and CI secrets, an
//!   [`ActionsSecret`] read by its name, GitHub's [`SecretKey`] a value is
//!   sealed to, and one written, its value sent in a sealed body.
//! - Who signed in: [`Api::identity`] reads whose account a user's token
//!   is, a flow that is [`Identifying`] an [`Identity`]: the account's
//!   number, which is the subject of a sign-in that named none, its login,
//!   the name it shows, and its primary address where the forge marks it
//!   verified. GitHub's and Forgejo's is the one both `primary` and
//!   `verified` among the addresses they list, GitLab's the account's
//!   where `confirmed_at` says when it was confirmed, and an account
//!   without one has no address: none stands in for it.
//!   [`identity_scopes`] names the scopes each forge's token needs,
//!   [`GITHUB_IDENTITY_SCOPES`], [`GITLAB_IDENTITY_SCOPES`] and
//!   [`FORGEJO_IDENTITY_SCOPES`]. A login longer than [`MOST_LOGIN`], a
//!   name than [`MOST_DISPLAY_NAME`], an address than [`MOST_EMAIL`] or a
//!   list of more addresses than [`MOST_EMAILS`] is [`Kind::TooLong`].
//!   [`Api::login`] reads the account alone in one request, a flow that is
//!   [`ReadingLogin`] a [`Login`]: its number, its login and its name, and
//!   on GitLab with a job token the account whose job it is; on GitHub an
//!   app installation's token is asked of the GraphQL API in a second.
//!   [`Api::account`] and [`Api::account_by_id`] read any other account so, a
//!   flow that is [`ReadingAccount`], by its login or its number.
//! - What a token may do: [`Api::token_scopes`], a flow that is
//!   [`ReadingScopes`], reads its [`TokenScopes`], and
//!   [`TokenScopes::of_github`] those any answer of GitHub's names in a
//!   header. A token of no scopes is told from one whose forge tells none,
//!   as a GitHub App's.
//! - A pull request's commits: [`Repository::pull_commits`] lists them, and a
//!   list as long as GitHub's longest, [`GITHUB_MOST_PULL_COMMITS`], is never
//!   whole. Whom a commit names as its author is what its maker typed.
//! - An answer that is not the JSON it should be is refused with the member
//!   that did not read, [`Error::detail`], by the name this crate reads it by
//!   and never with what the answer holds, which may be a secret.
//! - An endpoint no flow here is for: [`Api::asking`] makes its request, with
//!   the forge's headers and the token, at a path held below the API, so that
//!   no path a caller is handed leads the token elsewhere.
//! - A caller's own GraphQL: [`Querying`] a query it writes, read as
//!   [`Answered`] with its [`RateLimit`], a connection paged by its
//!   cursor, and a [`Batch`] of several repositories' newest releases and
//!   tags in one query, each [`Watched`]; one GitHub refuses the token is
//!   [`Found`] with what it said, and the others are read.
//! - Webhook deliveries: [`Delivery`] tells which forge sent one and which
//!   [`EventKind`] it is from its headers, `X-Forgejo-Event`,
//!   `X-Gitea-Event`, `X-Gitlab-Event` and `X-GitHub-Event` read in that
//!   order, as Forgejo and Gitea send GitHub's header too and Forgejo
//!   Gitea's; GitLab's `Push Hook` and `Tag Push Hook` are both a push.
//! - A delivery's body, read within [`EventLimits`] into an [`Event`]: a [`Push`]
//!   with its reference, the commits before and after, its
//!   [`PushedCommit`]s, every path they changed, and whether the forge cut
//!   the list short, as GitHub, which lists at most [`GITHUB_PUSHED`] and
//!   says nothing of the rest, may; a [`ReleaseEvent`]; a [`PullEvent`];
//!   a [`WorkflowRun`]; or an [`IssueEvent`], GitLab's `Issue Hook` and
//!   `Confidential Issue Hook` both an issue, each action read into one
//!   [`ReleaseAction`], [`PullAction`] or [`IssueAction`] with the forge's
//!   own word kept beside it. Each names its repository as the delivery
//!   describes it, a [`RepositoryInfo`] of what the forge says of it: its id,
//!   its page, who may see it, its topics and the rest, and what the forge
//!   did not say left unsaid.
//! - What an owner's repositories came to, on GitHub and Forgejo: a
//!   [`CreateEvent`] of a branch or a tag made, a [`PackageEvent`] of a
//!   version published, a [`RepositoryEvent`] of a repository made or
//!   changed, and GitHub's [`InstallationRepositoriesEvent`] of an app's
//!   installation given repositories or losing them.
//! - What is done to a repository's code and its plans: a
//!   [`MilestoneEvent`], a [`DeploymentEvent`], an [`AlertEvent`], a
//!   [`CheckEvent`] of a check run or a commit status, a
//!   [`CheckSuiteEvent`], a [`ReviewEvent`], a [`CommentEvent`] and a
//!   [`MergeGroupEvent`], each with who did it, the forge's own word for it
//!   and the item as the API describes one.
//! - A GitHub App's installation tokens: [`App`] signs the JWT the app
//!   asserts itself with, through `lunarlight-crypto`'s
//!   [`Signer`](lunarlight_crypto::Signer), RS256 and back-dated
//!   [`APP_JWT_BACKDATED`] for clocks that drift, lasting at most
//!   [`MOST_APP_JWT`]; with it as the API's token, [`Finding`] looks the
//!   app's [`Installation`] up where it is [`Installed`], on an account or
//!   an [`Enterprise`], and
//!   [`Api::installation_token`] asks for an [`InstallationToken`],
//!   [`Narrowing`] it to some repositories and permissions, which
//!   [`InstallationToken::within`] holds GitHub's answer to; and
//!   [`Revoking`] revokes the token with itself once it is done with.
//! - The same kept for a program: [`Api::minting`] and [`Minting::through`]
//!   make the [`InstallationTokens`] a [`Renewing`] client asks for a token
//!   each time the one it holds nears its end, or GitHub refuses it. The
//!   private key, the JWT and each token are shown by nothing, and go to the
//!   API's own host alone.
//! - The answers, read into one shape whichever forge wrote them: an
//!   issue's or a pull request's [`State`], its [`Account`]s, a commit's
//!   [`Person`]s. A forge that has no word for something says nothing of
//!   it, and a request it has no way to take is refused before it is sent.
//!
//! A write is refused as a [`Kind::Conflict`] where the branch does not
//! hold what it expects, as each forge tells by its own statuses, and
//! nothing is written.
//!
//! A blob sha is the hash of a file's content, so a file written back as it
//! was carries the sha it had before. A caller that must tell every write
//! from every other writes something new into each, such as a count or a
//! random id beside its value.
//!
//! GitLab compares the last commit that changed a file in place of its sha.
//! GitHub takes several files only through its Git data API: each is compared
//! at the branch's head, and the GraphQL API moves the branch on from that
//! head alone, or the REST API as [`Committing`] says. A file's content is
//! sent as a sealed body, shown by its length alone, and no `Debug` shows it.
//!
//! A listing follows each page's `Link` to the next, as RFC 8288 writes it,
//! only below the API it was asked of, where its token may go. A link
//! anywhere else is refused as [`Kind::Elsewhere`], or ends the listing
//! there as one not whole where [`Limits::stop_outside`] asks.
//!
//! A rate limit reached is told from a token refused, as GitHub answers
//! both with `403`, and says when it resets. A refusal keeps what the forge
//! said of it, with anything that reads as a credential withheld, and a
//! token is held as a secret, so no `Debug` or error shows one. An error
//! says what went wrong by its [`Kind`].
//!
//! Whether a delivery came from its forge is `lunarlight-webhook`'s to
//! verify, and a delivery is read once it is: its headers name the forge,
//! the forge chooses the scheme (`vendors::GITHUB`, `vendors::GITLAB`, or
//! `vendors::GITLAB_TOKEN` for a hook made with the older secret token, or
//! `vendors::FORGEJO_GITEA`) and the key that `webhook::verify` checks the
//! headers and the body with, and the body is read after.
//!
//! ```
//! use lunarlight_forge::{Delivery, Event, Forge};
//! use lunarlight_http::Headers;
//!
//! let headers = Headers::received([("X-Gitlab-Event", "Tag Push Hook")]);
//! let delivery = Delivery::from_headers(&headers)?;
//! assert_eq!(delivery.forge(), Forge::GitLab);
//! // `webhook::verify(&verifier, &vendors::GITLAB, &headers, body, &keys, &clock)` first.
//! let body = br#"{"ref": "refs/tags/v1.0.0", "before": "0000000000000000000000000000000000000000",
//!     "after": "82b3d5ae55f7080f1e6022629cdb57bfae7cccc7", "total_commits_count": 0,
//!     "project": {"path_with_namespace": "group/app"}}"#;
//! let event = delivery.read(body)?;
//! assert!(matches!(&event, Event::Push(push) if push.tag() == Some("v1.0.0") && push.created()));
//! # Ok::<(), lunarlight_forge::Error>(())
//! ```
//!
//! Each family of calls is a feature, named as the TypeScript twin's
//! packages are, and every one is on by default. A caller that needs some
//! leaves the default out and names them. The core, [`Api`],
//! [`Repository`], [`Owner`] and the tokens among it, is always there.
//!
//! - `pulls`: pull requests past opening one, and the merge queue asked of.
//! - `ci`: CI past a commit's checks.
//! - `contents`: a repository's contents and how it is kept.
//! - `admin`: administration and owners.
//! - `graphql`: a caller's own GraphQL.
//! - `events`: webhook deliveries.
//!
//! With the `problem` feature, which is off by default, an [`Error`]
//! explains itself as a `lunarlight_problem::Problem`.
//!
//! The answers are shared with any other implementation in `vectors/forge/`,
//! where a token or a JWT has a seam in it, `<>`, which a runner removes
//! before it reads the case, so that a secret scanner does not read an
//! invented credential as a real one.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so each
// sum is checked or saturating, and says why it cannot pass its bound.
#![deny(clippy::arithmetic_side_effects)]

mod account;
#[cfg(feature = "admin")]
mod actions_secret;
mod activity;
#[cfg(feature = "admin")]
mod admin;
mod alert;
mod answer;
mod api;
mod app;
#[cfg(feature = "admin")]
mod apps;
#[cfg(feature = "graphql")]
mod batch;
mod branch;
mod check;
mod comment;
mod commit;
#[cfg(feature = "ci")]
mod compare;
#[cfg(feature = "contents")]
mod counts;
mod dated;
mod deployment;
mod detail;
#[cfg(feature = "contents")]
mod details;
mod error;
#[cfg(feature = "events")]
mod event;
mod file;
#[cfg(feature = "pulls")]
mod gesture;
mod graphql;
#[cfg(feature = "admin")]
mod hook;
mod hosts;
#[cfg(feature = "admin")]
mod identity;
#[cfg(feature = "contents")]
mod image;
mod info;
mod issue;
mod keep;
mod list;
#[cfg(feature = "pulls")]
mod located;
#[cfg(feature = "admin")]
mod login;
#[cfg(feature = "pulls")]
mod merging;
// Written by the generator, and laid out as it lays a file out.
#[rustfmt::skip]
mod messages;
mod milestone;
#[cfg(feature = "admin")]
mod namespace;
mod owned;
mod owner;
mod package;
#[cfg(feature = "admin")]
mod permission;
mod poll;
#[cfg(feature = "problem")]
mod problem;
mod pull;
#[cfg(feature = "graphql")]
mod query;
mod queue;
#[cfg(feature = "contents")]
mod raw;
mod release;
mod relisted;
#[cfg(feature = "ci")]
mod report;
mod repository;
#[cfg(feature = "ci")]
mod rerun;
mod review;
#[cfg(any(feature = "ci", feature = "events"))]
mod runs;
#[cfg(feature = "admin")]
mod scopes;
mod single;
mod state;
#[cfg(all(
    test,
    feature = "admin",
    feature = "ci",
    feature = "contents",
    feature = "events",
    feature = "graphql",
    feature = "pulls"
))]
mod tables;
mod tag;
#[cfg(feature = "admin")]
mod team;
#[cfg(test)]
mod testing;
mod tokens;
mod tree;
mod until;
mod variable;

pub use account::{Account, Enterprise};
#[cfg(feature = "admin")]
pub use actions_secret::{ActionsSecret, Putting, SecretKey};
pub use activity::Activity;
#[cfg(feature = "admin")]
pub use admin::{ActionsPermissions, AllowedActions, SelectedActions, WorkflowPermissions};
pub use alert::{Alert, AlertState, AlertTool, Severity};
pub use answer::MOST_SAID;
pub use api::{
    AGENT, Api, CODEBERG_API, FORGEJO_PAGE, GITHUB_API, GITHUB_MEDIA, GITHUB_VERSION, GITLAB_API,
    Limits, MOST_ANSWER_BYTES, MOST_ITEMS, MOST_PAGE, MOST_PAGES, Token, page_of, public_api,
};
pub use app::{
    APP_JWT_BACKDATED, APP_JWT_LASTS, App, Finding, Installation, InstallationToken,
    InstallationTokens, Installed, MOST_APP_JWT, MOST_TOKEN_REPOSITORIES, Minting, Narrowing,
    Reached, Revoking,
};
#[cfg(feature = "admin")]
pub use apps::AppInfo;
#[cfg(feature = "graphql")]
pub use batch::{Batch, Fields, Found, Member, Watched};
pub use branch::Branch;
pub use check::{Check, CheckKind, CheckState, Checking, MergeMethod, Required, Requiring};
#[cfg(feature = "ci")]
pub use check::{CheckValidators, Rechecked, Rechecking};
pub use comment::Comment;
pub use commit::{Commit, GITHUB_MOST_PULL_COMMITS, Person};
#[cfg(feature = "ci")]
pub use compare::{ChangedFile, CompareStatus, Compared, FileStatus, GITHUB_MOST_FILES};
#[cfg(feature = "contents")]
pub use counts::IssueCounts;
pub use dated::{Dated, Dating};
pub use deployment::{Deployment, DeploymentState, DeploymentStatus};
pub use detail::HeadPipeline;
#[cfg(feature = "contents")]
pub use details::{Details, MergeMethods, MergeTrains, SquashOption};
pub use error::{Error, Kind};
#[cfg(feature = "events")]
pub use event::{
    AlertAction, AlertEvent, CheckEvent, CheckSuiteEvent, CommentAction, CommentEvent, CommentOn,
    CreateEvent, Delivery, DeploymentEvent, Event, EventKind, EventLimits,
    GITHUB_MOST_STATUS_BRANCHES, GITHUB_PUSHED, InstallationRepositoriesEvent, IssueAction,
    IssueEvent, MOST_EVENT_BYTES, MOST_PUSHED, MergeGroupEvent, MilestoneEvent, PackageEvent,
    PullAction, PullEvent, Push, PushedCommit, ReleaseAction, ReleaseEvent, RepositoryEvent,
    ReviewAction, ReviewEvent, WorkflowRun,
};
pub use file::{
    Author, Change, Committed, Committing, File, MOST_CHANGED, MOST_FILE_PATH, MovingFrom,
    ReadFile, Revision,
};
#[cfg(feature = "graphql")]
pub use file::{
    CommittingAt, CommittingGraphed, FileAt, FileRead, Files, Founding, MOST_INLINE_TEXT,
    MOST_TEXTS, MOST_TREE_ENTRIES, MOST_TREE_TEXT, ReadingFiles, ReadingTexts, Replacing,
};
#[cfg(feature = "contents")]
pub use file::{Ensured, Ensuring, MOST_WRITTEN, Orphaning, Wanted, WriteError, Writing};
#[cfg(feature = "pulls")]
pub use gesture::{LabelEvent, PushRecord};
pub use graphql::{GRAPHQL_RATE_LIMITED, GRAPHQL_RATE_LIMITED_AT};
#[cfg(feature = "admin")]
pub use hook::{Hook, HookConfig, HookEvent, Integration, MatrixRoom, NewHook};
pub use hosts::{
    CODEBERG_HOST, GHE_COM, GITHUB_HOST, GITLAB_HOST, api_at, api_of, container_registry_of,
    forge_of, is_server,
};
#[cfg(feature = "admin")]
pub use identity::{
    FORGEJO_IDENTITY_SCOPES, GITHUB_IDENTITY_SCOPES, GITLAB_IDENTITY_SCOPES, Identifying, Identity,
    MOST_DISPLAY_NAME, MOST_EMAIL, MOST_EMAILS, MOST_LOGIN, identity_scopes,
};
#[cfg(feature = "contents")]
pub use image::{Image, ImageTag};
pub use info::RepositoryInfo;
pub use issue::{Issue, NewIssue};
pub use keep::{Keeping, Kept, On};
pub use list::{List, Listed};
#[cfg(feature = "pulls")]
pub use located::Located;
#[cfg(feature = "admin")]
pub use login::{Login, ReadingAccount, ReadingLogin};
#[cfg(feature = "pulls")]
pub use merging::{Merge, Merged, Merging, Update, Updating};
pub use milestone::Milestone;
#[cfg(feature = "admin")]
pub use namespace::{Group, NamespaceKind};
pub use owned::{OwnedRepository, RepositoryOrder, RepositoryProperties, Visibility};
pub use owner::{Owner, OwnerKind};
pub use package::Package;
#[cfg(feature = "admin")]
pub use permission::{AccessLevel, GITLAB_ACCESS_LEVELS, GranularScope, Permission, TokenInfo};
pub use poll::{Every, Judged, Poll, Pollable};
pub use pull::{NewPull, PullEdit, PullRequest};
#[cfg(feature = "graphql")]
pub use query::{
    Answered, GRAPHQL_MOST_FIRST, GRAPHQL_MOST_NODES, GRAPHQL_RATE_LIMIT_FIELD, PathPart, Querying,
    RateLimit, Unresolved, graphql_first,
};
#[cfg(feature = "pulls")]
pub use queue::Asking;
pub use queue::{QueueEntry, QueueState, Queueing};
#[cfg(feature = "contents")]
pub use raw::{Raw, RawRead, ReadRaw, RereadRaw};
pub use release::{NewRelease, Release};
pub use relisted::{Relisted, Relisting};
#[cfg(feature = "ci")]
pub use report::{
    AnnotateError, Annotating, Annotation, AnnotationLevel, CheckOutput, CheckRun, CheckRunEdit,
    Conclusion, GITLAB_MOST_STATUS_TEXT, MOST_ANNOTATION_DETAILS, MOST_ANNOTATION_MESSAGE,
    MOST_ANNOTATION_TITLE, MOST_ANNOTATIONS, MOST_CHECK_SUMMARY, MOST_CHECK_TEXT, NewCheckRun,
    NewStatus, Progress, Reporting, StatusState, most_status_text,
};
pub use repository::{MOST_GITLAB_NAMES, MOST_NAME, MOST_NUMBER, MOST_PATH, Repository};
pub use review::{Approval, Review, ReviewState};
#[cfg(any(feature = "ci", feature = "events"))]
pub use runs::{CheckSuite, CommitStatus, Job, JobQuery, Run, RunQuery};
#[cfg(feature = "admin")]
pub use scopes::{ReadingScopes, TokenScopes};
pub use single::{Acting, Create, Get};
pub use state::{State, Which};
pub use tag::{ObjectKind, Tag, TagTarget, Tagging};
#[cfg(feature = "admin")]
pub use team::{Membership, Team, Teaming};
pub use tokens::{DynTokens, Fixed, Lent, RENEWED_BEFORE, Renewing, Tokens};
#[cfg(feature = "contents")]
pub use tree::Confirming;
pub use tree::{Entry, EntryKind};
pub use until::{Go, Sought, Until};
pub use variable::{GITHUB_VARIABLES_PAGE, Making, Variable, VariableOptions};

// What this crate's own signatures name of the crates below it, handed on
// so that a caller names it without a dependency of its own.
pub use lunarlight_forges::Forge;
pub use lunarlight_http::{Cursor, Flow, Polled, Step, Validators};

/// The files of this crate's catalog, each its name and its text, for
/// `lunarlight_catalog::Catalog::read`. By it an application puts why a
/// forge was not asked, or its answer refused, into its reader's language.
pub const MESSAGES: [(&str, &str); 3] = [
    ("catalog.toml", include_str!("../messages/catalog.toml")),
    ("en.toml", include_str!("../messages/en.toml")),
    ("nl.toml", include_str!("../messages/nl.toml")),
];
