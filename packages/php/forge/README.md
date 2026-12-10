# nightworksio/lunarlight-forge

GitHub's, GitLab's and Forgejo's REST APIs as requests and answers: issues,
pull requests, commits and releases read page by page, the issues, pull
requests, releases and comments a caller makes, the files on a branch,
read and written by compare-and-set, and what CI said of a commit, each
asked the same way of every forge
and answered with the same types. Nothing here sends a request:
each call is a flow that hands over the requests and reads the answers, so
any HTTP client sends them. It reads every answer as the Rust crate
`lunarlight-forge` does, and the shared vectors in `vectors/forge` hold both
to that. It needs `nightworksio/lunarlight-http`, `-json`, `-problem` and
`-secret`.

```php
use Lunarlight\Forge\Api;
use Lunarlight\Forge\NewIssue;
use Lunarlight\Forge\Token;
use Lunarlight\Forge\Which;
use Lunarlight\Http\Request;
use Lunarlight\Http\Response;
use Lunarlight\Secret\Secret;

$repository = Api::github()
    ->token(Token::access(Secret::named('GITHUB_TOKEN', $token)))
    ->repository('acme/app');
$send = function (Request $request): Response {
    // Send $request->method to $request->url with each of $request->headers,
    // their values ->expose()d, and $request->exposedBody(); read at most
    // $request->mostBytes of the answer, and hand back a null body where it
    // is longer.
};
$open = $repository->issues(Which::Open)->run($send);   // ?Listed<Issue>
$made = $repository->openIssue(new NewIssue('It broke')->body('Here is how.'))->run($send);
```

- Each call is a `Lunarlight\Http\Flow`, the conversation the http package
  holds as values: `run` sends its requests through the caller's callable,
  and `Lunarlight\Http\Flows::run` or `start` and `answer` drive it as
  well. Its `Request`, its `Step`s and the `Link` a listing follows are the
  http package's.
- `Api` is GitHub's, GitLab.com's or Codeberg's API, or any other at the
  `https` base `Api::at` is given, kept as written; `Api::atAllowingHttp`
  takes plain `http` too, for a forge on a network the caller trusts. A
  `Token` goes with every request, as the bearer token GitHub and GitLab
  take, as Forgejo's `token`, or as GitLab's `JOB-TOKEN` for a CI job's own,
  and a request says it is sent by `lunarlight-forge` unless the caller
  names another. A repository is named by its path, each name one segment of
  the URL, and a GitLab project by its number too, with `project`.
- A listing reads page after page by the `Link` each page names its next
  by, and by the page's number where a forge sends none, up to its `Limits`;
  `Listed::whole()` says whether it read every item. A next page outside the
  API it was asked of, where the token would go along, is refused as
  `elsewhere`. GitHub's and Forgejo's pull requests are left out of their
  issues. A single item the forge has not, or does not show the token, is
  null.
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
  through its Git data API, which compares each at the branch's head and
  moves the branch on from that head alone. A blob sha is the hash of what
  a file holds, so a file written back as it was has the sha it had: a
  caller that must tell each write from every other writes something new
  into each. `branch` reads a `Branch`, `createBranch` makes one from a
  commit's full sha, and `tree` lists a tree's `Entry`s however deep. A
  file's content is sent as a `Secret` body, and no dump shows it.
- `checks` lists a commit's `Check`s, GitHub's check runs and then its
  statuses, each read into one `CheckState` with the forge's own word kept
  in `said()`; `requiredChecks` reads what a branch `Required`, GitHub's
  branch protection and its rulesets together, each check once; and
  `keepComment` keeps a comment `On` an issue or a pull request up to date:
  the first that its author, the caller's own account, wrote and that
  carries its marker, as an HTML comment, is edited in place or left as it
  is, and one is made where none is within the listing's limits. Anyone who
  may comment may write the marker too, so a comment of anyone else is
  passed over and never edited.
- `Delivery::fromHeaders` tells which forge sent a webhook delivery and
  which `EventKind` it is, by `X-Forgejo-Event`, `X-Gitea-Event`,
  `X-Gitlab-Event` and `X-GitHub-Event` in that order, as Forgejo and Gitea
  send GitHub's header too and Forgejo Gitea's; `Delivery::fromForge` reads
  one forge's alone. It takes the headers as the webhook package's
  `Verifier` does, each value or list of values by its name. GitLab's `Push
  Hook` and `Tag Push Hook` are both a push. `read` reads its body within
  `EventLimits` into a `Push`, with its reference, the commits before and
  after, its `PushedCommit`s, every path they changed and whether the forge
  cut the list short (GitHub lists at most `EventLimits::GITHUB_PUSHED` and
  says nothing of the rest; GitLab and Forgejo say how many were pushed), a
  `ReleaseEvent`, a `PullEvent` or a `WorkflowRun`, each action read into
  one with the forge's own word kept in `said()`; an event of no kind read
  is null, its body unread. Whether the delivery came from its forge is the
  webhook package's to verify, by the scheme of the forge its headers name
  (`github`, `gitlab` or `forgejo_gitea`), before its body is read; a
  header names a forge only once that holds.
- A refusal is a `ForgeError` with the `kind()` it has in every language,
  and `reason()` as a `Kind`: a rate limit reached is told from a token
  refused, with how long to wait where the forge says, by its
  `Retry-After`, its reset, or on GitHub its message, and what the forge said
  is kept, a sentence or two, with anything that reads as a credential
  withheld. `explain()` makes it a `Problem`.

Every answer is read as strictly as the Rust crate reads it: a member it
reads written twice, of another type, or `null` where none may be, is
`malformed`. Every time is a `Moment`, to the nanosecond, read from RFC 3339
and its annotations by the http package's `Timestamp` and written back in
UTC; `toDateTime()` gives it to the
microsecond, the most a `DateTimeImmutable` holds, and leaves the rest of
the second out. A number past 2^53 − 1 (`Repository::MOST_NUMBER`), which
not every language holds exactly, is `malformed` in an answer and refused
when asked for: an issue's, a pull request's or a label's as `bad_name`, as
one less than none is, and a GitLab project's as `bad_repository`. A token
is a `Secret`, and every header a `SecretText`, so a request, an `Api` and a
dump of either show it redacted. This package is PHP alone: it reads a few
kilobytes of JSON for each request, which crossing into an extension would
cost more than.

## Lunarlight

One of [Lunarlight](../../../README.md)'s independent components: take it
alone. It is source-available under the
[Hippocratic License 3.0](../../../LICENSE.md), which is not an open-source
licence; [NOTICE.md](../../../NOTICE.md) says why.
