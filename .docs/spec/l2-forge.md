# Lunarlight — specification, L2 engines of a forge

Part of [SPEC.md](../../SPEC.md), whose section 2.2 places every layer
and says what a component of each may use. These are the engine whose
work is the requests and answers of GitHub, GitLab and Forgejo, and the
one that reads and writes what a job of their CI is told and answers.

The other engines that speak to a service are in
[L2 engines that speak to services](l2-services.md), and the rest in
[L2 engines](l2.md).

## L2 `lunarlight-forge` (Rust + TS)

- A hook's secret and the value of an Actions secret or a masked
  variable hold the request whose sealed body they are written into to
  the hosts they are bound to.
- GitHub's, GitLab's and Forgejo's REST APIs as requests and answers, for
  the issues, pull requests, commits, releases, tags, milestones,
  deployments, CI variables and security alerts of a repository, and the
  packages and the activity of its owner. Each is
  an `http::Flow`, sent through any `Http` by `run` or answered by hand, so
  it runs in any runtime and against a recording.
- `Api` is a forge's API at its public instance or at the base a
  self-hosted one answers at, with the token its requests carry, each
  forge's own way, and the `Limits` its answers are read within. The
  forge is the `forges` crate's `Forge`, re-exported, so every component
  names a forge by the one value; `public_api(forge)` and `page_of(forge)` say
  where each forge's public API is and how many items its page asks for. A base is
  `https` unless the caller allows plain `http` with
  `Api::at_allowing_http`. A `Repository` is named by its path, and a
  GitLab project may be named by its number.
- A repository lists issues, pull requests, commits and releases page by
  page, gets one of them, opens an issue or a pull request, edits or
  closes a pull request, publishes a release and writes a comment.
  `keep_comment` keeps one comment up to date by a marker it carries, and
  takes it only where its author wrote it, the login given compared in any
  ASCII case: a marker in anyone else's comment is passed over, and a
  comment is made. `keep_pull` keeps the pull request of a branch alike,
  and makes none beside another open one of the branch: that is a
  conflict. Neither makes one where the listing stops at its limits. Forgejo labels an
  issue by id, and a GitLab release says whether it is upcoming. A forge
  that has no word for something says nothing of it, and a request it has
  no way to take is refused before it is sent.
- A repository lists its tags, GitHub's by name, GitLab's the last
  changed first and Forgejo's the newest first, and reads one, an
  annotated tag followed through each tag object to what it points at, no
  further than a listing's most pages, with its message and the date its
  outermost object was tagged. It lists and reads its milestones, a GitLab
  milestone read by its `iid` through its listing, and a due date read as
  a day, GitHub's `due_on` as its day in UTC. It lists GitHub's and
  GitLab's deployments, the newest first, and a GitHub deployment's
  statuses, each state read into one `DeploymentState` with the forge's
  word kept; Forgejo has none. It lists, reads, makes, sets and removes
  its CI variables, GitHub's and Forgejo's Actions variables and GitLab's
  project variables, a value shown by its length alone and sent as a
  sealed body; one is made and set with the `VariableOptions` GitLab keeps
  it by (masked, raw, protected), which GitHub and Forgejo refuse as
  `unsupported`, and one made where its key is there is `conflict`:
  GitHub's and Forgejo's `409`, and GitLab's `400` that says the key has
  already been taken. It starts a run again (GitHub, Forgejo), its failed jobs
  (GitHub, and GitLab's retry of a pipeline) or one job (each; a Gitea
  names a job below its run and answers this as not there), each an
  `Acting` that reads only whether the forge did it.
  `vectors/forge/request/`, `answer/`, `pages/`.
- `enqueue` hands a pull request to the merge queue of its base on the
  condition that its head is the full sha given, and `dequeue` takes it
  out: GitHub's through its GraphQL API, the pull request read first for
  the `node_id` that API names it by; GitLab's by adding the merge request
  to its merge train once its pipeline passes, and by cancelling its
  automatic merge, which a GitLab before 19.5 answers at
  `cancel_merge_when_pipeline_succeeds`, asked where `cancel_auto_merge`
  is answered `404` or `405`. Forgejo has no queue. `vectors/forge/flow/`.
- `queue` lists what waits in a branch's merge queue, its first ahead,
  each a `QueueEntry` read into one `QueueState` with the forge's word
  kept: GitHub's entries through its GraphQL API, page by page by the
  cursor each ends at, an entry of a pull request the token may not see
  passed over, and nothing where the branch has no queue; GitLab's merge
  requests on the branch's active merge train, through its REST API, as
  its GraphQL field of merge trains is experimental. Forgejo has none.
  `vectors/forge/request/`, `pages/`.
- `alerts` lists a repository's security alerts as one `List`: GitHub's
  code scanning, Dependabot or secret scanning alerts, one tool at a time,
  and GitLab's vulnerabilities through its GraphQL API, page by page by
  the cursor each ends at, of a project named by its path, within the
  listing's limits as any listing is. Each is an `Alert` read into
  one `AlertTool`, `AlertState` and `Severity`, and a secret scanning
  alert's secret is never read. Forgejo raises none.
