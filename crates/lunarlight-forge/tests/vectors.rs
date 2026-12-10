//! The shared vectors of `vectors/forge/`, run through this crate.
//!
//! # The shape of a vector
//!
//! A case's kind is told by its first directory. Every kind's `input` but
//! `event/…`'s has `forge`, `github`, `gitlab` or `forgejo`, and may have
//! `api`, the base of its API, which is the forge's public one where it is
//! left out, and `http`, `true` where the base may be plain `http` to any
//! host.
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
//!   they say the same.
//! - `answer/…`: `input` adds `call` and the answer to its first request:
//!   `status`, `headers`, `[name, value]` pairs, and `body`, a text, or
//!   `null` where it is longer than the request reads. `expect` is `{ "ok":
//!   <found> }`: an item, or `null` where there is none.
//! - `pages/…`: `input` adds `call`, a listing's, and `answers`, each `{
//!   "status", "body" }` with any `link`, its `Link`, and may have `page`,
//!   `items` and `pages`, the limits. `expect` is `{ "ok": { "found",
//!   "whole", "asked" } }`: the number of each issue or pull request, the
//!   sha of each commit or the tag of each release found, or `null` where
//!   the repository is not there; whether that is all the forge lists, or
//!   `null` where the repository is not there; and
//!   the URL of every page asked for.
//! - `flow/…`: `input` adds `call`, and `answers`, each `{ "status",
//!   "headers", "body" }`, `headers` as in `answer/…`, handed to the call's
//!   requests in turn. `expect` is `{ "ok": { "found", "asked" } }`: what
//!   it found, written as in `answer/…`, and every request it asked for,
//!   each `{ "method", "url", "body" }` as in `request/…`.
//! - `event/…`: a webhook delivery. `input` has `headers`, `[name, value]`
//!   pairs, and `body`, a text, and may have `forge`, which reads the
//!   headers as that forge's alone, and `bytes`, `commits` and
//!   `github_pushed`, the limits. `expect` is `{ "ok": { "forge", "name",
//!   "kind", "event" } }`: the forge and the event's name the headers say,
//!   the kind it is read as, and the event, or `null` where it is of no
//!   kind read.
//!
//! A `call` is an object of one key:
//!
//! - `issues` `{ "which", "since" }`, `pulls` `{ "which" }`, `which`
//!   `open` or `all` and `since` a time; `commits` `{ "reference" }`;
//!   `releases` `{}`. Each key inside may be left out.
//! - `issue`, `pull`: a number. `commit`: a sha. `release`: a tag.
//! - `open_issue` `{ "title", "body", "labels", "label_ids" }`; `open_pull` `{ "title",
//!   "head", "base", "body", "draft" }`; `publish` `{ "tag", "target",
//!   "name", "body", "draft", "prerelease" }`; `comment_on_issue` and
//!   `comment_on_pull` `{ "number", "body" }`.
//! - `file` `{ "branch", "path" }`; `branch`: a name; `create_branch` `{
//!   "name", "from" }`; `tree` `{ "reference", "path" }`, `path` left out
//!   for the root.
//! - `commit_files` `{ "branch", "message", "files" }`, each file `{
//!   "create" }`, `{ "update", "revision" }` or `{ "delete", "revision" }`
//!   with its path, and what it holds as `content`, a text, or `base64`.
//! - `checks`: a commit's sha; `required_checks`: a branch's name;
//!   `keep_comment` `{ "issue" }` or `{ "pull" }` with its number, and `{
//!   "by", "marker", "body" }`, `by` the login of its author.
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
//!   "sha", "protected" }`; an entry of a tree, among the `found` of
//!   `pages/…`: `{ "path", "sha", "kind" }`; a check, there too: `{
//!   "name", "kind", "state", "said", "url", "description",
//!   "allowed_to_fail" }`; what a branch requires: `{ "checks", "pipeline"
//!   }`; and a comment kept: `{ "kept", "comment" }`, `kept` `made`,
//!   `edited` or `unchanged`.
//!
//! An event is written as JSON too:
//!
//! - a push: `{ "repository", "ref", "branch", "tag", "before", "after",
//!   "created", "deleted", "commits", "paths", "total", "cut_short" }`,
//!   each commit `{ "commit", "added", "modified", "removed" }`, `commit`
//!   written as a commit is;
//! - a release's: `{ "repository", "action", "said", "release" }`;
//! - a pull request's: `{ "repository", "action", "said", "before", "pull"
//!   }`;
//! - a workflow run: `{ "repository", "id", "number", "attempt",
//!   "workflow", "event", "reference", "sha", "state", "said", "url",
//!   "title" }`.
//!
//! `app/…` is a GitHub App's, in three kinds, each told by its second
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
//!   found as `{ "id", "app", "account", "target", "selection",
//!   "permissions", "suspended" }`, or `null` where it is not there.
//!   Revoking a token finds `null`.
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
//! refused. The PHP and TypeScript packages also refuse a number less than
//! none, or a fraction, as `bad_name` (`bad_repository` for a project), and
//! no vector holds one: this crate cannot be asked for it.
//!
//! An error is its kind, as `Kind::name` writes it.

