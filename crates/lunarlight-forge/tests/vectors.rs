//! The shared vectors of `vectors/forge/`, run through this crate.
//!
//! # The shape of a vector
//!
//! A case's kind is told by its first directory. Every kind's `input` but
//! `event/…`'s and `host/…`'s has `forge`, `github`, `gitlab` or
//! `forgejo`, and may have `api`, the base of its API, which is the
//! forge's public one where it is left out, and `http`, `true` where the
//! base may be plain `http` to any host.
//!
//! - `repository/…`: `input` adds `path`, or `project`, a GitLab project's
//!   number. `expect` is `{ "ok": { "url" } }`, the URL of the repository's
//!   API.
//! - `request/…`: `input` adds `call`, and may have `repository`, which is
//!   `acme/app` where it is left out, or `project`, a GitLab project's
//!   number, `token`, `{ "access" }` or
//!   `{ "job" }` with the token's text, `agent`, who the requests say ask,
//!   and `page`, how many items a page asks for. `expect` is `{ "ok": {
//!   "method", "url", "headers", "body" } }`: the first request of the
//!   call, its headers as `Name: value` in order, the token in full, and
//!   its body as the JSON it holds or `null`. Two bodies are the same where
//!   they say the same. An `agent` that cannot be written as one header is
//!   refused by the kind of `lunarlight-http`'s `HeaderError` and the byte
//!   it is at, `at`, as `http`'s `call/request/` vectors write one: the
//!   crate holds the request as one no client sends, and every other
//!   language refuses it as it is made.
//! - `answer/…`: `input` adds `call` and the answer to its first request:
//!   `status`, `headers`, `[name, value]` pairs, and `body`, a text, or
//!   `null` where it is longer than the request reads. `expect` is `{ "ok":
//!   <found> }`: an item, or `null` where there is none.
//! - `pages/…`: `input` adds `call`, a listing's, and `answers`, each `{
//!   "status", "body" }` with any `link`, its `Link`, and any `headers`,
//!   `[name, value]` pairs, and may have `page`,
//!   `items` and `pages`, the limits, and `stop_outside`, `true` where a
//!   next page outside the API ends the listing as one not whole. `expect` is `{ "ok": { "found",
//!   "whole", "asked" } }`: the number of each issue or pull request, the
//!   sha of each commit or the tag of each release found, or `null` where
//!   the repository is not there; whether that is all the forge lists, or
//!   `null` where the repository is not there; and
//!   the URL of every page asked for, which for a GraphQL connection is its
//!   endpoint each time.
//! - `poll/…`: a listing read back by a poll. `input` adds `call`, a
//!   listing's, of issues, pull requests, commits, releases, tags,
//!   packages, an owner's activity, alerts, CI runs, Forgejo's tasks,
//!   GitHub's check suites or a commit's statuses, the last four named in
//!   `vectors/ci.rs`, `cursor`, what the poll before left: `{ "etag",
//!   "last_modified", "mark", "seen" }`, each validator `null` where there
//!   is none, the mark an RFC 3339 time or `null`, and the ids seen, newest
//!   first, `most_pages`, the most pages the poll reads, `every`, which may
//!   be left out, `true` where the poll hands back every item the pages it
//!   read listed, `stop_outside` as in `pages/…`, and `answers`, as in
//!   `pages/…`, each with any `headers` too. `expect` is `{ "ok": { "found", "cut", "changed", "cursor",
//!   "asked", "conditional" } }`: what the poll before had not read,
//!   written as in `pages/…`, or where `every`, each item listed as
//!   `[item, fresh]`, as often as it was listed, whether the
//!   read was cut, whether the listing changed, and the cursor the next
//!   poll reads with, its mark in nanoseconds since 1970 in decimal, each
//!   but `asked` and `conditional` `null` where the repository is not
//!   there; the URL of every page asked for, which for GitLab's alerts is
//!   its GraphQL endpoint each time; and the headers the first page is
//!   asked only for a change with, `[name, value]` pairs. An activity, an
//!   alert and a package are found written whole, as in `pages/…`.
//! - `until/…`: a listing read until the caller's rule stops it. `input`
//!   adds `call`, a listing's, as `poll/…` has one, `most_pages`, the most
//!   pages it reads, `rule`, what the rule answers of each page in turn,
//!   `on` or `stop`, and `on` of each page past its end, `stop_outside` as
//!   in `pages/…`, and `answers`, as in `pages/…`. `expect` is `{ "ok": {
//!   "found", "handed", "whole", "stopped", "cut", "asked" } }`: the items
//!   of every page read, written as in `pages/…`, how many each page handed
//!   the rule, whether the items are all the forge lists, whether the rule
//!   stopped the read, and whether it was cut before either, each but
//!   `handed` and `asked` `null` where the repository is not there; and
//!   the URL of every page asked for.
//! - `flow/…`: `input` adds `call`, and `answers`, each `{ "status",
//!   "headers", "body" }`, `headers` as in `answer/…`, handed to the call's
//!   requests in turn, and may have the limits `pages/…` has. `expect` is
//!   `{ "ok": { "found", "asked" } }`: what it found, written as in
//!   `answer/…`, and every request it asked for,
//!   each `{ "method", "url", "body" }` as in `request/…`. A request may
//!   add `headers`, every header it was asked with, in order, each `[name,
//!   value]`, the token in full; a runner writes them where the case does,
//!   and compares them there, and leaves them out of every other request.
//! - `event/…`: a webhook delivery. `input` has `headers`, `[name, value]`
//!   pairs, and `body`, a text, and may have `forge`, which reads the
//!   headers as that forge's alone, and `bytes`, `commits` and
//!   `github_pushed`, the limits. `expect` is `{ "ok": { "forge", "name",
//!   "kind", "event" } }`: the forge and the event's name the headers say,
//!   the kind it is read as, and the event, or `null` where it is of no
//!   kind read.
//! - `host/…`: a forge's host read into its API. `input` has `host`, a
//!   host's name, which asks the forge it is; `forge` and `host`, which ask
//!   the API that forge answers at on that host; `forge` and `root`, the
//!   URL its web pages are below, which may have a path, which ask the API
//!   of that instance; or `forge` and `api`,
//!   which ask whether that API is a server of its own rather than the
//!   forge's public instance, and the host of the container registry beside
//!   it. `expect` is `{ "ok": { "forge", "api", "server", "registry" } }`,
//!   each `null` where the input does not ask it, `forge` also where the
//!   host is of no forge known, and `registry` where the API does not tell
//!   it.
//!
//! A `call` is an object of one key:
//!
//! - `issues` `{ "which", "since", "without_confidential" }`, `pulls` `{
//!   "which" }`, `which` `open` or `all`, `since` a time and
//!   `without_confidential` `true` where GitLab's confidential issues are
//!   left out; `commits` `{ "reference" }`;
//!   `releases` `{}`. Each key inside may be left out.
//! - `issue`, `pull`: a number. `commit`: a sha. `release`: a tag.
//! - `open_issue` `{ "title", "body", "labels", "label_ids" }`; `open_pull` `{ "title",
//!   "head", "base", "body", "draft" }`; `publish` `{ "tag", "target",
//!   "name", "body", "draft", "prerelease" }`; `comment_on_issue` and
//!   `comment_on_pull` `{ "number", "body" }`; `edit_pull` `{ "number",
//!   "title", "body", "base" }`, each part but `number` left out where it
//!   is left as it is; `close_pull`: a number.
//! - `last_commit` `{ "reference", "path" }`, which finds a commit as
//!   `commit` does, or `null`.
//! - `file` `{ "branch", "path" }`; `texts`: files, each `{ "reference",
//!   "path" }`, which find the base64 of each file's bytes, or `null`;
//!   `branch` and `delete_branch`: a name;
//!   `create_branch` `{ "name", "from" }`; `move_branch` `{ "name", "to",
//!   "force" }`, `force` `true` where the branch is moved wherever it is,
//!   which may be left out; `move_branch_from` `{ "name", "from", "to" }`,
//!   finding the commit as `commit_files` does; `tree` `{ "reference", "path" }`, `path` left
//!   out for the root.
//! - `commit_files` `{ "branch", "message", "files", "author", "committer"
//!   }`, the last two `{ "name", "email" }` where the commit names one, each file `{
//!   "create" }`, `{ "update", "revision" }` or `{ "delete", "revision" }`
//!   with its path, and what it holds as `content`, a text, or `base64`;
//!   `commit_files_graphed` the same; `create_orphan_branch` and
//!   `ensure_orphan_branch` the same, its `branch` the one it makes.
//! - `commit_files_from` `{ "head", "change" }`: the commit the caller read
//!   the branch at, and the change as `commit_files` takes one.
//! - `commit_at` and `replace_tree` `{ "branch", "head", "message",
//!   "files", "author", "committer" }`, the last two as `commit_files` has
//!   them: the commit the caller read the branch at, and each file `{
//!   "path" }` with what it holds as `content`, a text, or `base64`, or with
//!   neither where it is to be gone;
//! - `write_files` `{ "branch", "message", "files" }`, each file `{ "path"
//!   }` in the order it is read, with what the caller's function answers
//!   for it: `hold`, a text it should hold; `remove: true`; `fail`, the
//!   error it fails with; or none of them, which leaves it be. It finds `{
//!   "commits" }`, the sha of each commit, or `{ "failed": { "error",
//!   "path", "said", "commits" } }`: the kind, `wanted` where the function
//!   failed, the file it is of, what the function said, and the commits
//!   made before it.
//! - `checks`: a commit's sha; `required_checks`: a branch's name;
//!   `keep_comment` `{ "issue" }` or `{ "pull" }` with its number, and `{
//!   "by", "marker", "body" }`, `by` the login of its author.
//! - `tags` `{}` and `tags_newest_first` `{}`; `tag`: a name; `complete_tag` `{}`: the first tag of the
//!   listing, completed, or as it is where nothing is missing, the
//!   listing's requests the first asked; `confirm_tag` `{}`: the same,
//!   confirmed; `milestones` `{ "which" }`; `milestone`:
//!   a number; `deployments` `{ "environment" }`; `deployment_statuses`: a
//!   deployment's id.
//! - `variables` `{}`; `variable` and `delete_variable`: a name;
//!   `create_variable` and `update_variable` `{ "name", "value", "masked",
//!   "raw", "protected" }`, each flag `true` where GitLab is asked to keep
//!   the variable so, which may be left out.
//! - `rerun`, `rerun_failed`: a run's id; `rerun_job`: a job's id;
//!   `enqueue` `{ "number", "head" }`; `dequeue`: a number; `queue`: a
//!   branch's name.
//! - `alerts` `{ "tool", "which" }`, `tool` an alert tool's name, every
//!   tool where it is left out.
//! - `packages` `{ "organization", "user", "kind" }`, a GitLab project's
//!   own where it names neither owner; `package_versions` `{
//!   "organization", "user", "kind", "name", "newest_first" }`,
//!   `newest_first` `true` where the caller says they are the newest first,
//!   which may be left out; `activity` `{
//!   "organization", "user" }`; `repositories` `{ "organization", "user",
//!   "subgroups" }`, `subgroups` `true` where a GitLab group's subgroups
//!   are listed too, which may be left out. An owner is an organization or
//!   a user, the other left out.
//!
//! A call past these is a family's, and the file of its family says its
//! input and how what it finds is written: `vectors/core.rs` for paging,
//! GraphQL, hosts and tags, `vectors/pulls.rs` for pull requests and the
//! merge queue, `vectors/ci.rs` for CI, commits and compares,
//! `vectors/contents.rs` for a repository's contents, and
//! `vectors/admin.rs` for administration and owners.
//!
//! An item is written as JSON, each time as RFC 3339 in UTC or `null`:
//!
//! - an account: `{ "login", "bot" }`;
//! - an issue: `{ "number", "title", "body", "state", "author", "labels",
//!   "url", "created", "updated", "closed", "confidential", "reason" }`;
//! - a pull request: `{ "number", "title", "body", "state", "draft",
//!   "author", "base", "head", "head_sha", "merged_by", "labels", "url",
//!   "created", "updated", "merged", "closed" }`;
//! - a commit: `{ "sha", "message", "author", "committer", "login",
//!   "parents", "url" }`, each person `{ "name", "email", "at" }`;
//! - a release: `{ "tag", "name", "body", "draft", "prerelease",
//!   "upcoming", "url", "created", "published" }`;
//! - a comment: `{ "id", "body", "author", "url", "created" }`;
//! - a file: `{ "path", "sha", "revision", "base64" }`, its bytes as
//!   base64; a commit a change made: `{ "commit" }`; a branch: `{ "name",
//!   "sha", "protected" }`; a branch ensured: `{ "there" }`, the branch,
//!   or `{ "made" }`, the commit it was made with; an entry of a tree, among the `found` of
//!   `pages/…`: `{ "path", "sha", "kind" }`; a check, there too: `{
//!   "name", "kind", "state", "said", "url", "description",
//!   "allowed_to_fail" }`; what a branch requires: `{ "checks", "pipeline"
//!   }`; and a comment kept: `{ "kept", "comment" }`, `kept` `made`,
//!   `edited` or `unchanged`.
//! - a tag: `{ "name", "target", "message", "created", "committed",
//!   "object", "unconfirmed" }`, `target` `{ "kind", "id" }`, `kind` `commit`, `blob`,
//!   `tree`, `tag`, or `null` where the forge does not say; a milestone: `{
//!   "number", "id", "group", "title", "description", "state", "due",
//!   "open_issues", "closed_issues", "url", "created", "updated", "closed"
//!   }`, `due` a date as `YYYY-MM-DD`;
//! - a deployment: `{ "id", "environment", "production", "tier", "ref",
//!   "sha", "short_sha", "commit_title", "task", "description", "creator", "state", "said", "environment_url",
//!   "log_url", "created", "updated" }`; a deployment's status: `{ "id",
//!   "state", "said", "description", "environment_url", "log_url",
//!   "creator", "created" }`;
//! - a variable: `{ "name", "value", "created", "updated" }`;
//! - an alert: `{ "tool", "number", "state", "said", "severity", "rule",
//!   "summary", "package", "ecosystem", "path", "resolution", "url",
//!   "repository", "created", "confirmed", "updated", "closed" }`;
//! - a package: `{ "id", "name", "kind", "version", "tags", "repository",
//!   "repository_id", "linked", "visibility", "url", "created",
//!   "updated" }`, `linked` the repository as an event's `source` is; an
//!   owner's activity: `{ "id", "said", "action", "actor", "repository",
//!   "repository_id", "ref", "ref_kind", "created" }`; an owner's
//!   repository: `{ "id", "name", "path", "description", "url",
//!   "visibility", "archived", "fork", "default_branch", "topics",
//!   "properties", "template", "language", "created", "updated",
//!   "pushed" }`, `properties` as a `source` writes them; and an
//!   entry of a merge queue: `{ "number", "state", "said", "position",
//!   "queued", "estimate", "by", "head", "url" }`, `estimate` in whole
//!   seconds and `by` an account.
//!
//! Each of these listings finds its items written whole among the `found`
//! of `pages/…`. A write that reads only whether the forge did it, a
//! variable's, a run started again or a pull request queued, finds `null`.
//!
//! An event is written as JSON too, its `source` the repository as the
//! delivery describes it: `{ "id", "name", "title", "path", "url",
//! "visibility", "topics", "properties", "archived", "fork", "template",
//! "language" }`, `properties` an object of each property's values by its
//! name, and each but the names and the path `null` where the forge does not
//! say:
//!
//! - a push: `{ "repository", "source", "ref", "branch", "tag", "before",
//!   "after", "created", "deleted", "commits", "paths", "total",
//!   "cut_short" }`, each commit `{ "commit", "added", "modified", "removed" }`, `commit`
//!   written as a commit is;
//! - a release's: `{ "repository", "source", "action", "said", "release" }`;
//! - a pull request's: `{ "repository", "source", "action", "said",
//!   "before", "pull", "actor", "reason", "reviewers", "requested_teams",
//!   "merge_state" }`, the reviewers and the teams as `pull_detailed` writes
//!   them;
//! - a workflow run: `{ "repository", "source", "id", "number", "attempt",
//!   "workflow", "event", "reference", "sha", "state", "said", "url",
//!   "title", "changed", "stopped", "actor" }`;
//! - an issue's: `{ "repository", "source", "action", "said", "issue" }`;
//! - a reference made: `{ "repository", "source", "said", "branch", "tag" }`;
//! - a package's: `{ "source", "said", "name", "kind", "version", "url" }`,
//!   `source` `null` where it is linked to no repository;
//! - a repository's: `{ "repository", "source", "said" }`;
//! - an installation's repositories: `{ "installation", "said", "added",
//!   "removed" }`, `installation` written as `app/flow/…` finds one, and
//!   each repository as a `source` is;
//! - a milestone's: `{ "source", "action", "said", "actor", "milestone" }`,
//!   and an alert's, which adds `project` and has `alert`, `source` `null`
//!   where the forge describes no repository;
//! - a deployment's: `{ "repository", "source", "said", "actor",
//!   "deployment", "status", "state", "changed" }`;
//! - a check's: `{ "repository", "source", "said", "actor", "check", "sha",
//!   "changed", "branches", "branches_cut_short" }`, `check` with its `id`
//!   and `branches` `null` where the forge names none; and a check suite's, with `suite`;
//! - a review's: `{ "repository", "source", "said", "actor", "action",
//!   "review", "body", "url", "pull" }`;
//! - a comment's: `{ "repository", "source", "said", "actor", "action",
//!   "comment", "confidential", "on", "number", "title", "target_url",
//!   "sha" }`, `comment` with when it was `updated` and whether a `system`
//!   wrote it;
//! - a merge group's: `{ "repository", "source", "said", "actor",
//!   "head_sha", "head_ref", "base_sha", "base", "reason" }`.
//!
//! `app/…` is a GitHub App's, in four kinds, each told by its second
//! directory:
//!
//! - `app/jwt/…`: `input` is `{ "issuer", "at", "lasts", "key" }`, the
//!   time RFC 3339, `lasts` the seconds its JWT lasts, which may be left
//!   out, and `key` `{ "pkcs1" }`, the app's private key as the base64 of
//!   its PKCS#1 DER, what GitHub's PEM holds. `expect` is `{ "ok": {
//!   "signing_input", "jwt" } }`. The key is that of RFC 7515's appendix
//!   A.2, and each signature a vector expects was made by OpenSSL.
//! - `app/request/…` and `app/flow/…`: as `request/…` and `flow/…`, with
//!   one of the calls below. A token is found as `{ "token", "expires",
//!   "permissions", "selection", "repositories", "within" }`, `permissions`
//!   an object of each level by its name, each repository `{ "id", "name",
//!   "full_name" }`, or `null` where the answer names none, and `within`
//!   whether it reaches no more than the call asked for. An installation is
//!   found as `{ "id", "app", "slug", "client_id", "account",
//!   "enterprise", "target", "selection", "permissions", "suspended" }`,
//!   `enterprise` `{ "id", "slug", "name" }` or `null`, or `null` where it
//!   is not there. Revoking a token finds `null`.
//! - `app/minted/…`: the source of tokens a renewing client asks. `input`
//!   is `{ "issuer", "at", "key", "minting", "answers" }`, the first three
//!   as in `app/jwt/…`, `minting` `{ "installed", "repositories",
//!   "permissions", "times" }`, `installed` as the call `installation`
//!   takes it, the next two as `installation_token` does and `times` how
//!   often the source is asked, and `answers` as in `flow/…`. `expect` is
//!   `{ "ok": { "lent", "asked" } }`: for each asking `{ "token", "ends"
//!   }`, or `{ "error" }`, a kind; and each request as `flow/…` writes one,
//!   with `by` beside: `app` where it carries the app's JWT of `at`, and
//!   otherwise the token it carries.
//!
//! The calls of an app are `installation`, an object of one key: `id`, a
//! number, `repository`, a path, `organization`, `user` or `owner`, a login;
//! `installation_token` `{ "installation", "repositories",
//! "repository_ids", "permissions" }`, the last a list of `[name, level]`
//! pairs, each but the first left out where it names none; and
//! `revoke_installation_token` `{}`.
//!
//! A token a secret scanner would read as a credential, and every JWT, has
//! a seam in it, `<>`, which is removed from every string before the case
//! is run.
//!
//! A number, of a `call` or a `project`, is a whole number of none or more,
//! as this crate takes one, and one past `MOST_NUMBER`, 2^53 − 1, is
//! refused. The TypeScript package also refuses a number less than
//! none, or a fraction, as `bad_name` (`bad_repository` for a project), and
//! no vector holds one: this crate cannot be asked for it.
//!
//! An answer of `answer/…`, and each of `flow/…`'s `answers`, may name
//! `most_bytes`, the most bytes of its body that are read: a body longer
//! than that is not kept, as a client that reads within that limit drops
//! it. A body of `null` is one longer than a limit the case does not name.
//!
//! An error is `{ "error" }`, its kind, as `Kind::name` writes it; for
//! an answer longer than is read where the limit is named, `most_bytes`
//! too: the most bytes of it that were read; for a conflict that names the
//! file a write found other than it expected, `path`, the file's; for an
//! answer that is not the JSON it should be, `detail` where the case is of
//! it, the member that did not read, or `none` where no one member is at
//! fault; and where the forge said why it refused, `said`, what it said as a refusal
//! keeps it, anything that reads as a credential withheld.