- `Api::organization` and `Api::user` name an `Owner`, a GitLab group by
  its full path written as one segment. An owner lists its packages,
  GitHub's one type at a time with each package's versions apart,
  Forgejo's and a GitLab group's each version as one, as a GitLab project
  lists its own; and its activity, GitHub's events, Forgejo's activity
  feed and a GitLab user's events, each an `Activity` with the forge's
  word for what happened. A login holds only the characters its forge names
  accounts by, or it is `bad_name`, as a space or a `:` would add a term to
  a search. GitLab lists no user's packages and no group's
  events, and refuses them as `unsupported`. It lists the repositories it
  owns, each an `OwnedRepository` of one `Visibility`, a name this does not
  know read as `Private`: GitHub's by name, those it owns alone,
  and a GitLab group's or user's projects, each page in one GraphQL query
  with each repository's default branch and topics, a group's subgroups
  left out unless `List::with_subgroups` asks for them; Forgejo's through
  its REST API, which offers no GraphQL. `vectors/forge/request/`,
  `pages/`.
- GraphQL is asked beside the REST API, with the same headers and token,
  at `…/api/graphql` where the base ends in GitHub's `/api/v3` or GitLab's
  `/api/v4`, and at the base's `/graphql` otherwise. Errors it lists in a
  success are `declined`, saying their messages, as is GitLab's older
  cancel where it says it cancelled nothing; those that are the rate
  limit's are `RateLimited`, with when it resets where the answer says:
  an error of the type `RATE_LIMITED`, as GitHub lists its primary
  limit's with `200`, an error whose message says a rate limit was
  exceeded on GitHub, as its secondary limit's does, or an answer that
  asks to retry after a while or says no request is left. The type and
  where it stands are `GRAPHQL_RATE_LIMITED` and
  `GRAPHQL_RATE_LIMITED_AT`, in the form `pace`'s `Hint::rate_limited`
  takes, so a caller that paces its requests reads the same refusal.
  A connection's page that says there is a next and names no cursor is
  `Malformed`. `vectors/forge/pages/`, `flow/`.
- A listing is `whole` where its last page was read and the forge counts no
  more than its pages listed: by GitHub's `total_count`, GitLab's `X-Total`,
  and Forgejo's `X-Total-Count` or `total_count`. A page with no `Link` is
  full by the size its own URL asks for, which the listing reads back from
  it. GitHub lists at most `MOST_GITHUB_FILES` of a pull request's files, so
  as many are never whole, nor as many as `MOST_GITHUB_PULL_COMMITS` of its
  commits. A poll that ends short of the count is `cut`.