#[cfg(test)]
mod runner {
    use base64::Engine as _;
    use base64::engine::general_purpose::STANDARD;
    use jiff::Timestamp;
    use lunarlight_crypto::{PrivateKey, SigningKey};
    use lunarlight_crypto_rustcrypto::RustCrypto;
    use lunarlight_forge::{
        Account, Api, App, Branch, Change, Check, Checking, Comment, Commit, Committed, Committing,
        Create, Delivery, Entry, Error, Event, EventLimits, File, Finding, Flow, Forge, Get,
        Installation, InstallationToken, Installed, Issue, Keeping, Kept, Limits, List, Listed,
        Narrowing, NewIssue, NewPull, NewRelease, On, Person, PullRequest, Push, ReadFile, Release,
        Repository, Required, Requiring, Revision, Revoking, Step, Token, Which, WorkflowRun,
    };
    use lunarlight_http::{Headers, Request, Response};
    use lunarlight_secret::Secret;
    use lunarlight_testkit::FakeRandom;
    use lunarlight_testkit::vectors::{Vector, without_seams};
    use serde::Deserialize;
    use serde_json::{Value as Json, json};

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Input {
        forge: Option<String>,
        api: Option<String>,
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
        call: Option<Call>,
        status: Option<u16>,
        #[serde(default)]
        headers: Vec<(String, String)>,
        body: Option<String>,
        answers: Option<Vec<Page>>,
        bytes: Option<usize>,
        commits: Option<usize>,
        github_pushed: Option<usize>,
        issuer: Option<String>,
        at: Option<String>,
        lasts: Option<u64>,
        key: Option<Keyed>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Keyed {
        pkcs1: String,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields, rename_all = "snake_case")]
    enum Installing {
        Id(u64),
        Repository(String),
        Organization(String),
        User(String),
        Owner(String),
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Minting {
        installation: u64,
        #[serde(default)]
        repositories: Vec<String>,
        #[serde(default)]
        repository_ids: Vec<u64>,
        #[serde(default)]
        permissions: Vec<(String, String)>,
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
    }

