//! The shared vectors of `vectors/registry/`, run through this crate.
//!
//! # The shape of a vector
//!
//! A case's kind is told by its first directory. Every kind's `input` but
//! `normalized/…`'s has `registry`, `npm`, `crates-io`, `packagist`,
//! `pypi` or `docker-hub`, and may have `api`, the base of its API, which
//! is the registry's public one where it is left out; `http`, `true` where
//! the base may be plain `http` to any host; `agent`, who the requests say
//! ask, none where it is left out; `token`, a token's text; `account`, `{
//! "username", "token" }`; `pages_by_number`, `true` where each page after
//! the first is asked for by its number; `vendors`, `{ "listing", "base" }`,
//! how a vendor's packages are listed, as `VendorListing::name` writes it,
//! and where; and `limits`, `{ "answer", "page", "pages", "versions",
//! "listed" }`, each left out where it is the reader's own.
//!
//! - `normalized/…`: `input` is `{ "project" }`. `expect` is `{ "ok":
//!   <the project's name as PEP 503 normalizes it> }`.
//! - `package/…`: `input` adds `name` and `version`. `expect` is `{ "ok": {
//!   "name", "page" } }`: the package's name as the registry is asked for
//!   it, and the page its site shows the version on, or `null`.
//! - `request/…`: `input` adds `call`, `versions` or `dev_versions` with
//!   `name`, or `namespace` with `namespace`, and may have `conditional`,
//!   `{ "etag", "last_modified" }`, `tags_by` and `unscoped`. `expect` is
//!   `{ "ok": { "method", "url", "headers", "body" } }`: the first request
//!   of the call, its headers as `Name: value` in order, the credential in
//!   full, and its body as the JSON it holds or `null`.
//! - `versions/…`: `input` adds `name`, and may have `dev`, `true` for the
//!   development versions, `tags_by`, the order Docker Hub's tags are asked
//!   for in, as `TagOrder::name` writes it, `since`, a moment, and
//!   `conditional`; and `answers`, each `{ "status", "headers", "body" }`,
//!   `headers` as `[name, value]` pairs and `body` a text, or `null` where
//!   it is longer than the request reads, handed to the flow's requests in
//!   turn. `expect` is `{ "ok": { "answered", "found", "asked" } }`:
//!   `found`, `unchanged` or `missing`; where found, `{ "releases",
//!   "whole", "reached", "etag", "last_modified", "newest", "highest",
//!   "highest_stable" }`, each release `{ "version", "published",
//!   "pre_release" }` in the order read, the newest, highest and highest
//!   stable by their version or `null`, and `null` otherwise; and the URL
//!   of every request asked for.
//! - `namespace/…`: `input` adds `namespace`, and may have `unscoped`,
//!   `first_page`, `true` where the first page alone is read, and
//!   `conditional`, and `answers` as in `versions/…`. `expect` is `{ "ok": {
//!   "answered", "found", "asked" } }`, `found` `{ "packages", "counted",
//!   "etag", "last_modified", "whole" }` with each package `{ "name",
//!   "private" }`, or `null`.
//!
//! What a flow found also has `elsewhere`, where a next page outside the API
//! ended it: the origin of that page, or `null` where it has none.
//!
//! A moment is written as RFC 3339 in UTC, or `null`. An error is `{
//! "error" }`, its kind, as `Kind::name` writes it, and for an answer
//! longer than is read `most_bytes` too, the most bytes of it that were
//! read: the limit its request read within. A listing refused for a name it
//! gave has `named`, that name with anything that reads as a credential
//! withheld.

#[cfg(test)]
mod runner {
    use jiff::Timestamp;
    use lunarlight_http::{Headers, Request, Response};
    use lunarlight_registry::{
        Answered, Api, Conditional, Elsewhere, Error, Flow, Limits, Namespace, Packages, Registry,
        Release, Releases, Revisited, Step, TagOrder, VendorListing, Versions, normalized_project,
    };
    use lunarlight_secret::Secret;
    use lunarlight_secret::withheld::Quoted;
    use lunarlight_testkit::vectors::Vector;
    use serde::Deserialize;
    use serde_json::{Value as Json, json};

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Normalized {
        project: String,
    }

