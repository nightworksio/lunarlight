//! The shared vectors of `vectors/forge/`, run through this crate.
//!
//! # The shape of a vector
//!
//! A case's kind is told by its first directory. Every kind's `input` has
//! `forge`, `github`, `gitlab` or `forgejo`, and may have `api`, the base of
//! its API, which is the forge's public one where it is left out, and
//! `http`, `true` where the base may be plain `http` to any host.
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
//! - a comment: `{ "id", "body", "author", "url", "created" }`.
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
    use jiff::Timestamp;
    use lunarlight_forge::{
        Account, Api, Comment, Commit, Create, Error, Flow, Forge, Get, Issue, Limits, List,
        Listed, NewIssue, NewPull, NewRelease, Person, PullRequest, Release, Repository, Step,
        Token, Which,
    };
    use lunarlight_http::{Headers, Request, Response};
    use lunarlight_secret::Secret;
    use lunarlight_testkit::vectors::answer_every;
    use serde::Deserialize;
    use serde_json::{Value as Json, json};

    /// A vector, as `vectors/README.md` defines one.
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Vector {
        component: String,
        case: String,
        input: Json,
        expect: Json,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Input {
        forge: String,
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
        body: String,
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
        })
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

    /// What `flow` makes of `answers`, written by `write`, and the URL of
    /// each request it asked for.
    fn driven<F: Flow<Error = Error>>(
        mut flow: F,
        answers: Vec<Response>,
        write: impl Fn(F::Output) -> Json,
    ) -> (Result<Json, Error>, Vec<String>) {
        let mut asked = vec![url(&flow.start())];
        for response in answers {
            match flow.answer(response) {
                Err(error) => return (Err(error), asked),
                Ok(Step::Send(next)) => asked.push(url(&next)),
                Ok(Step::Done(found)) => return (Ok(write(found)), asked),
            }
        }
        panic!("the flow asked for more than was answered: {asked:?}");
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
            }
        }

        fn driven(self, answers: Vec<Response>) -> (Result<Json, Error>, Vec<String>) {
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
            }
        }
    }

    fn api(input: &Input) -> Result<Api, Error> {
        let forge = Forge::named(&input.forge).unwrap();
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
        match case.split('/').next() {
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
                        Response::new(page.status, Headers::received(link), page.body)
                    })
                    .collect();
                let (found, asked) = flow(&repository, input.call.unwrap())?.driven(answers);
                let mut found = found?;
                found["asked"] = json!(asked);
                Ok(found)
            }
            _ => panic!("{case}: no such kind of case"),
        }
    }

    #[test]
    fn every_vector_is_answered_as_it_expects() {
        let cases = lunarlight_testkit::vectors::read(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../vectors/forge"
        ))
        .unwrap()
        .into_iter()
        .map(|(path, text)| (path.clone(), (path, text)));
        answer_every(cases, |(path, text)| {
            let vector: Vector = serde_json::from_str(&text).unwrap();
            assert_eq!(vector.component, "forge");
            assert_eq!(vector.case, path);
            let input: Input = serde_json::from_value(vector.input).unwrap();
            let answer = match answer(&vector.case, input) {
                Ok(answer) => json!({ "ok": answer }),
                Err(error) => json!({ "error": error.kind() }),
            };
            (vector.expect, answer)
        })
        .unwrap();
    }
}
