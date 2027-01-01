# @nightworksio/lunarlight-forge

GitHub's, GitLab's and Forgejo's REST APIs as requests and answers, each
asked the same way of every forge and answered with the same types:

- issues, pull requests, commits and releases read page by page;
- the issues, pull requests, releases and comments a caller makes, and a
  pull request edited by a `PullEdit` or closed;
- the files on a branch, read and written by compare-and-set;
- what CI said of a commit;
- a repository's tags, milestones, deployments, CI variables, runs, merge
  queue and security alerts;
- an owner's repositories, packages and activity.

Nothing here sends a request: each call is a flow that hands over the requests
and reads the answers, so any HTTP client sends them.

It reads every answer as the Rust crate `lunarlight-forge` does, and the
shared vectors in `vectors/forge` hold both to that. It needs
`@nightworksio/lunarlight-shared`, `-calendar`, `-crypto`, `-http`, `-json`,
`-problem`, `-secret` and `-units`, and nothing of Node's: it runs in a Worker
as it does in Node.

The families of calls past these are packages of their own, each a set of free
functions over this package's `Repository`, `Owner` or `Api`:

- `@nightworksio/lunarlight-forge-pulls`: pull requests in detail, merging,
  reviews and the merge queue;
- `-ci`: runs, jobs, statuses, compares, a commit's checks asked again and
  runs started again;
- `-contents`: a repository's contents and how it is kept, and a branch made
  with no history;
- `-admin`: administration and owners;
- `-graphql`: a caller's own GraphQL queries and batches;
- `-events`: webhook deliveries.

Each reads as this package does, through its `./family/…` entries, each of
which a family imports for what it needs, and which are theirs and no
application's.
What a family makes or calls of this package's own classes, such as a
`ForgeError` or a `Listing`, is public too. Everything marked internal is
left out of the published declarations.

```ts
import { Api, NewIssue, type Send, Token } from '@nightworksio/lunarlight-forge';
import { exposedBody } from '@nightworksio/lunarlight-http';
import { Secret } from '@nightworksio/lunarlight-secret';

const repository = Api.github()
    .token(Token.access(Secret.of(env.GITHUB_TOKEN)))
    .repository('acme/app');
const send: Send = async (request) => {
    const answer = await fetch(request.url.expose(), {
        method: request.method,
        headers: request.headers.map(([name, value]): [string, string] => [name, value.expose()]),
        body: exposedBody(request) ?? null,
    });
    // Read at most `mostBytes` of the body, and hand back `null` where it is longer.
    return { status: answer.status, headers: [...answer.headers], body: await answer.text() };
};
const open = await repository.issues('open').run(send); // Listed<Issue> | undefined
const made = await repository.openIssue(new NewIssue('It broke').body('Here is how.')).run(send);
```

- Each call is a `Flow` of `@nightworksio/lunarlight-http`, the
  conversation that package holds as values: its `run` sends the requests
  through the caller's `Send`, and the http package's `run`, or `start` and
  `answer`, drive it as well. `HttpRequest`, `Step`, `Send`, `headerIn`,
  `repeats` and `run` are the http package's, named here as well, and a
  listing follows the `next` of its `linksOf`.
- `Api` is GitHub's, GitLab.com's or Codeberg's API, or any other at the
  `https` base `Api.at` is given, kept as written; `Api.atAllowingHttp`
  takes plain `http` too, for a forge on a network the caller trusts. A
  `Token` goes with every request, as the bearer token GitHub and GitLab
  take, as Forgejo's `token`, or as GitLab's `JOB-TOKEN` for a CI job's own,
  and a request says it is sent by `lunarlight-forge` unless the caller
  names another. A repository is named by its path, each name one segment of
  the URL, and a GitLab project by its number too, with `project`.
- `Api.instance` reads an instance by the root its web pages are below, as
  `apiAt` finds its API, so a GitLab or a Forgejo below a path of its host
  keeps the path on every request. `api.renewing` sends through the
  caller's `Send` with a token of its `Tokens` on each request to the API,
  asking for a new one `RENEWED_BEFORE` the one it holds ends, as a GitHub
  App's installation token, `Lent.installed`, does within the hour. It asks
  once however many requests need one, and sends a request the forge
  answered `401` once more with a token asked for anew.
- A listing reads page after page by the `Link` each page names its next
  by, and by the page's number where a forge sends none, up to its `Limits`;
  `Listed.whole()` says whether it read every item. A next page outside the
  API it was asked of, where the token would go along, is refused as
  `elsewhere`, or ends the listing there as one not whole where
  `Limits.stopOutside` asks. GitHub's and Forgejo's pull requests are left
  out of their issues, and `withoutConfidential()` asks GitLab to leave out
  the issues it keeps confidential; GitHub and Forgejo keep none, and are
  asked what they are asked without it. A single item the forge has not,
  or does not show the token, is `undefined`.