    #[derive(Deserialize, Default)]
    #[serde(deny_unknown_fields)]
    struct Bounds {
        answer: Option<usize>,
        page: Option<usize>,
        pages: Option<usize>,
        versions: Option<usize>,
        listed: Option<usize>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Account {
        username: String,
        token: String,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Vendors {
        listing: String,
        base: String,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Validators {
        etag: Option<String>,
        last_modified: Option<String>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Answer {
        status: u16,
        #[serde(default)]
        headers: Vec<(String, String)>,
        body: Option<String>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Input {
        registry: String,
        api: Option<String>,
        #[serde(default)]
        http: bool,
        agent: Option<String>,
        token: Option<String>,
        account: Option<Account>,
        pages_by_number: Option<bool>,
        vendors: Option<Vendors>,
        #[serde(default)]
        limits: Bounds,
        name: Option<String>,
        namespace: Option<String>,
        version: Option<String>,
        call: Option<String>,
        #[serde(default)]
        dev: bool,
        tags_by: Option<String>,
        since: Option<String>,
        conditional: Option<Validators>,
        #[serde(default)]
        unscoped: bool,
        first_page: Option<bool>,
        #[serde(default)]
        answers: Vec<Answer>,
    }

    type Found = Result<Json, Error>;

    fn api(input: &Input) -> Result<Api, Error> {
        let registry = Registry::named(&input.registry).expect("a registry the vectors name");
        let mut api = match (&input.api, input.http) {
            (None, _) => Api::public(registry),
            (Some(base), false) => Api::at(registry, base)?,
            (Some(base), true) => Api::at_allowing_http(registry, base)?,
        };
        if let Some(agent) = &input.agent {
            api = api.identified(agent);
        }
        if let Some(token) = &input.token {
            api = api.token(Secret::new(token.clone()))?;
        }
        if let Some(account) = &input.account {
            api = api.account(&account.username, Secret::new(account.token.clone()))?;
        }
        if input.pages_by_number == Some(true) {
            api = api.pages_by_number();
        }
        if let Some(vendors) = &input.vendors {
            let listing = VendorListing::named(&vendors.listing);
            let listing = listing.expect("a listing the vectors name");
            api = api.vendors_listed_at(&vendors.base, listing)?;
        }
        let bounds = &input.limits;
        let mut limits = Limits::new();
        if let Some(bytes) = bounds.answer {
            limits = limits.answer(bytes);
        }
        if let Some(items) = bounds.page {
            limits = limits.page(items);
        }
        if let Some(pages) = bounds.pages {
            limits = limits.pages(pages);
        }
        if let Some(versions) = bounds.versions {
            limits = limits.versions(versions);
        }
        if let Some(listed) = bounds.listed {
            limits = limits.listed(listed);
        }
        Ok(api.limits(limits))
    }

    fn written(request: &Request) -> Json {
        let headers: Vec<String> = request
            .headers
            .iter()
            .map(|(name, value)| format!("{name}: {}", value.expose().as_str()))
            .collect();
        let body = (!request.body.is_empty())
            .then(|| serde_json::from_slice::<Json>(&request.body).expect("a body of JSON"));
        json!({
            "method": request.method.as_str(),
            "url": request.url.expose().as_str(),
            "headers": headers,
            "body": body,
        })
    }

    fn response(answer: Answer, most: usize) -> Response {
        let headers = Headers::received(answer.headers);
        match answer.body {
            Some(body) => Response::new(answer.status, headers, body).within(most),
            None => Response {
                status: answer.status,
                headers,
                body: None,
                most,
            },
        }
    }

    /// What `flow` finds of `answers`, each handed to the request before
    /// it, and the URL of every request it asked for.
    fn ran<F: Flow<Error = Error>>(
        mut flow: F,
        answers: Vec<Answer>,
    ) -> Result<(F::Output, Vec<String>), Error> {
        let mut request = flow.start();
        let mut asked = Vec::new();
        for answer in answers {
            asked.push(request.url.expose().to_string());
            match flow.answer(response(answer, request.reads()))? {
                Step::Send(next) => request = next,
                Step::Done(found) => return Ok((found, asked)),
            }
        }
        panic!("the flow asked for more than the case answers: {asked:?}");
    }

    /// What `flow` found, which `read` writes, and what it asked: asked by
    /// `conditional` with the validators the case names, where it names any.
    fn revisited<T, F>(
        flow: F,
        conditional: fn(F, Option<&str>, Option<&str>) -> Conditional<F>,
        input: Input,
        read: fn(&T) -> Json,
    ) -> Found
    where
        F: Flow<Output = Answered<T>, Error = Error>,
        Conditional<F>: Flow<Output = Revisited<T>, Error = Error>,
    {
        let (found, asked) = if input.conditional.is_some() {
            let (etag, last_modified) = validated(&input);
            ran(conditional(flow, etag, last_modified), input.answers)?
        } else {
            let (found, asked) = ran(flow, input.answers)?;
            (Revisited::Answered(found), asked)
        };
        let (answered, found) = match &found {
            Revisited::Unchanged => ("unchanged", Json::Null),
            Revisited::Answered(Answered::Missing) => ("missing", Json::Null),
            Revisited::Answered(Answered::Found(found)) => ("found", read(found)),
        };
        Ok(json!({ "answered": answered, "found": found, "asked": asked }))
    }

    fn version(release: Option<&Release>) -> Option<&str> {
        release.map(Release::version)
    }

    /// `found`, with where the page that ended it is, where one outside the
    /// API did.
    fn ended(mut found: Json, elsewhere: Option<&Elsewhere>) -> Json {
        if let Some(elsewhere) = elsewhere {
            found["elsewhere"] = json!(elsewhere.origin().map(Quoted::as_str));
        }
        found
    }

    fn releases(read: &Releases) -> Json {
        let found = json!({
            "releases": read.releases(),
            "whole": read.whole(),
            "reached": read.reached(),
            "etag": read.etag(),
            "last_modified": read.last_modified(),
            "newest": version(read.newest()),
            "highest": version(read.highest(true)),
            "highest_stable": version(read.highest(false)),
        });
        ended(found, read.elsewhere())
    }

    fn packages(read: &Packages) -> Json {
        let listed: Vec<Json> = read
            .packages()
            .iter()
            .map(|listed| json!({ "name": listed.name(), "private": listed.private() }))
            .collect();
        let found = json!({
            "packages": listed,
            "counted": read.counted(),
            "etag": read.etag(),
            "last_modified": read.last_modified(),
            "whole": read.whole(),
        });
        ended(found, read.elsewhere())
    }

    fn normalized(input: Json) -> Json {
        let input: Normalized = serde_json::from_value(input).unwrap();
        json!(normalized_project(&input.project))
    }

    fn package(input: &Input) -> Found {
        let package = api(input)?.package(input.name.as_deref().unwrap_or_default())?;
        let version = input.version.as_deref().unwrap_or_default();
        Ok(json!({ "name": package.name(), "page": package.page(version) }))
    }

    fn validated(input: &Input) -> (Option<&str>, Option<&str>) {
        input.conditional.as_ref().map_or((None, None), |given| {
            (given.etag.as_deref(), given.last_modified.as_deref())
        })
    }

    fn versions_flow(input: &Input) -> Result<Versions, Error> {
        let package = api(input)?.package(input.name.as_deref().unwrap_or_default())?;
        let mut flow = if input.dev {
            package.dev_versions()?
        } else {
            package.versions()
        };
        if let Some(order) = &input.tags_by {
            flow = flow.tags_by(TagOrder::named(order).expect("an order the vectors name"));
        }
        Ok(match &input.since {
            Some(at) => flow.since(at.parse::<Timestamp>().expect("a moment")),
            None => flow,
        })
    }

    fn namespace_flow(input: &Input) -> Result<Namespace, Error> {
        let mut flow = api(input)?.namespace(input.namespace.as_deref().unwrap_or_default())?;
        if input.first_page == Some(true) {
            flow = flow.first_page();
        }
        Ok(if input.unscoped {
            flow.unscoped()
        } else {
            flow
        })
    }

    fn request(input: &Input) -> Found {
        let (etag, last_modified) = validated(input);
        let first = match input.call.as_deref() {
            Some("versions") => versions_flow(input)?
                .conditional(etag, last_modified)
                .start(),
            Some("dev_versions") => {
                let package = api(input)?.package(input.name.as_deref().unwrap_or_default())?;
                package.dev_versions()?.start()
            }
            Some("namespace") => namespace_flow(input)?
                .conditional(etag, last_modified)
                .start(),
            other => panic!("no such call: {other:?}"),
        };
        Ok(written(&first))
    }

    fn versions(input: Input) -> Found {
        revisited(
            versions_flow(&input)?,
            Versions::conditional,
            input,
            releases,
        )
    }

    fn namespace(input: Input) -> Found {
        revisited(
            namespace_flow(&input)?,
            Namespace::conditional,
            input,
            packages,
        )
    }

    fn answer(case: &str, input: Json) -> Json {
        let kind = case.split('/').next();
        let found = if kind == Some("normalized") {
            Ok(normalized(input))
        } else {
            let input: Input = serde_json::from_value(input).unwrap();
            match kind {
                Some("package") => package(&input),
                Some("request") => request(&input),
                Some("versions") => versions(input),
                Some("namespace") => namespace(input),
                _ => panic!("{case}: no such kind of case"),
            }
        };
        match found {
            Ok(found) => json!({ "ok": found }),
            Err(error) => match (error.most(), error.named()) {
                (Some(most), _) => json!({ "error": error.kind(), "most_bytes": most }),
                (None, Some(named)) => json!({ "error": error.kind(), "named": named.as_str() }),
                (None, None) => json!({ "error": error.kind() }),
            },
        }
    }

    #[test]
    fn every_vector_is_answered_as_it_expects() {
        lunarlight_testkit::vectors::answer_vectors(
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/registry"),
            "registry",
            |vector: Vector| {
                let answer = answer(&vector.case, vector.input);
                (vector.expect, answer)
            },
        )
        .unwrap();
    }
}