#[cfg(test)]
#[path = "vectors/admin.rs"]
mod admin;

#[cfg(test)]
#[path = "vectors/app.rs"]
mod app;

#[cfg(test)]
#[path = "vectors/call.rs"]
mod call;

#[cfg(test)]
#[path = "vectors/ci.rs"]
mod ci;

#[cfg(test)]
#[path = "vectors/contents.rs"]
mod contents;

#[cfg(test)]
#[path = "vectors/core.rs"]
mod forge_core;

#[cfg(test)]
#[path = "vectors/event.rs"]
mod event;

#[cfg(test)]
#[path = "vectors/item.rs"]
mod item;

#[cfg(test)]
#[path = "vectors/poll.rs"]
mod poll;

#[cfg(test)]
#[path = "vectors/pulls.rs"]
mod pulls;

#[cfg(test)]
#[path = "vectors/rest.rs"]
mod rest;

#[cfg(test)]
#[path = "vectors/until.rs"]
mod until;

#[cfg(test)]
mod runner {
    use lunarlight_forge::{Api, Error, Forge, Limits, Repository, Token};
    use lunarlight_http::{Headers, Response};
    use lunarlight_secret::Secret;
    use lunarlight_testkit::vectors::{Vector, without_seams};
    use serde::Deserialize;
    use serde_json::{Value as Json, json};

