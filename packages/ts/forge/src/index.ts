/**
 * GitHub's, GitLab's and Forgejo's REST APIs as requests and answers, as the Rust crate
 * `lunarlight-forge` holds them, answering the shared vectors of `vectors/forge/` alike.
 *
 * A tool that files an issue, opens a pull request, reads what was merged or publishes a release
 * speaks to one forge or another, and each names the same things its own way. Here each is asked
 * the same way, and answers with the same types:
 *
 * - {@link Api} is a forge's API: GitHub's, GitLab.com's and Codeberg's own, or any other at the
 *   `https` base it is reached at ({@link Api.at}), or at plain `http` where the caller says so
 *   ({@link Api.atAllowingHttp}). The base is kept as written. A {@link Token} goes with every
 *   request, in the header the forge reads, and is never shown.
 * - {@link Repository} is one repository below it, by its path, or a GitLab project by its number
 *   ({@link Api.project}). It lists and reads issues, pull requests, commits and releases, opens
 *   issues and pull requests, publishes releases and comments, reads and writes the files on a
 *   branch, and reads what CI said of a commit. {@link Owner} is an organization, a GitLab group or
 *   a user below it ({@link Api.organization}, {@link Api.user}).
 * - Each of those is a {@link Flow} of the http package, here as there: it hands over each request
 *   and reads each answer, so the caller sends them with any client, in Node, in a Worker or in a
 *   test. Its `run`, or the http package's `run`, drives one with a function that sends a request.
 * - A listing reads page after page, by the `Link` each page names its next by, or by the cursor a
 *   GraphQL connection's page ends at, and refuses a next page outside the API it was asked of,
 *   where its token would go along, as `elsewhere`, or ends there as a listing not whole where
 *   {@link Limits.stopOutside} asks.
 * - A listing a service polls: {@link Listing.readBack} makes a {@link Poll} of a listing of
 *   issues, pull requests, commits, releases, an owner's activity or a repository's alerts, which
 *   reads it back to where the poll that left a {@link Cursor} stopped, through the http
 *   package's `ReadBack`, up to the most pages the caller reads, and finds them {@link Polled}:
 *   the items made or changed since, the next cursor, and whether the read was cut, or with
 *   {@link Poll.every} each item the pages listed, {@link Judged} fresh or not, for a caller that
 *   sorts them by a record of its own. A cursor is kept by its parts, its {@link Validators}, its
 *   mark and the ids it has seen. Any other listing refuses to be polled as `unsupported`.
 * - A listing the caller stops by a rule of its own: {@link Listing.until} hands each page's items
 *   to the rule, which answers `on` or `stop`, and the {@link Until} flow finds them
 *   {@link Sought}: whole, stopped by the rule, or cut before either at the most pages the caller
 *   reads.
 * - {@link Repository.file} reads a {@link File} on a branch with the {@link Revision} a write
 *   names to replace it, and {@link Repository.commitFiles} writes a {@link Change} of one file or
 *   several as one commit, each file made only where none is and replaced or removed only at the
 *   revision it names. A write is refused as `conflict` where the branch does not hold what it
 *   expects, as each forge tells by its own statuses, and nothing is written. A blob sha is the
 *   hash of what a file holds, so a file written back as it was has the sha it had: a caller that
 *   must tell each write from every other writes something new into each. A {@link Branch} is
 *   read or made from a commit's full sha, and a tree's {@link Entry}s are listed however deep. A
 *   file's content is sent as a `Secret` body, and no JSON of a file or a change shows it.
 * - {@link Repository.checks} lists a commit's {@link Check}s, GitHub's check runs and then its
 *   statuses, each read into one {@link CheckState} with the forge's own word kept beside it;
 *   {@link Repository.requiredChecks} reads what a branch {@link Required}, GitHub's branch
 *   protection and its rulesets together, each check once; and {@link Repository.keepComment}
 *   keeps a comment {@link On} an issue or a pull request up to date: the first that carries its
 *   marker, as an HTML comment, is edited in place or left as it is, and one is made where none is
 *   and the listing was read whole. A {@link Keeping} takes only an item the caller's own account
 *   wrote, as anyone who may comment may write the marker too, and keeps a pull request of a branch
 *   as well, through the pull requests' family.
 * - A repository lists and reads its {@link Tag}s, an annotated one followed to its commit by a
 *   {@link Tagging}, and its {@link Milestone}s; lists GitHub's and GitLab's {@link Deployment}s
 *   and a GitHub deployment's {@link DeploymentStatus}es, each state read into one
 *   {@link DeploymentState}; lists, reads, makes, sets and removes its CI {@link Variable}s, a
 *   value shown by its length alone and sent as a `Secret` body; starts a run, its failed jobs or
 *   one job again, an {@link Acting} that reads only whether the forge did it; hands a pull
 *   request to its merge queue or takes it out, a {@link Queueing}, through GitHub's GraphQL API
 *   or GitLab's merge trains, and lists the {@link QueueEntry}s that wait in a branch's queue,
 *   each read into one {@link QueueState}; and lists its security {@link Alert}s, GitHub's of one
 *   {@link AlertTool} at a time and GitLab's vulnerabilities through its GraphQL API, as one
 *   {@link Listing}, a secret's value never read into one. An owner lists its
 *   {@link OwnedRepository}s, each of one {@link Visibility}, through GitHub's and GitLab's GraphQL
 *   APIs a page at a time, its {@link Package}s and its {@link Activity}. A forge without a
 *   feature refuses it as `unsupported`, and a refusal a forge writes in a success's body is
 *   `declined`, or `rate_limited` where it is the rate limit's, which GitHub's GraphQL API answers
 *   with `200`, told by the error's type {@link GRAPHQL_RATE_LIMITED} where
 *   {@link GRAPHQL_RATE_LIMITED_AT} says.
 * - {@link Api.asking} makes the request of an endpoint no flow here is for, with the forge's
 *   headers and the token, at a path held below the API, so that no path a caller is handed leads
 *   the token elsewhere.
 * - {@link App} signs a GitHub App's JWT under RS256 through the crypto package's `Sign`; with it
 *   as the token, {@link Api.installation} looks the app's {@link Installation} up and
 *   {@link Api.installationToken} asks for an {@link InstallationToken}, narrowed by a
 *   {@link Narrowing}, which {@link InstallationToken.within} holds GitHub's answer to; and
 *   {@link Api.revokeInstallationToken} revokes the token with itself.
 * - The same kept for a program: {@link Api.minting} and {@link Minting.through} make the
 *   {@link InstallationTokens} a {@link Renewing} sender asks for a token each time the one it holds
 *   nears its end, or GitHub refuses it. The private key, the JWT and each token are shown by
 *   nothing, and go to the API's own host alone.
 * - {@link Review}, {@link CheckSuite} and {@link Comment} are the items the families and the
 *   webhook deliveries share, which `-pulls` and `-ci` list and `-events` reads.
 * - A webhook delivery, named by its headers and read from its body into these items, is
 *   `@nightworksio/lunarlight-forge-events`'s; the other families of calls are packages of their
 *   own too, `-pulls`, `-ci`, `-contents`, `-admin` and `-graphql`, each free functions over a
 *   {@link Repository}, an {@link Owner} or an {@link Api}.
 *
 * Every answer is read as strictly as the Rust crate reads it, and every time is a {@link Moment}
 * to the nanosecond. A refusal is a {@link ForgeError} of the kind it has in every language: a
 * rate limit reached is told from a token refused, with how long to wait where the forge says, and
 * what the forge said is kept with anything that reads as a credential withheld.
 */