- A listing of issues, pull requests, commits, releases, an owner's activity
  or a repository's alerts a service polls is read back with
  `readBack(cursor, mostPages)`, a `Poll` through the http package's
  `ReadBack`: its first page asked only for what changed since the
  `Cursor`'s `Validators`, then each next page while the last held nothing
  read before, up to `mostPages`. It finds a `Polled` with the items the
  poll before had not read, each once, the next cursor, and whether the read
  was cut. An issue or a pull request is weighed by its number and when it
  last changed, a release by its tag and when it was published, an alert by
  its number and when it last changed, and a commit and an activity by its
  sha or its id alone, as GitHub lists an event up to hours after it
  happened. GitHub is asked for a tool's alerts by when each last changed,
  and GitLab's vulnerabilities, listed by when each was detected, are read
  to the end with no validators. `poll.every()` reads the same pages and
  leaves the same cursor, and hands back each item the pages listed, as
  often as they listed it, a `Judged` with whether the cursor holds it
  fresh, for a caller that sorts them by a record of its own. Any other
  listing refuses to be polled as `unsupported`.
- A listing the caller stops by a rule of its own is read with
  `until(mostPages, rule)`: each page's items are handed to the rule, which
  answers `'on'` or `'stop'`, and it finds a `Sought` with the items of
  every page read, whether they are whole, whether the rule stopped the
  read, and whether it was cut before either at `mostPages`.
- What is made is asked as each forge takes it: a GitLab merge request's
  `source_branch`, a Forgejo issue's labels by their ids, a draft marked in
  the title where the forge has no drafts of its own. What a forge cannot do
  is refused before it is asked, as `unsupported`.
- `file` reads a `File` on a branch with the `Revision` a write names to
  replace it, and `commitFiles` writes a `Change` of one file or several as
  one commit: each file made only where none is, and replaced or removed
  only at the revision it names. A write is refused as `conflict` where the
  branch does not hold what it expects, as each forge tells by its own
  statuses, and nothing is written. GitLab compares the last commit that
  changed a file in place of its blob sha; GitHub takes several files
  through its Git data API, compares each at the branch's head and moves the
  branch on from that head alone, as `Committing` says. A blob sha is the hash of what
  a file holds, so a file written back as it was has the sha it had: a
  caller that must tell each write from every other writes something new
  into each. A `Change` names an `Author` by `by`, and a committer by
  `committedBy`, in place of the token's account: GitHub's REST API and
  Forgejo's take both, GitLab the author alone. `commitFilesFrom` writes a change on the commit a caller
  read the branch at: GitHub may answer a branch read with the head it had
  before a write it has just taken, so its commit of several files reads
  the commit named for its tree in place of the branch. `branch` reads a
  `Branch`, `createBranch` makes one from a
  commit's full sha, `deleteBranch` removes one, `moveBranch` moves one
  on GitHub to a commit, forced or only forward, `moveBranchFrom` moves one
  to any commit only from the commit its caller names, and `tree` lists a
  tree's `Entry`s however deep. `lastCommit` reads the last commit of a
  reference that changed a path, whose time is when the path last
  changed. A file's content is sent as a `Secret` body, and no JSON of a
  file or a change shows it.
- `checks` lists a commit's `Check`s, GitHub's check runs and then its
  statuses, each read into one `CheckState` with the forge's own word kept
  in `said()`; `requiredChecks` reads what a branch `Required`, GitHub's
  branch protection and its rulesets together, each check once; and
  `keepComment` keeps a comment `On` an issue or a pull request up to date:
  the first that its author, the caller's own account, wrote and that
  carries its marker, as an HTML comment, is edited in place or left as it
  is, and one is made where none is and the listing was read whole, else it
  is `too_long`. Anyone who may comment may write the marker too, so a
  comment of anyone else is passed over and never edited. A `Keeping` keeps
  a pull request of a branch alike, through the pull requests' family.
- A repository lists its `Tag`s and reads one, an annotated tag followed
  through each tag object by a `Tagging` to its `target`: a commit, a blob, a
  tree, a tag not followed further, or `unsaid` where the forge names an id
  alone. `completeTag` reads what a listed one lacks and no more, and
  `confirmTag` asks GitLab whether an annotated tag reaches the commit it
  names, which may be the default branch's in its place; lists and reads its
  `Milestone`s, a due date written `YYYY-MM-DD`; lists GitHub's and
  GitLab's `Deployment`s and a GitHub deployment's `DeploymentStatus`es,
  each state read into one `DeploymentState` with the forge's own word kept;
  lists, reads, makes, sets and removes its CI `Variable`s, a value shown by
  its length alone in its JSON and sent as a `Secret` body, made and set
  as the `VariableOptions` given say GitLab keeps it, and one made where
  its key is there refused as `conflict`, and one set or removed by an
  `Acting` that reads only whether the forge did it. Forgejo has no
  deployments, and refuses them as `unsupported`.