    #[derive(Deserialize, Default)]
    #[serde(deny_unknown_fields)]
    struct Listing {
        which: Option<String>,
        since: Option<String>,
        reference: Option<String>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Opened {
        title: Option<String>,
        head: Option<String>,
        base: Option<String>,
        tag: Option<String>,
        target: Option<String>,
        name: Option<String>,
        body: Option<String>,
        #[serde(default)]
        labels: Vec<String>,
        #[serde(default)]
        label_ids: Vec<u64>,
        #[serde(default)]
        draft: bool,
        #[serde(default)]
        prerelease: bool,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Commented {
        number: u64,
        body: String,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Placed {
        branch: String,
        path: String,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Made {
        name: String,
        from: String,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Treed {
        reference: String,
        path: Option<String>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Keep {
        issue: Option<u64>,
        pull: Option<u64>,
        marker: String,
        body: String,
        by: String,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Changing {
        branch: String,
        message: String,
        files: Vec<Changed>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Changed {
        create: Option<String>,
        update: Option<String>,
        delete: Option<String>,
        content: Option<String>,
        base64: Option<String>,
        revision: Option<String>,
    }

    impl Changed {
        fn bytes(&self) -> Vec<u8> {
            match (&self.content, &self.base64) {
                (Some(text), _) => text.clone().into_bytes(),
                (None, Some(text)) => STANDARD.decode(text).unwrap(),
                (None, None) => Vec::new(),
            }
        }

        fn revision(&self) -> Revision {
            Revision::new(self.revision.clone().unwrap_or_default())
        }
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields, rename_all = "snake_case")]
    enum Call {
        Issues(Listing),
        Pulls(Listing),
        Commits(Listing),
        Releases {},
        Issue(u64),
        Pull(u64),
        Commit(String),
        Release(String),
        OpenIssue(Opened),
        OpenPull(Opened),
        Publish(Opened),
        CommentOnIssue(Commented),
        CommentOnPull(Commented),
        File(Placed),
        CommitFiles(Changing),
        Branch(String),
        CreateBranch(Made),
        Tree(Treed),
        Checks(String),
        RequiredChecks(String),
        KeepComment(Keep),
        Installation(Installing),
        InstallationToken(Minting),
        RevokeInstallationToken {},
    }

    /// A flow of any call.
    enum Flowing {
        Issues(List<Issue>),
        Pulls(List<PullRequest>),
        Commits(List<Commit>),
        Releases(List<Release>),
        Issue(Get<Issue>),
        Pull(Get<PullRequest>),
        Commit(Get<Commit>),
        Release(Get<Release>),
        Opened(Create<Issue>),
        Pulled(Create<PullRequest>),
        Published(Create<Release>),
        Comment(Create<Comment>),
        File(ReadFile),
        Committing(Committing),
        Branch(Get<Branch>),
        Branched(Create<Branch>),
        Tree(List<Entry>),
        Checks(Checking),
        Required(Requiring),
        Kept(Keeping),
        Installation(Finding),
        Minted(Create<InstallationToken>, Narrowing),
        Revoked(Revoking),
    }

    fn text(text: Option<&String>) -> &str {
        text.map_or("", String::as_str)
    }

    fn which(listing: &Listing) -> Which {
        match listing.which.as_deref() {
            Some("open") => Which::Open,
            None | Some("all") => Which::All,
            Some(other) => panic!("no such which: {other}"),
        }
    }

    fn flow(repository: &Repository, call: Call) -> Result<Flowing, Error> {
        Ok(match call {
            Call::Issues(listing) => {
                let list = repository.issues(which(&listing));
                Flowing::Issues(match &listing.since {
                    Some(since) => list.since(since.parse::<Timestamp>().unwrap()),
                    None => list,
                })
            }
            Call::Pulls(listing) => Flowing::Pulls(repository.pulls(which(&listing))),
            Call::Commits(listing) => {
                Flowing::Commits(repository.commits(listing.reference.as_deref())?)
            }
            Call::Releases {} => Flowing::Releases(repository.releases()),
            Call::Issue(number) => Flowing::Issue(repository.issue(number)?),
            Call::Pull(number) => Flowing::Pull(repository.pull(number)?),
            Call::Commit(sha) => Flowing::Commit(repository.commit(&sha)?),
            Call::Release(tag) => Flowing::Release(repository.release(&tag)?),
            Call::OpenIssue(opened) => {
                let mut issue = NewIssue::new(text(opened.title.as_ref()))
                    .labels(&opened.labels)
                    .label_ids(opened.label_ids.iter().copied());
                if let Some(body) = &opened.body {
                    issue = issue.body(body);
                }
                Flowing::Opened(repository.open_issue(&issue)?)
            }
            Call::OpenPull(opened) => {
                let mut pull = NewPull::new(
                    text(opened.title.as_ref()),
                    text(opened.head.as_ref()),
                    text(opened.base.as_ref()),
                );
                if let Some(body) = &opened.body {
                    pull = pull.body(body);
                }
                if opened.draft {
                    pull = pull.draft();
                }
                Flowing::Pulled(repository.open_pull(&pull)?)
            }
            Call::Publish(opened) => {
                let mut release = NewRelease::new(text(opened.tag.as_ref()));
                if let Some(target) = &opened.target {
                    release = release.target(target);
                }
                if let Some(name) = &opened.name {
                    release = release.name(name);
                }
                if let Some(body) = &opened.body {
                    release = release.body(body);
                }
                if opened.draft {
                    release = release.draft();
                }
                if opened.prerelease {
                    release = release.prerelease();
                }
                Flowing::Published(repository.publish(&release)?)
            }
            Call::CommentOnIssue(said) => {
                Flowing::Comment(repository.comment_on_issue(said.number, &said.body)?)
            }
            Call::CommentOnPull(said) => {
                Flowing::Comment(repository.comment_on_pull(said.number, &said.body)?)
            }
            Call::File(placed) => Flowing::File(repository.file(&placed.branch, &placed.path)?),
            Call::CommitFiles(changing) => {
                let change = changing.files.iter().fold(
                    Change::new(&changing.message),
                    |change, file| match (&file.create, &file.update, &file.delete) {
                        (Some(path), None, None) => change.create(path, file.bytes()),
                        (None, Some(path), None) => {
                            change.update(path, file.bytes(), file.revision())
                        }
                        (None, None, Some(path)) => change.delete(path, file.revision()),
                        _ => panic!("a file is created, updated or deleted"),
                    },
                );
                Flowing::Committing(repository.commit_files(&changing.branch, &change)?)
            }
            Call::Branch(name) => Flowing::Branch(repository.branch(&name)?),
            Call::CreateBranch(made) => {
                Flowing::Branched(repository.create_branch(&made.name, &made.from)?)
            }
            Call::Tree(treed) => {
                Flowing::Tree(repository.tree(&treed.reference, treed.path.as_deref())?)
            }
            Call::Checks(sha) => Flowing::Checks(repository.checks(&sha)?),
            Call::RequiredChecks(name) => Flowing::Required(repository.required_checks(&name)?),
            Call::KeepComment(keep) => Flowing::Kept(keeping(repository, &keep)?),
            app => app_flow(repository.api(), app)?,
        })
    }

    /// A flow of a GitHub App's call.
    fn app_flow(api: &Api, call: Call) -> Result<Flowing, Error> {
        Ok(match call {
            Call::Installation(installing) => {
                let installed = match &installing {
                    Installing::Id(id) => Installed::Id(*id),
                    Installing::Repository(path) => Installed::Repository(path),
                    Installing::Organization(login) => Installed::Organization(login),
                    Installing::User(login) => Installed::User(login),
                    Installing::Owner(login) => Installed::Owner(login),
                };
                Flowing::Installation(api.installation(installed)?)
            }
            Call::InstallationToken(minting) => {
                let mut narrowing = Narrowing::new();
                for name in &minting.repositories {
                    narrowing = narrowing.repository(name);
                }
                for id in &minting.repository_ids {
                    narrowing = narrowing.repository_id(*id);
                }
                for (name, level) in &minting.permissions {
                    narrowing = narrowing.permission(name, level);
                }
                let flow = api.installation_token(minting.installation, &narrowing)?;
                Flowing::Minted(flow, narrowing)
            }
            Call::RevokeInstallationToken {} => Flowing::Revoked(api.revoke_installation_token()?),
            _ => panic!("a call of a repository is not an app's"),
        })
    }

    /// Each permission by its name, as a vector writes them.
    fn levels(permissions: &[(String, String)]) -> Json {
        Json::Object(
            permissions
                .iter()
                .map(|(name, level)| (name.clone(), json!(level)))
                .collect(),
        )
    }

    fn installation(found: &Installation) -> Json {
        json!({
            "id": found.id(), "app": found.app(), "account": account(found.account()),
            "target": found.target(), "selection": found.selection(),
            "permissions": levels(found.permissions()), "suspended": time(found.suspended()),
        })
    }

    fn token(found: &InstallationToken, narrowing: &Narrowing) -> Json {
        let repositories = found.repositories().map(|reached| {
            reached
                .iter()
                .map(|one| json!({ "id": one.id(), "name": one.name(), "full_name": one.full_name() }))
                .collect::<Vec<_>>()
        });
        json!({
            "token": found.token().expose().as_str(), "expires": found.expires().to_string(),
            "permissions": levels(found.permissions()), "selection": found.selection(),
            "repositories": repositories, "within": found.within(narrowing),
        })
    }

    /// An app's JWT, as `app/jwt/…` writes it.
    fn jwt(input: Input) -> Result<Json, Error> {
        let mut app = App::new(&input.issuer.unwrap());
        if let Some(lasts) = input.lasts {
            app = app.lasting(std::time::Duration::from_secs(lasts));
        }
        let at: Timestamp = input.at.unwrap().parse().unwrap();
        let der = STANDARD.decode(input.key.unwrap().pkcs1).unwrap();
        let key = PrivateKey::from_pkcs1(&Secret::new(der)).unwrap();
        let signer = RustCrypto::new(FakeRandom::seeded(7));
        let signing_input = app.signing_input(at)?;
        let jwt = lunarlight_testkit::answered(app.sign(&signer, SigningKey::Private(&key), at))
            .unwrap()?;
        Ok(json!({ "signing_input": signing_input, "jwt": jwt.expose().as_str() }))
    }

    fn keeping(repository: &Repository, keep: &Keep) -> Result<Keeping, Error> {
        let on = match (keep.issue, keep.pull) {
            (Some(number), None) => On::Issue(number),
            (None, Some(number)) => On::Pull(number),
            _ => panic!("a comment is kept on an issue or a pull request"),
        };
        repository.keep_comment(on, &keep.by, &keep.marker, &keep.body)
    }

    fn file(file: &File) -> Json {
        json!({
            "path": file.path(), "sha": file.sha(), "revision": file.revision().as_str(),
            "base64": STANDARD.encode(file.content()),
        })
    }

    fn committed(committed: &Committed) -> Json {
        json!({ "commit": committed.commit() })
    }

    fn branch(branch: &Branch) -> Json {
        json!({ "name": branch.name(), "sha": branch.sha(), "protected": branch.protected() })
    }

    fn check(check: &Check) -> Json {
        json!({
            "name": check.name(), "kind": check.kind().name(), "state": check.state().name(),
            "said": check.said(), "url": check.url(), "description": check.description(),
            "allowed_to_fail": check.allowed_to_fail(),
        })
    }

    fn required(required: &Required) -> Json {
        json!({ "checks": required.checks(), "pipeline": required.pipeline() })
    }

    fn kept(kept: &Kept) -> Json {
        json!({ "kept": kept.name(), "comment": comment(kept.comment()) })
    }

    fn entry(entry: &Entry) -> Json {
        json!({ "path": entry.path(), "sha": entry.sha(), "kind": entry.kind().name() })
    }

    fn time(at: Option<Timestamp>) -> Json {
        at.map_or(Json::Null, |at| json!(at.to_string()))
    }

    fn account(account: Option<&Account>) -> Json {
        account.map_or(
            Json::Null,
            |account| json!({ "login": account.login(), "bot": account.bot() }),
        )
    }

    fn person(person: Option<&Person>) -> Json {
        person.map_or(Json::Null, |person| {
            json!({ "name": person.name(), "email": person.email(), "at": time(person.at()) })
        })
    }

    fn issue(issue: &Issue) -> Json {
        json!({
            "number": issue.number(), "title": issue.title(), "body": issue.body(),
            "state": issue.state().name(), "author": account(issue.author()),
            "labels": issue.labels(), "url": issue.url(), "created": time(Some(issue.created())),
            "updated": time(issue.updated()), "closed": time(issue.closed()),
            "confidential": issue.confidential(), "reason": issue.reason(),
        })
    }

    fn pull(pull: &PullRequest) -> Json {
        json!({
            "number": pull.number(), "title": pull.title(), "body": pull.body(),
            "state": pull.state().name(), "draft": pull.draft(), "author": account(pull.author()),
            "base": pull.base(), "head": pull.head(), "head_sha": pull.head_sha(),
            "merged_by": account(pull.merged_by()), "labels": pull.labels(), "url": pull.url(),
            "created": time(Some(pull.created())), "updated": time(pull.updated()),
            "merged": time(pull.merged()), "closed": time(pull.closed()),
        })
    }

    fn commit(commit: &Commit) -> Json {
        json!({
            "sha": commit.sha(), "message": commit.message(), "author": person(commit.author()),
            "committer": person(commit.committer()), "login": commit.login(),
            "parents": commit.parents(), "url": commit.url(),
        })
    }

    fn release(release: &Release) -> Json {
        json!({
            "tag": release.tag(), "name": release.name(), "body": release.body(),
            "draft": release.draft(), "prerelease": release.prerelease(),
            "upcoming": release.upcoming(), "url": release.url(),
            "created": time(release.created()), "published": time(release.published()),
        })
    }

    fn comment(comment: &Comment) -> Json {
        json!({
            "id": comment.id(), "body": comment.body(), "author": account(comment.author()),
            "url": comment.url(), "created": time(Some(comment.created())),
        })
    }

    fn url(request: &Request) -> String {
        request.url.expose().to_string()
    }

    /// A request as a `flow/…` case writes it.
    fn asked_json(request: &Request) -> Json {
        let body: Json = match request.body.as_slice() {
            [] => Json::Null,
            body => serde_json::from_slice(body).unwrap(),
        };
        json!({ "method": request.method.as_str(), "url": url(request), "body": body })
    }

    /// What `flow` makes of `answers`, written by `write`, and each request
    /// it asked for.
    fn driven<F: Flow<Error = Error>>(
        mut flow: F,
        answers: Vec<Response>,
        write: impl Fn(F::Output) -> Json,
    ) -> (Result<Json, Error>, Vec<Request>) {
        let mut asked = vec![flow.start()];
        for response in answers {
            match flow.answer(response) {
                Err(error) => return (Err(error), asked),
                Ok(Step::Send(next)) => asked.push(next),
                Ok(Step::Done(found)) => return (Ok(write(found)), asked),
            }
        }
        let urls: Vec<String> = asked.iter().map(url).collect();
        panic!("the flow asked for more than was answered: {urls:?}");
    }

    fn one<T>(write: fn(&T) -> Json) -> impl Fn(Option<T>) -> Json {
        move |found| found.as_ref().map_or(Json::Null, write)
    }

    fn listed<T>(key: fn(&T) -> Json) -> impl Fn(Option<Listed<T>>) -> Json {
        move |found| match found {
            None => json!({ "found": null, "whole": null }),
            Some(listed) => json!({
                "found": listed.items().iter().map(key).collect::<Vec<_>>(),
                "whole": listed.whole(),
            }),
        }
    }

    impl Flowing {
        fn first(&mut self) -> Request {
            match self {
                Self::Issues(flow) => flow.start(),
                Self::Pulls(flow) => flow.start(),
                Self::Commits(flow) => flow.start(),
                Self::Releases(flow) => flow.start(),
                Self::Issue(flow) => flow.start(),
                Self::Pull(flow) => flow.start(),
                Self::Commit(flow) => flow.start(),
                Self::Release(flow) => flow.start(),
                Self::Opened(flow) => flow.start(),
                Self::Pulled(flow) => flow.start(),
                Self::Published(flow) => flow.start(),
                Self::Comment(flow) => flow.start(),
                Self::File(flow) => flow.start(),
                Self::Committing(flow) => flow.start(),
                Self::Branch(flow) => flow.start(),
                Self::Branched(flow) => flow.start(),
                Self::Tree(flow) => flow.start(),
                Self::Checks(flow) => flow.start(),
                Self::Required(flow) => flow.start(),
                Self::Kept(flow) => flow.start(),
                Self::Installation(flow) => flow.start(),
                Self::Minted(flow, _) => flow.start(),
                Self::Revoked(flow) => flow.start(),
            }
        }

        fn driven(self, answers: Vec<Response>) -> (Result<Json, Error>, Vec<Request>) {
            match self {
                Self::Issues(flow) => driven(flow, answers, listed(|i: &Issue| json!(i.number()))),
                Self::Pulls(flow) => {
                    driven(flow, answers, listed(|p: &PullRequest| json!(p.number())))
                }
                Self::Commits(flow) => driven(flow, answers, listed(|c: &Commit| json!(c.sha()))),
                Self::Releases(flow) => driven(flow, answers, listed(|r: &Release| json!(r.tag()))),
                Self::Issue(flow) => driven(flow, answers, one(issue)),
                Self::Pull(flow) => driven(flow, answers, one(pull)),
                Self::Commit(flow) => driven(flow, answers, one(commit)),
                Self::Release(flow) => driven(flow, answers, one(release)),
                Self::Opened(flow) => driven(flow, answers, |found| issue(&found)),
                Self::Pulled(flow) => driven(flow, answers, |found| pull(&found)),
                Self::Published(flow) => driven(flow, answers, |found| release(&found)),
                Self::Comment(flow) => driven(flow, answers, |found| comment(&found)),
                Self::File(flow) => driven(flow, answers, one(file)),
                Self::Committing(flow) => driven(flow, answers, |found| committed(&found)),
                Self::Branch(flow) => driven(flow, answers, one(branch)),
                Self::Branched(flow) => driven(flow, answers, |found| branch(&found)),
                Self::Tree(flow) => driven(flow, answers, listed(entry)),
                Self::Checks(flow) => driven(flow, answers, listed(check)),
                Self::Required(flow) => driven(flow, answers, one(required)),
                Self::Kept(flow) => driven(flow, answers, one(kept)),
                Self::Installation(flow) => driven(flow, answers, one(installation)),
                Self::Minted(flow, narrowing) => {
                    driven(flow, answers, move |found| token(&found, &narrowing))
                }
                Self::Revoked(flow) => driven(flow, answers, |()| Json::Null),
            }
        }
    }

    fn api(input: &Input) -> Result<Api, Error> {
        let forge = Forge::named(input.forge.as_deref().unwrap()).unwrap();
        let mut api = match &input.api {
            Some(base) if input.http => Api::at_allowing_http(forge, base)?,
            Some(base) => Api::at(forge, base)?,
            None => match forge {
                Forge::GitHub => Api::github(),
                Forge::GitLab => Api::gitlab(),
                _ => Api::codeberg(),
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
        api = api.limits(limits);
        if let Some(agent) = &input.agent {
            api = api.identified(agent);
        }
        Ok(match &input.token {
            Some(Given::Access(token)) => api.token(Token::Access(Secret::new(token.clone()))),
            Some(Given::Job(token)) => api.token(Token::Job(Secret::new(token.clone()))),
            None => api,
        })
    }

    fn repository(input: &Input) -> Result<Repository, Error> {
        match input.project {
            Some(id) => api(input)?.project(id),
            None => api(input)?.repository(input.repository.as_deref().unwrap_or("acme/app")),
        }
    }

    fn answer(case: &str, input: Input) -> Result<Json, Error> {
        let mut kinds = case.split('/');
        let kind = match kinds.next() {
            // A GitHub App's cases are told by their second directory.
            Some("app") => match kinds.next() {
                Some("jwt") => return jwt(input),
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
                let request = flow(&repository, input.call.unwrap())?.first();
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
                let response = match &input.body {
                    Some(body) => Response::new(input.status.unwrap(), headers, body.as_str()),
                    None => Response::new(input.status.unwrap(), headers, " ").within(0),
                };
                flow(&repository, input.call.unwrap())?
                    .driven(vec![response])
                    .0
            }
            Some("pages") => {
                let repository = repository(&input)?;
                let answers = input
                    .answers
                    .unwrap()
                    .into_iter()
                    .map(|page| {
                        let link: Vec<(String, String)> = page
                            .link
                            .map(|link| ("Link".to_owned(), link))
                            .into_iter()
                            .collect();
                        Response::new(page.status, Headers::received(link), page.body.unwrap())
                    })
                    .collect();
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
                        match page.body {
                            Some(body) => Response::new(page.status, headers, body),
                            None => Response::new(page.status, headers, " ").within(0),
                        }
                    })
                    .collect();
                let (found, asked) = flow(&repository, input.call.unwrap())?.driven(answers);
                Ok(
                    json!({ "found": found?, "asked": asked.iter().map(asked_json).collect::<Vec<_>>() }),
                )
            }
            Some("event") => event(input),
            _ => panic!("{case}: no such kind of case"),
        }
    }

    /// What a delivery's headers name, and its event read from its body.
    fn event(input: Input) -> Result<Json, Error> {
        let headers = Headers::received(input.headers);
        let delivery = match &input.forge {
            Some(forge) => Delivery::from_forge(Forge::named(forge).unwrap(), &headers)?,
            None => Delivery::from_headers(&headers)?,
        };
        let mut limits = EventLimits::new();
        if let Some(bytes) = input.bytes {
            limits = limits.bytes(bytes);
        }
        if let Some(commits) = input.commits {
            limits = limits.commits(commits);
        }
        if let Some(commits) = input.github_pushed {
            limits = limits.github_pushed(commits);
        }
        let body = input.body.unwrap();
        let event = match delivery.read_within(body.as_bytes(), &limits)? {
            Event::Push(push) => pushed(&push),
            Event::Release(event) => json!({
                "repository": event.repository(), "action": event.action().name(),
                "said": event.said(), "release": release(event.release()),
            }),
            Event::PullRequest(event) => json!({
                "repository": event.repository(), "action": event.action().name(),
                "said": event.said(), "before": event.before(), "pull": pull(event.pull()),
            }),
            Event::WorkflowRun(run) => ran(&run),
            _ => Json::Null,
        };
        Ok(json!({
            "forge": delivery.forge().name(), "name": delivery.name(),
            "kind": delivery.kind().name(), "event": event,
        }))
    }

    fn pushed(push: &Push) -> Json {
        let commits: Vec<Json> = push
            .commits()
            .iter()
            .map(|pushed| {
                json!({
                    "commit": commit(pushed.commit()), "added": pushed.added(),
                    "modified": pushed.modified(), "removed": pushed.removed(),
                })
            })
            .collect();
        json!({
            "repository": push.repository(), "ref": push.reference(), "branch": push.branch(),
            "tag": push.tag(), "before": push.before(), "after": push.after(),
            "created": push.created(), "deleted": push.deleted(), "commits": commits,
            "paths": push.paths(), "total": push.total(), "cut_short": push.cut_short(),
        })
    }

    fn ran(run: &WorkflowRun) -> Json {
        json!({
            "repository": run.repository(), "id": run.id(), "number": run.number(),
            "attempt": run.attempt(), "workflow": run.workflow(), "event": run.event(),
            "reference": run.reference(), "sha": run.sha(), "state": run.state().name(),
            "said": run.said(), "url": run.url(), "title": run.title(),
        })
    }

    #[test]
    fn every_vector_is_answered_as_it_expects() {
        lunarlight_testkit::vectors::answer_vectors_with(
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/forge"),
            "forge",
            |_, text| Some(without_seams(&text)),
            |vector: Vector| {
                let input: Input = serde_json::from_value(vector.input).unwrap();
                let answer = match answer(&vector.case, input) {
                    Ok(answer) => json!({ "ok": answer }),
                    Err(error) => json!({ "error": error.kind() }),
                };
                (vector.expect, answer)
            },
        )
        .unwrap();
    }
}