    use crate::app::{MintedOf, jwt, minted};
    use crate::call::{Call, asked_json, flow, url};
    use crate::event::event;

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    pub(crate) struct Input {
        pub(crate) forge: Option<String>,
        pub(crate) api: Option<String>,
        pub(crate) host: Option<String>,
        pub(crate) root: Option<String>,
        #[serde(default)]
        http: bool,
        path: Option<String>,
        project: Option<u64>,
        repository: Option<String>,
        token: Option<Given>,
        agent: Option<String>,
        page: Option<usize>,
        items: Option<usize>,
        pages: Option<usize>,
        #[serde(default)]
        stop_outside: bool,
        call: Option<Call>,
        status: Option<u16>,
        #[serde(default)]
        pub(crate) headers: Vec<(String, String)>,
        pub(crate) body: Option<String>,
        most_bytes: Option<usize>,
        answers: Option<Vec<Page>>,
        cursor: Option<lunarlight_testkit::vectors::PollCursor>,
        most_pages: Option<usize>,
        #[serde(default)]
        every: bool,
        rule: Option<Vec<String>>,
        pub(crate) bytes: Option<usize>,
        pub(crate) commits: Option<usize>,
        pub(crate) github_pushed: Option<usize>,
        pub(crate) issuer: Option<String>,
        pub(crate) at: Option<String>,
        pub(crate) lasts: Option<u64>,
        pub(crate) key: Option<Keyed>,
        pub(crate) minting: Option<MintedOf>,
    }

