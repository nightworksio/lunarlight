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
 *   issues and pull requests, publishes releases and comments.
 * - Each of those is a {@link Flow} of the http package, here as there: it hands over each request
 *   and reads each answer, so the caller sends them with any client, in Node, in a Worker or in a
 *   test. Its `run`, or {@link run}, drives one with a function that sends a request.
 * - A listing reads page after page, by the `Link` each page names its next by, and refuses a next
 *   page outside the API it was asked of, where its token would go along, as `elsewhere`.
 *
 * Every answer is read as strictly as the Rust crate reads it, and every time is a {@link Moment}
 * to the nanosecond. A refusal is a {@link ForgeError} of the kind it has in every language: a
 * rate limit reached is told from a token refused, with how long to wait where the forge says, and
 * what the forge said is kept with anything that reads as a credential withheld.
 */

export {
    MOST_GITLAB_NAMES,
    MOST_NAME,
    MOST_NUMBER,
    MOST_PATH,
    Api,
    NewIssue,
    NewPull,
    NewRelease,
    Repository,
} from './api.ts';
export { MOST_SAID } from './answer.ts';
export { type Context, ForgeError, KINDS, type Kind } from './error.ts';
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
    MOST_ANSWER,
    MOST_ITEMS,
    MOST_PAGE,
    MOST_PAGES,
    type State,
    Token,
    type Which,
    forgeNamed,
    publicApi,
} from './forge.ts';
export { Create, Get } from './flow.ts';
export {
    type Flow,
    type HttpRequest,
    type HttpResponse,
    type Send,
    type Step,
    type Unanswered,
    headerIn,
    repeats,
    run,
    unsent,
} from '@nightworksio/lunarlight-http';
export { Account, Person } from './account.ts';
export { Comment, Commit, Issue, Release } from './items.ts';
export { PullRequest } from './pull.ts';
export { Listed, Listing } from './listing.ts';
export { Moment } from './moment.ts';