- A listing of issues, pull requests, commits, releases, an owner's
  activity or a repository's alerts is read back by a poll with
  `List::read_back`, a `Flow` through `http`'s `ReadBack`, as
  every listing a service polls is read: its first page asked only for
  what changed since the `Cursor`'s validators (a `304` finds nothing and
  keeps the cursor, and is refused where the cursor holds none; a `404` is
  `None`), then each next page while the
  last held no item read before, up to the most pages the caller reads.
  A poll of issues asks for those changed since the cursor's mark alone
  (`since`, or GitLab's `updated_after`) and reads that listing `whole`,
  as Forgejo lists issues by when each was made. There a first poll, with
  no mark to ask since, reads whole too, so the mark it leaves is the
  newest change in the repository and not on the first page, and every
  poll asks with no validators, as a first page that did not change says
  nothing of an issue changed since past it, while GitHub and GitLab,
  which list issues by when each last changed, are asked with them. A
  read of commits is cut where a commit found names a parent the read
  neither listed nor had read before, as a merge of older commits lists
  them past the head read. A release is found where the forge lists it
  ahead of one read before: GitHub and Forgejo list releases by when each
  was made, so one published long after it was made, past the page the
  read stops at, is not found. A poll asks GitHub for a tool's alerts by
  when each last changed (`sort=updated&direction=desc`), and reads
  GitLab's vulnerabilities, which it lists by when each was detected,
  `whole` with no validators at every poll, so one detected long ago and
  resolved since is found. An activity GitHub lists late, up to hours
  after it happened, is found where it is listed on a page the read
  reaches. A poll weighs a tag by its name: GitLab, asked by when each
  last changed, and Forgejo are read back to a name seen, and GitHub's
  listing, which says nothing of when a tag was made, is read whole, the
  cursor remembering as many names as its pages list. An owner's
  packages, a project's packages and a package's versions are weighed by
  their id and when each was published: GitHub says nothing of the order
  it lists them in, so a poll reads its listings whole every time and
  with no validators, unless the caller says they are the `newest_first`,
  and GitLab, asked so, and Forgejo list them newest
  first, so a poll reads back only to the one it read before. A run is
  weighed by its id and when it last changed, or was made. Every forge
  lists runs newest made first, so a run made before a poll and changed
  since is found only on the pages the poll reads; GitLab asked for them
  `last_changed_first` leaves out none, as the poll stops at a pipeline
  already read. GitHub's check suites are read whole at every poll; a commit's
  statuses are read by when each last changed on Forgejo, whole on
  GitLab, and as listed on GitHub.
  It finds http's `Polled`: the items the poll before had not read, each once,
  the next cursor, which remembers a page of ids, and whether the read was
  cut. An issue or a pull request is weighed by its number and when it
  last changed, a release by its tag and when it was published, an alert
  by its number and when it last changed, and a commit and an activity by
  its sha or its id alone, a commit's dates being its author's to write
  and an activity listed late with a time before what was read; a pull
  request GitHub lists among issues is weighed but not found. A later
  page refused is an error, and so is a later GraphQL page that names no
  project (`Missing`), and the cursor is the caller's as it was.
  `Poll::every` reads the same pages and leaves the same cursor, and
  hands back each item the pages listed, as often as they listed it,
  `Judged` fresh or not by the cursor alone, for a caller that sorts them
  by a record of its own; a read of commits is cut by the parents of the
  fresh ones alone. `vectors/forge/poll/`.
- `List::without_confidential` asks GitLab's issues with
  `confidential=false`, so the forge leaves out the ones it keeps
  confidential; on GitHub and Forgejo the listing is the same listing:
  neither keeps an issue confidential, so it holds none, and a caller
  that polls several forges asks the same of each. `vectors/forge/pages/`.
- A listing follows each page's `Link` only below the API it was asked of,
  where its token may go; a link anywhere else is refused as `Elsewhere`,
  or, where `Limits::stop_outside` asks, ends the listing there as one not
  whole, nothing asked of that page.
  A rate limit reached is told from a token refused, as `http`'s
  `Response::rate_limited` tells them, and says when it resets. A refusal
  keeps what the forge said with anything that reads as a credential
  withheld, and a token is a secret. Behind the `problem` feature an
  `Error` explains itself as a `Problem`.
- A webhook delivery is named by its headers: `Delivery::from_headers`
  reads `X-Forgejo-Event`, `X-Gitea-Event`, `X-Gitlab-Event` and
  `X-GitHub-Event` in that order, the first sent with a value, as Forgejo
  sends Gitea's header and both send GitHub's; Gitea is read as Forgejo,
  and `from_forge` reads one forge's alone. Its body is read within
  `EventLimits` into one model: a push, whose reference names a branch or
  a tag (GitLab's `Push Hook` and `Tag Push Hook` alike), with its
  commits, each path they changed once, and `cut_short` where the forge
  says more were pushed (`total_commits_count`, `total_commits`), where
  GitHub lists `GITHUB_PUSHED` (2048, the most its documentation of the
  `push` event says it lists) or more, or where more are listed than are
  read; and a release's, a pull request's, a workflow run's and an issue's
  event (GitLab's `Issue Hook` and `Confidential Issue Hook` alike), each
  action read into one with the forge's word kept. An event of no kind
  read is `Other`, its body unread; headers that name none are
  `not_an_event`. Verifying a delivery is `webhook`'s, by the scheme of
  the forge the headers name, before the body is read.
- Each of these names its repository as the delivery describes it, a
  `RepositoryInfo`: its path, id, page, who may see it, topics, custom
  properties, whether it is archived, a fork or a template, and its
  language, each `None` where the forge does not say. A package an owner
  lists describes the repository it is `linked` to so too.
- GitHub's and Forgejo's `create` is a branch or a tag made, their
  `package` and GitHub's `registry_package` a package's version published,
  and their `repository` a repository made or changed. GitHub's
  `installation_repositories` is an app's installation given repositories
  or losing them. GitLab sends none of these. `vectors/forge/event/`.
- What is done to a repository's code and its plans is read too, each
  with who did it and the core's item. A milestone (GitHub, GitLab); a
  deployment, which GitHub tells in two events and GitLab in one; an
  alert, GitHub's three events and GitLab's vulnerability; and a check, a
  check run or a commit status, with its commit and when it changed.
- And a check suite; a review (GitHub, Forgejo); a comment, on an issue, a
  pull request, a commit or a snippet, `confidential` where any word of
  GitLab's says that not everyone may read it; and a merge queue's group.
  A secret scanning alert's secret is never read. An alert whose webhook
  names no state is open, or `resolved` where it names when it closed.
- A workflow run says when it changed and who started it, and a time a
  forge has none of, which it writes as the first there is, is none.
  GitLab names an issue's, a merge request's and a note's author by an id
  alone, so its account is named where they acted.
- `ready` and `drafted` are a pull request made ready to review and made a
  draft again, on GitHub and GitLab. Forgejo tells a draft by its title.
- A pull request's event names who acted, which for GitLab is how an
  approval's giver is told, and GitHub's `reason` of `dequeued`. Its
  reviewers, and on GitHub the teams asked by their slugs, are none of them
  where nobody is asked and nothing where the forge did not say: GitLab's
  hook leaves `reviewers` out where `reviewer_ids` is empty.
- A commit status's event names the branches its commit is on. GitHub names
  at most `MOST_GITHUB_STATUS_BRANCHES`, and as many may not be all.
- A GitLab deployment names its tier, and its hook the commit's title and
  the start of its sha, which is all there is where no page is named.
- A GitHub App's installation token: `App` signs the app's JWT through
  `crypto`'s `Signer` under RS256, its `iat` 60 seconds back for clocks
  that drift and its `exp` nine minutes on, or as long as the caller says
  up to the ten GitHub takes. With the JWT as the API's token,
  `Api::installation` looks the installation up by its id, a repository,
  an organization, a user, or an owner's login, asked of the organization
  and then of the user; `Api::installation_token` asks for a token,
  narrowed by `Narrowing` to repositories by name or id (500 at most) and
  permissions each at a level, and reads it as a `Secret` with its expiry,
  one that fails `http`'s `Credential` refused as `no_token`;
  `InstallationToken::within` says whether GitHub's answer holds no more
  than was asked, besides the `metadata: read` every token has, a
  repository's name compared as GitHub compares it, in either ASCII case;
  and
  `Api::revoke_installation_token` revokes a token with itself. GitLab and
  Forgejo refuse each as `unsupported`. An installation is on an account
  or on an `Enterprise`, which has a slug and no login.
- `InstallationTokens` is the `Tokens` source of an app: each token is made
  by a JWT signed then, of the installation looked up once, and again where
  GitHub has none of that id. A token that reaches more than it was narrowed
  to is revoked and is `no_token`. The JWT and each token are bound to the
  API's host, so neither follows a redirect to another.
  `vectors/forge/app/minted/`.
- A `Renewing` client asks its source once however many requests need a
  token. A request answered `401` is sent once more with a token asked for
  anew, and never a third time; a token asked for so that the forge never
  took is not replaced in turn, so a refusal that is not the token's makes
  no tokens without end.
- `container_registry_of` names the host of the container registry beside
  an API: `ghcr.io`, the `containers.` host of a GHE.com tenant or of a
  GitHub Enterprise Server, `registry.gitlab.com`, and a Forgejo's own. A
  self-managed GitLab's is none, as its administrator chooses it.
  `vectors/forge/host/`.
- A pull request is read in detail with its node id, head repository and
  fork, reviewers, milestone, merge state, auto-merge, GitLab's head
  pipeline and diverged commits. A pull request is merged by a named
  `MergeMethod`, its branch brought up to date, and approved, each only
  at the head the caller saw; a moved head is `conflict`, an unmergeable
  pull request `declined`. A pull request's reviews, label events,
  comments (GitLab's system notes kept and marked) and pushes are listed.
  GitLab's merge trains are listed whole and one car read; whether a pull
  request waits in GitHub's merge queue and whether a GraphQL API takes a
  mutation are asked; a queue's listing says how many wait. An owner's
  open pull requests are listed across its repositories, each with its
  repository, every item a search lists read as a pull request is, and one
  GitHub's search finds in another owner's repository left out.
- The pull requests from one head are those of the repository's own
  branch: asked of GitHub as `owner:branch` and of GitLab by its
  `source_branch`, every page of Forgejo's read, and on every forge a
  fork's pull request from a branch of the same name passed over.
  `vectors/forge/request/`, `pages/`.
- A repository's CI runs are listed (GitHub's workflow runs, GitLab's
  pipelines, Forgejo's runs and tasks), a run's jobs, GitHub's check suites
  and every forge's commit statuses, each read into one `CheckState`
  beside the forge's own word. A GitLab pipeline's own checks are asked
  apart from the other pipelines' checks on the same commit. A commit's
  checks are asked again by the validators of each of their two listings.
  Two references are compared by the commits each holds past the other;
  a pull request's changed files are read into one `FileStatus`. What a
  branch requires names its head, whether it is protected, its merge
  queue and the queue's merge method, and whether its rules were read
  `whole`; a `required_status_checks` rule with
  no parameters requires no check.
- A repository is read whole: who may see it, its topics and custom
  properties, its default branch, and how it may be merged (merge,
  squash, rebase, fast-forward; GitLab's squash option, merge trains and
  pipeline rule). A milestone is read by its instance id, and a GitLab
  group's own milestones are listed, read and relisted. GitLab counts a
  milestone's issues, of a project or a group. Issues are listed in one
  milestone and across a GitLab group, each naming its project. Security
  alerts are listed for a GitHub organization or a GitLab group, each
  naming its repository, and GitHub is asked to keep a secret's value out
  of its answer. A GitLab project's container images and their tags are
  listed and read. One directory is listed with each blob's size. A file
  is read at any reference with its ETag, or as its bytes alone, asked
  again only where they changed. That they are unchanged is an answer of
  `ReadRaw::conditional`'s flow alone, and a `304` to a read that carried no
  ETag is refused as `Answered`.
- `confirmed_tree` and `confirmed_directory` list a tree, and find nothing
  only where nothing is there. Forgejo answers `400` of a tree that is not
  there and of one it could not read alike. So they list the directory
  above, and the one above that where it is not read either, up to the
  root: a tree one of them names is refused, and one that none names is
  nothing. Where the root is not read, the commit says whether it is there.
  `vectors/forge/pages/`.
- `last_commit` reads the last commit of a reference that changed a
  path, a file or what lies below a directory, as one page of one commit
  of the forge's listing, or nothing where none did. Its committer's time
  is when the path last changed. `vectors/forge/request/`, `answer/`.
- `create_orphan_branch` makes a branch with no history, its first commit
  a `Change` of files each made where none is, so none of the
  repository's other files or workflows ride on it. GitHub makes it
  through its Git data API, the blobs, a tree of them alone, a commit with
  no parent and the reference at it, and refuses a reference that is
  there (`422`), which is `conflict`, so of two that make one branch one
  alone makes it; it makes no reference in a repository that holds no
  commit. GitLab and Forgejo make a new branch only from a commit, so they
  make one with no history only in a repository that holds none
  (GitLab's `empty_repo`, Forgejo's `empty`, read first), through
  GitLab's commits API and Forgejo's contents API; in any other it is
  `unsupported`. A change that replaces or removes a file is `conflict`
  before anything is sent. `vectors/forge/flow/`, `request/`.
- `ensure_orphan_branch` reads the branch and makes it so only where it
  is not there. A make refused as `conflict` or `unsupported`, as another
  flow's branch makes it, is the branch there where a second read finds
  it, and the refusal where it does not: GitHub may read a branch just
  made as not there. `vectors/forge/flow/`, `request/`.
- `commit_files_from` writes a change as `commit_files` does, on the
  commit the caller read the branch at. GitHub may answer a read of a
  branch with the head it had before a write it has just taken, and a
  commit of several files started from that answer is refused.
- GitHub's commit of several files is moved to by the GraphQL API's
  `updateRefs` from the head it was made on, as `replace_tree` is, and one
  refused is `conflict`. The repository's node id is read first: where
  GraphQL refuses that, the Git data API moves the branch, which undoes a
  branch set back meanwhile; where it may answer later, nothing is moved.
- So where the caller names the head, GitHub's commit of several files
  reads that commit for its tree (`GET /git/commits/{sha}`), compares
  each file at it, and moves the branch on only where it is still at it.
  A branch that moved on is `conflict`, a head that is not there
  `missing`. Every other write compares in the commit itself, and is
  written as `commit_files` writes it. `vectors/forge/flow/`, `request/`.
- `write_files` writes a set of files onto a branch. Each path is read with
  its revision, at most `MOST_WRITTEN` of them, one request a file, as the
  GraphQL read of many files answers text alone. A branch that is empty,
  `.` or `..` is `bad_name` before anything is asked.
- The caller's function is told each path and its bytes, or nothing where it
  is not there, and answers what is `Wanted`: left be, these bytes, or
  removed. What it fails with stops the set before anything is written.
- The files that change are committed `MOST_CHANGED` a commit, each at the
  revision it was read at or made only where none is, so one changed
  meanwhile is a conflict and never written over. Several commits carry the
  message with `(1/2)` after it.
- It finds each commit's sha, none where nothing changed. A `WriteError`
  names the commits made before it, which stay.
- `delete_branch` removes a branch on every forge; GitHub answers one
  that is not there `422`, which is `answered`. `move_branch` moves one
  to a commit's full sha on GitHub alone, only forward unless forced, and
  is `unsupported` on GitLab and Forgejo, which only remove a branch and
  make it again. A move that is not forward is `conflict`.
  `vectors/forge/request/`, `answer/`.
- Administration of repositories and owners: an app's installations and
  an app by slug, a GitLab namespace's kind, a GitLab group by its path, an account's access as one
  `AccessLevel`, a GitLab token's scopes, granular ones among them, whose
  it is and whether it is active, GitHub's workflow and Actions
  settings, teams and members (a GitLab group's subgroups as its teams),
  ordered owner repositories and custom properties, webhooks and
  integrations, and CI secrets; every hook URL, hook secret and secret
  value is a `Secret`, sent in a sealed body.
- A listing asked again by its pages' validators asks one page past them, as
  one may have been added. Told it `ended` with them, as a whole one did, it
  asks none, so one that did not change costs only answers that say so.
- A hook listed to be made again elsewhere says what its listing cannot: the
  parts of its URL GitLab masks, by name alone, as GitLab never says their
  values; and on Forgejo its kind and a Matrix hook's homeserver and room.
  The token Forgejo lists beside one is not read.
- `Api::identity` answers whose account a user's token is, for a sign-in
  that handed back a token and named no subject, as GitHub's OAuth does:
  the account's number, which is the subject and outlives a rename, its
  login, the name it shows, and its primary address where the forge
  marks it verified. An address the forge does not mark is never taken.
- GitHub is asked `GET /user` and then `GET /user/emails`, and the one
  address both `primary` and `verified` is taken; Forgejo is asked the
  same two. GitLab is asked `GET /user` alone, and its `email` is taken
  where `confirmed_at` is a time. GitHub verifies by a link it mails.
  A self-managed GitLab or Forgejo that asks for no confirmation marks
  an address nobody proved theirs, so its mark is its administrator's.
- The scopes are `GITHUB_IDENTITY_SCOPES` (`read:user`, `user:email`),
  `GITLAB_IDENTITY_SCOPES` (`read_user`) and `FORGEJO_IDENTITY_SCOPES`
  (`read:user`), and `identity_scopes(forge)` answers a forge's. Where a
  sign-in asks for them is `oauth`'s `vendors::forge`. The token is a secret
  the caller binds to the forge's hosts.
- `Api::login` asks GitHub's `/user`, and its GraphQL API's `viewer` once
  where that refuses the token with `403`, as it does an app installation's:
  a job's `GITHUB_TOKEN` is `github-actions[bot]`. Refused by both, it is
  the first refusal.
- `Api::account` reads an account by its login and `Api::account_by_id` by
  its number, as a `Login`. GitLab by a login and Forgejo by a number
  answer a search, so the account found is the one asked for among those
  listed, or none.
- `Api::token_scopes` reads a token's scopes: `Told`, none of them among
  that, or `Untold`. GitHub's are its `X-OAuth-Scopes`, and an answer
  without it tells none, as to an app's token or a fine-grained one.
  GitLab's are its token's own; one with granular scopes, or that is no
  access token, is untold. Forgejo is `unsupported`. A header that is no
  list of scopes is `malformed`.
- `Repository::pull_commits` lists a pull request's commits. A commit names
  the accounts its forge tied its author and its committer to, an empty
  object among GitHub's read as none. Each name and address is what the
  commit's maker typed.
- A hostile answer is a refusal of a named kind. A login past
  `MOST_LOGIN`, a name past `MOST_DISPLAY_NAME`, an address taken past
  `MOST_EMAIL` and a list past `MOST_EMAILS` are `too_long`. A number
  that is no whole number of none or more, a wrong type, two primary
  addresses, and an address taken that is empty or holds a control
  character or a space are `malformed`.
- At most `MOST_EMAILS` addresses are asked for: a primary address past
  them reads as none. `vectors/forge/request/`, `answer/`, `flow/`.
- `Repository::set_status` writes what a check came to on a commit, on
  every forge: `POST /repos/{owner}/{repo}/statuses/{sha}` on GitHub and
  Forgejo, `POST /projects/{id}/statuses/{sha}` on GitLab. Its context is
  GitLab's `name`. Any token that may write to the repository sets one.
- `StatusState` is one set of states, each written as the forge names
  it: `passed` is `success` everywhere, `failed` is `failure` or
  GitLab's `failed`, `cancelled` is GitLab's `canceled`. A state a forge
  has no word for is refused as `unsupported`, never rounded: `running`
  and `cancelled` on GitHub and Forgejo, `errored` on GitLab.
- `create_check_run` and `update_check_run` write GitHub's check run:
  its name, its `Progress` (queued, in progress, or completed with a
  `Conclusion`), its `CheckOutput`, the page of its details and an
  external id. GitHub takes one only from an app's installation token
  with the `checks: write` permission, and answers any other `403`.
- An `Annotation` is a path, its lines, columns on one line alone, a
  level, a message, and a title and raw details where given. A change
  sends `MOST_ANNOTATIONS` (50) to a request, in order, as GitHub takes
  no more and appends each request's. Every request carries the output,
  and the last alone the name, the progress, the page and the id.
- A change that fails part way is an `AnnotateError`: why, and how many
  annotations GitHub had taken. A request answered a success counts,
  whatever became of its body, so a caller sends the rest.
- Every text is held to what the forge documents, counted in bytes, as
  a text of no more bytes has no more characters: a summary and a text
  to 65535, an annotation's message and raw details to 64000 (GitHub's
  64 KB), its title to 255, and on GitLab a description and a page's
  address to `MOST_GITLAB_STATUS_TEXT` (255). A text no forge documents
  a limit of is held to `MOST_NAME`. One past its limit is `too_long`.
- A blank name, title, summary or message is `empty`, a page that is no
  `https` or `http` URL is `bad_url`, and a `404` is `missing`, with
  what the forge said. `vectors/forge/request/`, `answer/`, `flow/`.
- A tag names its first tag object, and says when its commit was committed:
  GitLab's `commit.committed_date`, a lightweight tag's `commit.created` on
  Forgejo, which is when an annotated one was tagged, and GitHub's by a
  second read of a lightweight tag's commit.
- What a tag points at is its `TagTarget`: a commit, a blob, a tree, a tag
  object not followed further, or an id alone (`Unsaid`) where the forge does
  not say what it is. Forgejo's listing names every object as a commit, and
  its tag object answers `400` where it reaches none. GitLab names the
  default branch's last commit for a tag that reaches none; a lightweight tag
  of that kind is `Unsaid`, and an annotated one cannot be told, so the commit
  of each is `unconfirmed`: GitLab's word alone.
- `Repository::complete_tag` reads what a listed tag lacks and no more:
  nothing on GitLab, the object of an annotated tag on Forgejo, and on GitHub
  the tag by its name, or its object alone where a batch named it.
  `Repository::confirm_tag` settles an unconfirmed commit with one request,
  the commit GitLab reads through the tag's object, for whoever builds or
  releases from it.
- A caller's own GraphQL query is asked and read with its rate
  limit, a connection paged by its cursor, and `Api::batch` asks several
  repositories' newest releases and tags in one GraphQL query (GitHub by
  path under aliases, GitLab by project id, releases only), within
  `MOST_GRAPHQL_FIRST`, `MOST_GRAPHQL_NODES` and 100 GitLab members. A
  tag's target is read through one tag object.
- A batch finds each member by itself: the repository, `None` where the
  forge does not show it, or the first error GitHub lists at its alias or
  below it, such as `FORBIDDEN`, beside which the others are read. An
  error of no member, one that came with no data, and the rate limit's
  refuse the batch. `vectors/forge/flow/`.
- `texts` reads up to `MOST_TEXTS` files in one GraphQL query: GitHub
  each by an expression of its own reference and path, GitLab all at one
  reference of a project named by its path; Forgejo has none, which is
  `unsupported`. A blob answered whole as text, its size a whole number
  or the decimal text of one as Rust's `u64` reads it, is read; any other
  is `None`, for the caller to read through REST. `vectors/forge/flow/`,
  `request/`.
- `commit_files_graphed` writes a change on a GitHub branch in two
  requests of its GraphQL API: one query of the head and each file at
  it, compared as `commit_files` compares them, and one
  `createCommitOnBranch` from that head alone. A `STALE_DATA` error is a
  `Conflict`; the message is a headline and a body. GitLab and Forgejo
  are `unsupported`. `vectors/forge/flow/`, `request/`.
- `read_files` reads many files at one commit, a hundred at most: on GitHub
  in one GraphQL query, and through REST what that does not hold whole or
  a token GraphQL refuses, and elsewhere one by one. Each is a
  `FileRead`: a file with the revision a write names, nothing, no file, or
  one too long to read, so none stops the others.
- `tags_newest_first` lists the tags so on every forge, GitHub's through
  GraphQL by when each one's commit was committed, and a poll of it stops at
  a name it knows. A tag of an old commit is past that page and not found,
  where a poll of `tags` reads GitHub's whole.
- `RunQuery::scope` asks for GitLab's pipelines of one scope, `finished`
  among them, and is `unsupported` on the others.
- `commit_files_graphed` writes nothing where GitHub shows the token none of
  the repository or of a file: that is `declined`, and never read as a file
  that is not there.
- `repositories_by_rest` lists an owner's repositories through REST, whose
  pages answer `304` to the validators a poll kept, in the same orders
  and with a GitLab group's subgroups. `repositories` asks GraphQL where
  that says more.
- `found_branch` makes a branch with no history of `Files`, however many, in
  one commit. On GitHub: the bytes that are no text as blobs, the tree, a
  commit with no parent, and the branch last, so a refusal leaves none half
  made. On GitLab and Forgejo it is the first commit of a repository that
  holds none, and in any other `unsupported`.
- `commit_at` and `replace_tree` write `Files` on a GitHub branch from the
  full sha of the head the caller knows, no revision of each named and no
  bound on how many. `commit_at` writes some in one `createCommitOnBranch`.
- `replace_tree` makes the branch's whole tree the files alone: a blob of
  each that is no text, the tree with every other inline, the commit on the
  head, and the move of the branch by `updateRefs` from its `beforeOid`.
  The REST API's move takes any fast-forward, so it is not used.
- GitHub does not document what a move from another head is refused with,
  and a `5xx` may come after the branch moved. So any answer that does not
  say it moved is followed by a read of the branch: done where it is at the
  commit, `conflict` where it is elsewhere, `missing` where it is gone.
- Where that read finds the head, or fails too, the first answer's error
  stands: `declined` with GitHub's words did not move the branch. After any
  other the caller reads again, as GitHub may answer a read late, and as
  after a `5xx` to `commit_at`, which is one request. A branch is never
  written over. GitLab and Forgejo compare no head, and are `unsupported`.
  `vectors/forge/flow/`, `request/`.
- `Api::asking` makes the request of an endpoint no flow is for, with the
  forge's headers and the token. Its path is one every client sends below
  the API's base and a server reads there: one `/` first, no empty name, no
  dot segment escaped or not, printable ASCII, no `\` and no `#`. Any other
  is `bad_path`. `vectors/forge/request/`.
- A refusal's error says what the forge said of it, where it said why,
  and an answer too long names the most bytes that were read of it; the
  vectors expect both, as `said` and `most_bytes`.
- An answer or a delivery that is `malformed` says which member did not
  read, `Error::detail`: the innermost that is missing, written twice or of
  another kind, by the name the reader reads it by. No key and no value of
  the answer is in it, as either may be a secret. It is none where the
  answer is no JSON or no one member is at fault. The vectors expect it, as
  `detail`, where every language tells the same member.
- Every answer and delivery is read through `json`'s strict reader, so a
  struct is read from an object alone, as the TypeScript package reads
  one, and an array where an object is read is `malformed`.
- The crate's families are features of their own, named as the
  TypeScript packages are: `pulls`, `ci`, `contents`, `admin`, `graphql`
  and `events`, every one in its default. The core, `Api`, `Repository`,
  `Owner`, the tokens and what the TypeScript core holds, is always there.
  A module the core and a family share is the core's, and one two families
  share is behind either.
- A crate that takes `forge` leaves the default out and names the families
  it asks of: `files-forge` takes `contents`; `store-forge` `contents`,
  `graphql` and `ci`; `ask` and `doctor`'s `forge` feature `ci`. The
  vectors are run with every family.
- The TypeScript package is pure, and asks and reads as the crate does,
  a GitHub App's token among it, on the `http` and `json` packages. Its
  families are packages of their own, each a set of free functions over
  the core's `Repository`, `Owner` or `Api`, built on the core's
  `./family/…` entries, each imported for what a family needs:
  `forge-pulls` (pull requests and the merge queue),
  `forge-ci` (runs, jobs, statuses, compares and checks asked again),
  `forge-contents` (a repository's contents and how it is kept),
  `forge-admin` (administration and owners), `forge-graphql` (a caller's
  own GraphQL queries and batches) and `forge-events` (webhook
  deliveries). Vectors under `vectors/forge/`, where a token or a JWT has
  a seam; each case is answered by the package its call is of.
- What an error says is a message of the crate's catalog, in Rust and in
  TypeScript, and `Says::said(&error)`, or `error.said` in TypeScript, is its
  id with its arguments. What the forge said, and what a signer said of a
  key, are private in it.

## L2 `lunarlight-ci` (Rust + TS, ext)

- `Job` says which CI a job runs in, and what it builds, from a map of the
  job's variables, never the environment, each name and value owned or
  lent by the caller's own map, so none is copied: GitHub Actions, Forgejo and
  Gitea Actions, GitLab CI, Buildkite, CircleCI, Azure Pipelines,
  Bitbucket Pipelines and Jenkins, each by its documented variables. It
  gives the repository, the ref, the commit, the default branch, the pull
  request and whether it comes from a fork, the link to the run, the
  files a step writes to, the forge's API, the workflow file and the ref
  it was read at, the run's id and its attempt from 1 (on GitLab and
  Buildkite, which count retries from 0, that count plus 1), GitLab's id
  of the job itself (`CI_JOB_ID`, which a retry runs under anew, and the
  one name of a job's attempt on a GitLab that counts no retries), and
  the event that started it and its file. `Job::of` reads the variables as a
  CI the caller names, without telling it from them, and
  `Variables::required` refuses an unset variable with an error that
  names it. A Jenkins job's repository is its remote's URL as
  `gitconfig`'s `Remote` reads it, or none where it names none or where
  what it reads as the path holds an `@`, a `?` or a `#`, so a token in
  the URL, its query or before the host of an scp-like remote never
  reaches the job.
- What a job writes to its CI's log and step summary, written so that
  nothing quoted in it is read as a command or as Markdown: an
  `Annotation`, the masks of a secret, an output between delimiters, a
  line that starts no command, text quoted in a summary, and a summary
  kept within the size a runner takes. A log line drops the format
  characters `shown`'s list names, and text quoted in a summary is
  written by `shown` first. `inert_json` writes JSON text on one line of
  the log, with the white space between its tokens left out and each
  `#`, control character, line or paragraph separator and format
  character in a string as its `\uXXXX` escape, so no runner reads a
  command in it and every JSON reader reads back the same value; every
  other token, each number among them, is kept as it is written, so the
  TypeScript package, which carries it, writes the same line. The package
  carries the rest of these too, each a string worked out for each line,
  and its doctor writes its annotations and its summary with them.
  Nothing here prints.
- `id_token` gives the run's own OIDC ID token from the job's variables:
  held on GitLab CI, in the variable its `id_tokens` names, which the
  caller names, on CircleCI, its second version first, and on Bitbucket
  Pipelines, for a step that says `oidc: true`; or asked of
  GitHub Actions, and of Forgejo and Gitea where their runner sets the
  same variables, and of Azure Pipelines for a service connection, by a
  `Flow` of one request. A token is checked to be a JWT of at most 16 KiB
  that names the audience asked; its signature is the checking party's.
  It is a `Secret`, which a caller hands to `oauth` as a client assertion
  or the subject of a token exchange. The request's URL and token keep
  the names of the variables they were read from, so whatever shows the
  request says which secret stands where. `Asking::github` asks GitHub
  Actions with a URL and a request token the caller holds itself, with no
  CI detected, and keeps their names and the check of the endpoint:
  `https`, or plain `http` to this machine. A URL refused names `http`'s
  fault of it, so one with a login is not told as plain HTTP. The
  TypeScript package carries it.
- `results` writes the requests of GitHub Actions' results service, which
  nothing documents, as its toolkit makes them, and names the version of
  the toolkit read: a cache entry looked up, reserved and kept (cache
  service v2), an artifact made, kept, listed, addressed and deleted, each
  answer read, and the upload to and download from the signed address the
  service gives, which shows its origin alone. A reservation the job may
  not make, as for a run a stranger started, is told from an entry
  another job saved. Rust alone.
- What an answer of the results service does not say is never read as an
  answer: one with no `ok`, or one that is no boolean, is `unsaid`, and
  neither a miss, an entry taken nor one not kept, and one with no
  `artifacts` is no listing. What was kept or deleted is `Done`, with its
  id where it can be read. An error names the field it is about, and
  `http`'s fault of an address. A signed address is held under a name its
  caller may give, and may be asked to be `https` alone.
- `workflow` reads a GitHub Actions workflow through `yaml`, within the
  bounds the caller hands: its triggers and their filters, its
  permissions, and its jobs and steps. An expression is kept as text and
  never evaluated; an anchor is the value it names, and a plain `<<` is a
  key, as the runner reads it. Each `uses:` is read by the runner's
  grammar, `owner/repository[/path]@ref`, `./path` or `docker://image`,
  and on Forgejo also `https://host/owner/repository[/path]@ref`, read
  with its host, and keeps its line, and is pinned where what it names
  cannot change: an action at a full commit in lower case, an image by
  its `sha256:` digest, or one of the workflow's own repository. The
  `env` of a workflow, a job and a step and a step's `with` are names
  with values, each scalar written as text as GitHub's runner writes it
  (a boolean `true` or `false`, a number in .NET's `G15`, a null as
  nothing), or in their place text that holds an expression; a step's
  `run` gives each of its lines with the line of the file it is on, a
  literal block's each on its own, beside its `shell` and
  `working-directory`. `ActionFile` reads an action's `action.yml` the
  same way: its name, its `runs.using`, a container action's image, and a
  composite action's steps, which a pin check reads beside a workflow's.
- A job's `container` and each of its `services` give their image with its
  line, and `images()` every one of a workflow: pinned by its `sha256:`
  digest, and where an action builds its own from a file, by the action. A
  job's `runs-on`, its `environment`, its `defaults.run` and the
  workflow's, and the `with` and `secrets` of a call are read too.
- Every token, request token and signed address is a `Secret`, which no
  `Debug`, `Display` or error shows. Vectors under `vectors/ci/`. `doctor`
  writes its annotations and its summary through it.
- What each refusal says is a message of the crate's catalog, and `said()`
  its id with its arguments; what a service said of a refusal is private in
  it. In TypeScript that text is the error's `answered`, and `said` the id.
- In PHP `Lunarlight\Ci\` is the extension's: what the TS package carries.