    impl Input {
        /// Its answers, in turn.
        pub(crate) fn responses(&mut self) -> Vec<Response> {
            linked(self.answers.take().unwrap_or_default())
        }
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    pub(crate) struct Keyed {
        pub(crate) pkcs1: String,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields, rename_all = "lowercase")]
    enum Given {
        Access(String),
        Job(String),
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Page {
        status: u16,
        link: Option<String>,
        #[serde(default)]
        headers: Vec<(String, String)>,
        body: Option<String>,
        most_bytes: Option<usize>,
    }

    /// The answer `status` with `headers` and `body`, read within `most`
    /// bytes where the case names them; one whose body is `null` was
    /// longer than a limit the case does not name.
    fn answered(
        status: u16,
        headers: Headers,
        body: Option<String>,
        most: Option<usize>,
    ) -> Response {
        let Some(body) = body else {
            let mut unkept = Response::new(status, headers, "");
            unkept.body = None;
            return unkept;
        };
        let whole = Response::new(status, headers, body);
        match most {
            Some(most) => whole.within(most),
            None => whole,
        }
    }

    /// The answers of a listing's pages: each with its `Link`, where it
    /// has one, after its other headers.
    fn linked(answers: Vec<Page>) -> Vec<Response> {
        answers
            .into_iter()
            .map(|page| {
                let mut headers = page.headers;
                headers.extend(page.link.map(|link| ("Link".to_owned(), link)));
                Response::new(page.status, Headers::received(headers), page.body.unwrap())
            })
            .collect()
    }