export { Api, NewIssue, NewPull, NewRelease, PullEdit } from './api.ts';
export { Repository } from './repository.ts';
export { MOST_SAID } from './answer.ts';
export {
    APP_JWT_BACKDATED,
    APP_JWT_LASTS,
    App,
    Finding,
    Installation,
    InstallationToken,
    type Installed,
    MOST_APP_JWT,
    MOST_TOKEN_REPOSITORIES,
    Narrowing,
    Reached,
    Revoking,
} from './app.ts';
export { MOST_GITLAB_NAMES, MOST_NAME, MOST_NUMBER, MOST_PATH } from './names.ts';
export { Branch } from './branch.ts';
export {
    CHECK_KINDS,
    CHECK_STATES,
    Check,
    type CheckKind,
    type CheckState,
    Checking,
    type MergeMethod,
    Required,
    Requiring,
} from './check.ts';
export { CheckSuite } from './suite.ts';
export { REVIEW_STATES, Review, type ReviewState } from './review.ts';
export { type KeptAs, Keeping, Kept, On } from './keep.ts';
export {
    MOST_CHANGED,
    MOST_FILE_PATH,
    Change,
    Committed,
    Committing,
    File,
    Revision,
} from './files.ts';
export { ReadFile } from './reading.ts';
export { MovingFrom } from './swap.ts';
export { Author } from './author.ts';
export { InstallationTokens, Minting } from './minted.ts';
export { Fixed, Lent, type Now, RENEWED_BEFORE, Renewing, type Tokens } from './tokens.ts';
export { ENTRY_KINDS, Entry, type EntryKind } from './tree.ts';
export { type Context, ForgeError, KINDS, type Kind, says } from './error.ts';
export type { RepositoryInfo } from './info.ts';
export type { Properties } from './properties.ts';
export {
    AGENT,
    CODEBERG_API,
    FORGEJO_PAGE,
    FORGES,
    type Forge,
    GITHUB_API,
    GITHUB_MEDIA,
    GITHUB_VERSION,
    GITLAB_API,
    Limits,
    MOST_ANSWER_BYTES,
    MOST_ITEMS,
    MOST_PAGE,
    MOST_PAGES,
    type State,
    Token,
    type Which,
    forgeNamed,
    publicApi,
} from './forge.ts';
export { Acting, Create, Get } from './flow.ts';
export { Activity } from './activity.ts';
export {
    ALERT_STATES,
    ALERT_TOOLS,
    SEVERITIES,
    Alert,
    type AlertState,
    type AlertTool,
    type Severity,
} from './alert.ts';
export {
    DEPLOYMENT_STATES,
    Deployment,
    type DeploymentState,
    DeploymentStatus,
} from './deployment.ts';
export { Milestone } from './milestone.ts';
export { OWNER_KINDS, Owner, type OwnerKind } from './owner.ts';
export { Package } from './package.ts';
export { Queueing } from './queue.ts';
export { QUEUE_STATES, QueueEntry, type QueueState } from './queued.ts';
export { OwnedRepository, VISIBILITIES, type Visibility } from './owned.ts';
export { GRAPHQL_RATE_LIMITED, GRAPHQL_RATE_LIMITED_AT } from './graphql.ts';
export { type ObjectKind, Tag, type TagTarget, Tagging } from './tag.ts';
export { GITHUB_VARIABLES_PAGE, Making, Variable, VariableOptions } from './variable.ts';
export {
    type Flow,
    type HttpRequest,
    type HttpResponse,
    type Send,
    type Step,
    type Unanswered,
    Cursor,
    Polled,
    Validators,
    headerIn,
    repeats,
    unsent,
} from '@nightworksio/lunarlight-http';
export { Account, type Enterprise, Person } from './account.ts';
export { Comment, Commit, Issue, Release } from './items.ts';
export { PullRequest } from './pull.ts';
export { Listed, Listing } from './listing.ts';
export { Every, Judged, Poll } from './poll.ts';
export { type Go, Sought, Until } from './until.ts';
export { Moment } from './moment.ts';
export * from './dated.ts';
export * from './hosts.ts';
export * from './relisted.ts';