- `enqueue` hands a pull request to the merge queue of its base on the
  condition that its head is the full sha given, and `dequeue` takes it
  out, a `Queueing`: GitHub's through its GraphQL API, the pull request read
  first for the id that API names it by, and GitLab's merge trains, a GitLab
  before 19.5 asked its older cancel where the newer is not routed. Forgejo
  has no queue. A refusal a forge writes in a success's body, as GraphQL's
  errors are, is `declined`, saying what it said, and `rate_limited` where
  it is the rate limit's, with when it resets where the answer says: an
  error of the type `GRAPHQL_RATE_LIMITED`, as GitHub lists its primary
  limit's with `200`, a GitHub message that says a rate limit was exceeded,
  or an answer that asks to wait or says no request is left.
  `GRAPHQL_RATE_LIMITED_AT` is where the type stands, as the pace package's
  `Hint.rateLimited` takes it.
- `queue` lists what waits in a branch's merge queue, its first ahead, each
  a `QueueEntry` read into one `QueueState` with the forge's word kept:
  GitHub's entries through its GraphQL API, page by page by the cursor each
  ends at, and the merge requests on GitLab's active merge train. Forgejo
  has none.
- `alerts` lists a repository's security `Alert`s as one `Listing`, each
  read into one `AlertTool`, `AlertState` and `Severity`: GitHub's code
  scanning, Dependabot or secret scanning alerts, one tool at a time, and
  GitLab's vulnerabilities through its GraphQL API, page by page by the
  cursor each ends at, within the listing's limits. A secret scanning
  alert's secret is never read into one. Forgejo raises none.
- `Api.organization` and `Api.user` name an `Owner`, a GitLab group by its
  full path. An owner lists the repositories it owns, each an
  `OwnedRepository` of one `Visibility`, each page in one query of GitHub's
  and GitLab's GraphQL APIs, a GitLab group's subgroups left out unless
  `withSubgroups` asks for them, and Forgejo's through its REST API; its
  `Package`s, GitHub's one type at a time with each package's versions
  apart; and its `Activity`, as each forge lists them; what a forge lists
  not of an owner is refused as `unsupported`.
- An answer that is not the JSON it should be is refused with the member that
  did not read, `ForgeError.detail`, by the name this package reads it by and
  never with what the answer holds, which may be a secret.
- `Api.asking` makes the request of an endpoint no flow here is for, with the
  forge's headers and the token, at a path held below the API, so that no path
  a caller is handed leads the token elsewhere.
- A GitHub App reaches what it is installed on with an installation token.
  `App.of(clientId).sign(sign, key, moment)` signs the app's JWT under
  RS256 with `sign` of `@nightworksio/lunarlight-crypto-rustcrypto`, or any
  other signer of the crypto package's `Sign`, issued a minute back for
  clocks that drift and lasting nine minutes, or as long as `lasting` says
  up to the ten GitHub takes. With the JWT as the API's token,
  `installation` looks the installation up by its id, a repository, an
  organization, a user, or an owner's login (the organization, then the
  user); `installationToken` asks for a token, narrowed by a `Narrowing` to
  repositories by name or id and permissions at a level, and reads it as a
  `Secret` with its expiry; `within` says whether GitHub's answer holds no
  more than was asked, besides the `metadata: read` every token has; and
  `revokeInstallationToken` revokes the token the API carries. A signer that
  throws makes a `ForgeError` of `unsigned`, with what it threw as `crypto`.
- `api.minting(app, key, installed).narrowed(narrowing).through(send, sign,
  clock)` is the same as a `Tokens` for `api.renewing`, which asks it for a
  token shortly before the one it holds ends. The key, the JWT and each
  token are shown by nothing and go to the API's own host alone.
- A refusal is a `ForgeError` with the `kind` it has in every language: a
  rate limit reached is told from a token refused, with how long to wait
  where the forge says, by its `Retry-After`, its reset, or on GitHub its
  message, and what the forge answered is kept as `answered`, a sentence or
  two, with anything that reads as a credential withheld. `said` is what it
  says in no language, a message's id with its arguments, and the forge's own
  words are in none of them. `explain()` makes it a `Problem`.

Every answer is read as strictly as the Rust crate reads it: a member it
reads written twice, of another type, or `null` where none may be, is
`malformed`.

Every time is a `Moment`, to the nanosecond, read from RFC 3339 and its
annotations by the http package's `timestamp` and written back in UTC. Its
`epochNanoseconds` are the nanoseconds since 1970 in a `bigint`, as
`Temporal.Instant` holds them; `toDate()` gives it to the millisecond, the
most a `Date` holds, and leaves the rest of the second out.

A number past 2^53 − 1 (`MOST_NUMBER`), which a number cannot hold exactly,
is `malformed` in an answer and refused when asked for: an issue's, a pull
request's or a label's as `bad_name`, as one that is not a whole number of
none or more is, and a GitLab project's as `bad_repository`.

A token is a `Secret`, and every header a `SecretText`, so a request and an
`Api` show it redacted in their JSON and in what Node's inspector prints. This
package is TypeScript alone: it reads a few kilobytes of JSON for each
request, and the wasm module does not carry it.

## Lunarlight

One of [Lunarlight](../../../README.md)'s independent components: take it
alone. It is open source under the
[MIT licence](../../../LICENSE-MIT) or the [Apache License 2.0](../../../LICENSE-APACHE),
as you choose.