    fn api(input: &Input) -> Result<Api, Error> {
        let forge = Forge::named(input.forge.as_deref().unwrap()).unwrap();
        let mut api = match &input.api {
            Some(base) if input.http => Api::at_allowing_http(forge, base)?,
            Some(base) => Api::at(forge, base)?,
            None => match forge {
                Forge::GitHub => Api::github(),
                Forge::GitLab => Api::gitlab(),
                Forge::Forgejo => Api::codeberg(),
            },
        };
        let mut limits = Limits::default();
        if let Some(page) = input.page {
            limits = limits.page(page);
        }
        if let Some(items) = input.items {
            limits = limits.items(items);
        }
        if let Some(pages) = input.pages {
            limits = limits.pages(pages);
        }
        if input.stop_outside {
            limits = limits.stop_outside();
        }
        api = api.limits(limits);
        if let Some(agent) = &input.agent {
            api = api.identified(agent);
        }
        Ok(match &input.token {
            Some(Given::Access(token)) => api.token(Token::Access(Secret::new(token.clone())))?,
            Some(Given::Job(token)) => api.token(Token::Job(Secret::new(token.clone())))?,
            None => api,
        })
    }

    fn repository(input: &Input) -> Result<Repository, Error> {
        match input.project {
            Some(id) => api(input)?.project(id),
            None => api(input)?.repository(input.repository.as_deref().unwrap_or("acme/app")),
        }
    }

    /// Why a case is refused: by the crate, or for a header of the request
    /// it made that no client sends.
    type Refused = lunarlight_testkit::vectors::Refused<Error>;

    fn answer(case: &str, input: Input) -> Result<Json, Refused> {
        let mut kinds = case.split('/');
        let kind = match kinds.next() {
            // A GitHub App's cases are told by their second directory.
            Some("app") => match kinds.next() {
                Some("jwt") => return Ok(jwt(input)?),
                Some("minted") => return Ok(minted(input)?),
                Some(kind @ ("request" | "flow")) => Some(kind),
                _ => panic!("{case}: no such kind of case"),
            },
            kind => kind,
        };
        match kind {
            Some("repository") => {
                let repository = match input.project {
                    Some(id) => api(&input)?.project(id)?,
                    None => api(&input)?.repository(input.path.as_deref().unwrap())?,
                };
                Ok(json!({ "url": repository.url() }))
            }
            Some("request") => {
                let repository = repository(&input)?;
                let request = Refused::sendable(flow(&repository, input.call.unwrap())?.first())?;
                let headers: Vec<String> = request
                    .headers
                    .iter()
                    .map(|(name, value)| format!("{name}: {}", value.expose().as_str()))
                    .collect();
                let body: Json = match request.body.as_slice() {
                    [] => Json::Null,
                    body => serde_json::from_slice(body).unwrap(),
                };
                Ok(json!({
                    "method": request.method.as_str(), "url": url(&request),
                    "headers": headers, "body": body,
                }))
            }
            Some("answer") => {
                let repository = repository(&input)?;
                let headers = Headers::received(input.headers.clone());
                let response = answered(
                    input.status.unwrap(),
                    headers,
                    input.body.clone(),
                    input.most_bytes,
                );
                Ok(flow(&repository, input.call.unwrap())?
                    .driven(vec![response])
                    .0?)
            }
            Some("pages") => {
                let repository = repository(&input)?;
                let answers = linked(input.answers.unwrap());
                let (found, asked) = flow(&repository, input.call.unwrap())?.driven(answers);
                let mut found = found?;
                found["asked"] = json!(asked.iter().map(url).collect::<Vec<_>>());
                Ok(found)
            }
            Some("flow") => {
                let repository = repository(&input)?;
                let answers = input
                    .answers
                    .unwrap()
                    .into_iter()
                    .map(|page| {
                        let headers = Headers::received(page.headers);
                        answered(page.status, headers, page.body, page.most_bytes)
                    })
                    .collect();
                let (found, asked) = flow(&repository, input.call.unwrap())?.driven(answers);
                Ok(
                    json!({ "found": found?, "asked": asked.iter().map(asked_json).collect::<Vec<_>>() }),
                )
            }
            Some("poll") => {
                let repository = repository(&input)?;
                let answers = linked(input.answers.unwrap());
                let before = input.cursor.as_ref().unwrap();
                let call = input.call.unwrap();
                let reading = crate::poll::Reading {
                    before,
                    most: input.most_pages.unwrap(),
                    every: input.every,
                };
                Ok(crate::poll::answer(&repository, call, &reading, answers)?)
            }
            Some("until") => {
                let repository = repository(&input)?;
                let answers = linked(input.answers.unwrap());
                let most = input.most_pages.unwrap();
                let answered = input.rule.unwrap_or_default();
                Ok(crate::until::answer(
                    &repository,
                    input.call.unwrap(),
                    most,
                    &answered,
                    answers,
                )?)
            }
            Some("event") => Ok(event(input)?),
            Some("host") => Ok(crate::forge_core::host(&input)?),
            _ => panic!("{case}: no such kind of case"),
        }
    }

    /// Each request a `flow/…` case asked for, kept with its headers where
    /// the case writes them, and without them where it does not.
    fn headed(expect: &Json, answer: &mut Json) {
        let written = expect.pointer("/ok/asked").and_then(Json::as_array);
        let Some(asked) = answer.pointer_mut("/ok/asked").and_then(Json::as_array_mut) else {
            return;
        };
        for (at, request) in asked.iter_mut().enumerate() {
            let given = written
                .and_then(|written| written.get(at))
                .is_some_and(|written| written.get("headers").is_some());
            if let Some(request) = request.as_object_mut().filter(|_| !given) {
                request.remove("headers");
            }
        }
    }

    #[test]
    fn every_vector_is_answered_as_it_expects() {
        lunarlight_testkit::vectors::answer_vectors_with(
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/forge"),
            "forge",
            |_, text| Some(without_seams(&text)),
            |vector: Vector| {
                let input: Input = serde_json::from_value(vector.input).unwrap();
                let mut answer = match answer(&vector.case, input) {
                    Ok(answer) => json!({ "ok": answer }),
                    Err(refused) => refused.answer(|error| {
                        let mut written = json!({ "error": error.kind() });
                        if let Some(most) = error.most() {
                            written["most_bytes"] = json!(most);
                        }
                        if let Some(path) = error.path() {
                            written["path"] = json!(path);
                        }
                        // A case names the member where every language tells
                        // the same one.
                        if vector.expect.get("detail").is_some() {
                            written["detail"] = json!(error.detail().unwrap_or("none"));
                        }
                        if let Some(said) = error.said() {
                            written["said"] = json!(said.as_str());
                        }
                        written
                    }),
                };
                headed(&vector.expect, &mut answer);
                (vector.expect, answer)
            },
        )
        .unwrap();
    }
}
