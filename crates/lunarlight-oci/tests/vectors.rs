//! The shared vectors of `vectors/oci/`, run through this crate.
//!
//! # The shape of a vector
//!
//! A case's kind is told by its first directory.
//!
//! - `reference/…`: `input` is `{ "text" }`, an image reference. `expect`
//!   is `{ "ok": { "registry", "repository", "tag", "digest", "target",
//!   "written" } }`: the registry and repository with Docker Hub's names
//!   filled in, the tag and the digest it names or `null`, what its
//!   manifest is asked for by, and the reference written in full.
//! - `digest/…`: `input` is `{ "digest" }`, and may have `content`, a text
//!   whose UTF-8 bytes are checked against it. `expect` is `{ "ok": {
//!   "algorithm", "encoded" } }`.
//! - `platform/…`: `input` is `{ "text" }`. `expect` is `{ "ok": { "os",
//!   "architecture", "variant", "written" } }`, each in the form platforms
//!   are matched in, `variant` `null` where it is the architecture's own.
//! - `manifest/…`: `input` is `{ "body" }`, a manifest's text, and may have
//!   `content_type`, what the registry answered it as, `reading`, how that
//!   is read, `strict` (the default) or `lenient`, `entries`, how an
//!   index's entries are read, `strict` (the default) or `lenient`, and
//!   `platform`, one to choose from an index. `expect` is `{ "ok": { "form", "media_type",
//!   "digest", … } }`, the digest the SHA-256 of the body's UTF-8 bytes;
//!   an index adds `platforms`, its images' platforms in its order, and
//!   `chosen`, the digest of the image of the platform or `null`; an image
//!   adds `config`, `layers`, the digests, and `artifact_type`.
//! - `challenge/…`: a manifest of `repository` at `registry`, an origin,
//!   is asked for, and answered `401` with `challenge` as its
//!   `WWW-Authenticate`. `input` is `{ "registry", "repository",
//!   "challenge" }`, and may have `push`, whether the session pushes,
//!   `trusting`, the origins it may ask for a token beside its own,
//!   `credentials`, whether it holds the username `user` and the password
//!   `pass`, and `token`, the token service's answer with `200`. `expect`
//!   is `{ "ok": { "asked", "asked_with", "retried_with" } }`: the URL of
//!   the request the challenge leads to, its `Authorization` or `null`, and
//!   the `Authorization` the manifest is asked for again with, or `null`
//!   where no `token` is given.
//! - `tags/…`: the tags of `acme/app` at `https://registry.example` are
//!   listed `page` to a page. `input` is `{ "page", "pages" }`, each page
//!   `{ "status", "body" }`, with any `link`, its `Link`, and may have
//!   `page_by`, how the listing is paged, `link` (the default) or `last`,
//!   and `first_page`, the number of tags its first page alone is read
//!   with. `expect` is `{ "ok": { "tags", "asked" } }`: the tags, or `null`
//!   where there is no such repository, and the URL of every page asked
//!   for; with `first_page`, and a listing, it adds `more`, whether the
//!   registry lists more.
//! - `catalog/…`: the catalog of `https://registry.example` is listed
//!   `page` to a page. `input` is `{ "page", "pages" }`, each page as in
//!   `tags/…`, and may have `repositories`, the most read, and `page_by`
//!   and `first_page` as in `tags/…`. `expect` is `{ "ok": {
//!   "repositories", "asked" } }`: the repositories, or `null` where the
//!   registry serves no catalog, and the URL of every page asked for, and
//!   `more` as in `tags/…`. Where a name was passed over it adds
//!   `passed_over`, `{ "names", "count" }`: the names kept, and how many
//!   there were.
//! - `referrers/…`: what refers to `subject`, a manifest of `acme/app` at
//!   `https://registry.example`, is listed, of `artifact_type` alone where
//!   one is given. `input` is `{ "subject", "answers" }`, each answer
//!   `{ "status", "body" }` with any `link`, its `Link`, given to each
//!   request in turn, and may have `artifact_type` and `referrers`, the
//!   most read. `expect` is `{ "ok": { "referrers", "asked" } }`: each
//!   referrer as `{ "media_type", "digest", "size", "artifact_type",
//!   "annotations" }`, and the URL of every request asked for.
//! - `signatures/…`: the signatures kept beside `subject` are fetched, of
//!   the same repository. `input` is `{ "subject", "answers" }` as in
//!   `referrers/…`. `expect` is `{ "ok": { "signatures", "asked" } }`: each
//!   as `{ "form", "media_type", "digest", "annotations", "bytes" }`, its
//!   form `bundle`, `signature` or `attestation` and its bytes as text, and
//!   the URL of every request asked for.
//! - `credentials/…`: a registry at `https://registry.example` is given
//!   `username` and `password`, and a manifest of `acme/app` it is asked
//!   for is answered `401` with `Basic realm="Registry"`. `input` is `{
//!   "username", "password" }`. `expect` is `{ "ok": <the Authorization
//!   the manifest is asked for again with> }`; credentials HTTP Basic
//!   cannot carry are refused as `bad_credentials`, before any request.
//! - `exists/…`: whether `acme/app` at `https://registry.example` holds
//!   the blob `sha256:44136fa355b3678a1146ad16f7e8649e94fb4fc21fe77e8310c060f61caaff8a`
//!   is asked with a `HEAD`, and answered `status` with `headers`, a list
//!   of `[name, value]`. `input` is `{ "status", "headers" }`. `expect` is
//!   `{ "ok": <the blob's length> }`, or `{ "ok": null }` where there is
//!   no such blob.
//! - `mount/…`: that blob is mounted into `acme/app`, pushed to at
//!   `https://registry.example`, from `from`, and the registry answers
//!   `status`. `input` is `{ "from", "status" }`. `expect` is `{ "ok": {
//!   "asked", "mounted" } }`: the URL the mount is asked at, and whether
//!   the blob was mounted. An input with `content`, a text whose UTF-8
//!   bytes are handed over as the blob, of the media type
//!   `application/vnd.oci.empty.v1+json`, for the upload the registry
//!   begins instead, may have `location`, the `Location` the registry
//!   answers with, and `stored`, the status the upload's content is
//!   answered with. Its `expect` is `{ "ok": { "asked", "pushed", "put",
//!   "digest", "size" } }`: the URL the mount is asked at, `mounted` or
//!   `uploaded`, the URL the content is put to or `null`, and the
//!   descriptor's digest and size.
//! - `blob/…`: the blob `sha256:44136fa355b3678a1146ad16f7e8649e94fb4fc21fe77e8310c060f61caaff8a`,
//!   the bytes `{}`, of `acme/app` at `https://registry.example`, which may
//!   redirect a blob to `https://blobs.example`, is read, and each request
//!   is handed the next of `answers`, each `{ "status", "headers" }`, the
//!   headers a list of `[name, value]`, with any `body`, a text. `input` is
//!   `{ "answers" }`, and may have `below`, the origins it may redirect a
//!   blob to any host below. `expect` is `{ "ok": { "blob", "asked" } }`: the
//!   blob's bytes as text, or `null` where there is no such blob, and each
//!   request asked for as `{ "url", "authorization" }`, its
//!   `Authorization` or `null`.
//! - `renewal/…`: a manifest of `acme/app` at `https://registry.example`,
//!   whose registry has a clock, is asked for and challenged with
//!   `Bearer realm="https://registry.example/token",service="registry.example"`;
//!   the token service answers `token` with `200`; and `elapsed` seconds
//!   later another manifest is asked for. `input` is `{ "token",
//!   "elapsed" }`, and may have `refused`, the status that request is
//!   answered with. `expect` is `{ "ok": { "asked" } }`: the URL of the
//!   first request for the second manifest, or with `refused` of the
//!   request that follows it, `null` where none does. With `only_to`, the
//!   registry is given `robot` and a password bound to those hosts, and
//!   `expect.ok` has `misdirected`: `{ "kind", "host" }`, why the request
//!   asked may not be sent where it goes, or `null` where it may.
//!
//! An error is its kind, as `Kind::name` writes it.

#[cfg(test)]
mod runner {
    use lunarlight_http::{Headers, Request, Response};
    use std::time::Duration;

    use lunarlight_oci::{
        Artifact, Credentials, Digest, EntryReading, Flow, Limits, Manifest, MediaReading, PageBy,
        Platform, Reference, Registry, Session, Step, media,
    };
    use lunarlight_secret::Secret;
    use lunarlight_testkit::StoppedClock;
    use lunarlight_testkit::vectors::Vector;
    use serde::Deserialize;
    use serde_json::{Value as Json, json};

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Text {
        text: String,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Digested {
        digest: String,
        content: Option<String>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Manifested {
        body: String,
        content_type: Option<String>,
        reading: Option<String>,
        entries: Option<String>,
        platform: Option<String>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Challenged {
        registry: String,
        repository: String,
        challenge: String,
        #[serde(default)]
        push: bool,
        #[serde(default)]
        trusting: Vec<String>,
        #[serde(default)]
        credentials: bool,
        token: Option<String>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Login {
        username: String,
        password: String,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Paged {
        page: usize,
        page_by: Option<String>,
        first_page: Option<usize>,
        pages: Vec<Page>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Catalogued {
        page: usize,
        repositories: Option<usize>,
        page_by: Option<String>,
        first_page: Option<usize>,
        pages: Vec<Page>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Referring {
        subject: String,
        artifact_type: Option<String>,
        referrers: Option<usize>,
        answers: Vec<Page>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Page {
        status: u16,
        body: String,
        link: Option<String>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Existing {
        status: u16,
        headers: Vec<(String, String)>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Mounting {
        from: String,
        status: u16,
        content: Option<String>,
        location: Option<String>,
        stored: Option<u16>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Blobbed {
        answers: Vec<Answered>,
        #[serde(default)]
        below: Vec<String>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Answered {
        status: u16,
        headers: Vec<(String, String)>,
        body: Option<String>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Renewing {
        token: String,
        elapsed: u64,
        refused: Option<u16>,
        only_to: Option<Vec<String>>,
    }

    type Answer = Result<Json, lunarlight_oci::Error>;

    fn reference(input: Json) -> Answer {
        let input: Text = serde_json::from_value(input).unwrap();
        let reference = Reference::parse(&input.text)?;
        Ok(json!({
            "registry": reference.registry(),
            "repository": reference.repository(),
            "tag": reference.tag().map(ToString::to_string),
            "digest": reference.digest().map(ToString::to_string),
            "target": reference.target(),
            "written": reference.to_string(),
        }))
    }

    fn digest(input: Json) -> Answer {
        let input: Digested = serde_json::from_value(input).unwrap();
        let digest = Digest::parse(&input.digest)?;
        if let Some(content) = input.content {
            digest.check(content.as_bytes())?;
        }
        Ok(json!({ "algorithm": digest.algorithm().as_str(), "encoded": digest.encoded() }))
    }

    fn platform(input: Json) -> Answer {
        let input: Text = serde_json::from_value(input).unwrap();
        let platform = Platform::parse(&input.text)?;
        Ok(json!({
            "os": platform.os(),
            "architecture": platform.architecture(),
            "variant": platform.variant(),
            "written": platform.to_string(),
        }))
    }

    fn manifest(input: Json) -> Answer {
        let input: Manifested = serde_json::from_value(input).unwrap();
        let body = input.body.as_bytes();
        let reading = match input.reading.as_deref() {
            None | Some("strict") => MediaReading::Strict,
            Some("lenient") => MediaReading::Lenient,
            Some(other) => panic!("no such reading: {other}"),
        };
        let entries = match input.entries.as_deref() {
            None | Some("strict") => EntryReading::Strict,
            Some("lenient") => EntryReading::Lenient,
            Some(other) => panic!("no such reading of entries: {other}"),
        };
        let registry = Registry::at("https://registry.example")?
            .media(reading)
            .entries(entries);
        let manifest = Manifest::read(body, input.content_type.as_deref(), &registry)?;
        let mut answer = json!({
            "form": manifest.form().as_str(),
            "media_type": manifest.media_type(),
            "digest": Digest::sha256(body).to_string(),
        });
        let more = match &manifest {
            Manifest::Index(index) => {
                let chosen = match input.platform {
                    Some(text) => index
                        .choose(&Platform::parse(&text)?)?
                        .map(|entry| entry.digest().to_string()),
                    None => None,
                };
                json!({
                    "platforms": index.platforms().map(ToString::to_string).collect::<Vec<_>>(),
                    "chosen": chosen,
                })
            }
            Manifest::Image(image) => json!({
                "config": image.config().digest().to_string(),
                "layers": image.layers().iter().map(|layer| layer.digest().to_string()).collect::<Vec<_>>(),
                "artifact_type": image.artifact_type(),
            }),
            _ => panic!("a form the vectors do not know"),
        };
        if let (Some(answer), Json::Object(more)) = (answer.as_object_mut(), more) {
            answer.extend(more);
        }
        Ok(answer)
    }

    fn response(status: u16, headers: Vec<(&str, String)>, body: &str) -> Response {
        Response::new(status, Headers::received(headers), body)
    }

    fn sent<T>(step: Step<T>) -> Request {
        match step {
            Step::Send(request) => request,
            Step::Done(_) => panic!("the flow is done"),
        }
    }

    fn authorization(request: &Request) -> Option<String> {
        request
            .headers
            .get("authorization")
            .map(|value| value.expose().to_string())
    }

    fn challenge(input: Json) -> Answer {
        let input: Challenged = serde_json::from_value(input).unwrap();
        let mut registry = Registry::at(&input.registry)?.trusting(&input.trusting)?;
        if input.credentials {
            registry =
                registry.credentials(Credentials::new("user", &Secret::new("pass".to_owned()))?);
        }
        let mut session = if input.push {
            Session::push(&registry, &input.repository)?
        } else {
            Session::pull(&registry, &input.repository)?
        };
        let mut flow = session.manifest("latest")?;
        flow.start();
        let challenged = response(401, vec![("WWW-Authenticate", input.challenge)], "");
        let asked = sent(flow.answer(challenged)?);
        let retried = match input.token {
            Some(token) => authorization(&sent(flow.answer(response(200, Vec::new(), &token))?)),
            None => None,
        };
        Ok(json!({
            "asked": asked.url.expose().as_str(),
            "asked_with": authorization(&asked),
            "retried_with": retried,
        }))
    }

    fn credentials(input: Json) -> Answer {
        let input: Login = serde_json::from_value(input).unwrap();
        let credentials = Credentials::new(&input.username, &Secret::new(input.password))?;
        let registry = Registry::at("https://registry.example")?.credentials(credentials);
        let mut session = Session::pull(&registry, "acme/app")?;
        let mut flow = session.manifest("latest")?;
        flow.start();
        let challenged = response(
            401,
            vec![("WWW-Authenticate", r#"Basic realm="Registry""#.to_owned())],
            "",
        );
        Ok(json!(authorization(&sent(flow.answer(challenged)?))))
    }

    fn paging(page_by: Option<&str>) -> PageBy {
        match page_by {
            None | Some("link") => PageBy::Link,
            Some("last") => PageBy::Last,
            Some(other) => panic!("no such paging: {other}"),
        }
    }

    /// The URL of every page `flow` asks for as it is handed `pages`, and
    /// what it found: the names of its entries, and whether it lists more,
    /// where `alone` it read its first page alone.
    fn listed<
        T: ToString,
        F: Flow<Output = Option<lunarlight_oci::Listing<T>>, Error = lunarlight_oci::Error>,
    >(
        mut flow: F,
        pages: Vec<Page>,
        key: &str,
        alone: bool,
    ) -> Answer {
        let mut asked = vec![flow.start().url.expose().to_string()];
        for page in pages {
            let headers = page
                .link
                .map(|link| vec![("Link", link)])
                .unwrap_or_default();
            match flow.answer(response(page.status, headers, &page.body))? {
                Step::Send(request) => asked.push(request.url.expose().to_string()),
                Step::Done(listing) => {
                    let names = listing.as_ref().map(|listing| {
                        listing
                            .entries()
                            .iter()
                            .map(ToString::to_string)
                            .collect::<Vec<_>>()
                    });
                    let passed_over = listing
                        .as_ref()
                        .map(|listing| listing.passed_over().clone())
                        .unwrap_or_default();
                    let mut answer = json!({ key: names, "asked": asked });
                    if let (true, Some(listing), Some(answer)) =
                        (alone, listing, answer.as_object_mut())
                    {
                        answer.insert("more".to_owned(), json!(listing.more()));
                    }
                    if passed_over.count() > 0
                        && let Some(answer) = answer.as_object_mut()
                    {
                        answer.insert(
                            "passed_over".to_owned(),
                            json!({ "names": passed_over.names(), "count": passed_over.count() }),
                        );
                    }
                    return Ok(answer);
                }
            }
        }
        panic!("the listing asked for more pages than the case gives: {asked:?}");
    }

    fn tags(input: Json) -> Answer {
        let input: Paged = serde_json::from_value(input).unwrap();
        let registry = Registry::at("https://registry.example")?
            .limits(Limits::default().page(input.page))
            .page_by(paging(input.page_by.as_deref()));
        let mut session = Session::pull(&registry, "acme/app")?;
        let flow = session.tags();
        match input.first_page {
            Some(n) => listed(flow.first_page(n), input.pages, "tags", true),
            None => listed(flow, input.pages, "tags", false),
        }
    }

    fn catalog(input: Json) -> Answer {
        let input: Catalogued = serde_json::from_value(input).unwrap();
        let mut limits = Limits::default().page(input.page);
        if let Some(most) = input.repositories {
            limits = limits.repositories(most);
        }
        let registry = Registry::at("https://registry.example")?
            .limits(limits)
            .page_by(paging(input.page_by.as_deref()));
        let flow = registry.catalog();
        match input.first_page {
            Some(n) => listed(flow.first_page(n), input.pages, "repositories", true),
            None => listed(flow, input.pages, "repositories", false),
        }
    }

    fn signatures(input: Json) -> Answer {
        let input: Referring = serde_json::from_value(input).unwrap();
        let registry = Registry::at("https://registry.example")?;
        let mut session = Session::pull(&registry, "acme/app")?;
        let subject = Digest::parse(&input.subject)?;
        let mut flow = session.signatures(&subject);
        let mut asked = vec![flow.start().url.expose().to_string()];
        for page in input.answers {
            match flow.answer(response(page.status, Vec::new(), &page.body))? {
                Step::Send(request) => asked.push(request.url.expose().to_string()),
                Step::Done(found) => {
                    let found: Vec<Json> = found
                        .iter()
                        .map(|signed| {
                            json!({
                                "form": signed.form().as_str(),
                                "media_type": signed.layer().media_type(),
                                "digest": signed.layer().digest().to_string(),
                                "annotations": signed.annotations(),
                                "bytes": String::from_utf8(signed.bytes().to_vec()).unwrap(),
                            })
                        })
                        .collect();
                    return Ok(json!({ "signatures": found, "asked": asked }));
                }
            }
        }
        panic!("the flow asked for more than the case answers: {asked:?}");
    }

    fn referrers(input: Json) -> Answer {
        let input: Referring = serde_json::from_value(input).unwrap();
        let mut limits = Limits::default();
        if let Some(most) = input.referrers {
            limits = limits.referrers(most);
        }
        let registry = Registry::at("https://registry.example")?.limits(limits);
        let mut session = Session::pull(&registry, "acme/app")?;
        let subject = Digest::parse(&input.subject)?;
        let mut flow = session.referrers(&subject, input.artifact_type.as_deref());
        let mut asked = vec![flow.start().url.expose().to_string()];
        for page in input.answers {
            let headers = page
                .link
                .map(|link| vec![("Link", link)])
                .unwrap_or_default();
            match flow.answer(response(page.status, headers, &page.body))? {
                Step::Send(request) => asked.push(request.url.expose().to_string()),
                Step::Done(found) => {
                    let found: Vec<Json> = found
                        .iter()
                        .map(|referrer| {
                            json!({
                                "media_type": referrer.media_type(),
                                "digest": referrer.digest().to_string(),
                                "size": referrer.size(),
                                "artifact_type": referrer.artifact_type(),
                                "annotations": referrer.annotations(),
                            })
                        })
                        .collect();
                    return Ok(json!({ "referrers": found, "asked": asked }));
                }
            }
        }
        panic!("the flow asked for more than the case answers: {asked:?}");
    }

    /// What a flow that asks one request makes of `response` to it.
    fn once<F: Flow<Error = lunarlight_oci::Error>>(
        mut flow: F,
        response: Response,
    ) -> Result<F::Output, lunarlight_oci::Error> {
        flow.start();
        match flow.answer(response)? {
            Step::Done(found) => Ok(found),
            Step::Send(_) => panic!("the flow asks for more"),
        }
    }

    fn exists(input: Json) -> Answer {
        let input: Existing = serde_json::from_value(input).unwrap();
        let mut session = Session::pull(&Registry::at("https://registry.example")?, "acme/app")?;
        let headers = input
            .headers
            .iter()
            .map(|(name, value)| (name.as_str(), value.clone()));
        let response = response(input.status, headers.collect(), "");
        let length = once(session.exists(Artifact::config().digest()), response)?;
        Ok(json!(length))
    }

    fn mount(input: Json) -> Answer {
        let input: Mounting = serde_json::from_value(input).unwrap();
        let mut session = Session::push(&Registry::at("https://registry.example")?, "acme/app")?;
        let mut flow = session.mount(Artifact::config().digest(), &input.from)?;
        let Some(content) = input.content else {
            let asked = flow.start().url.expose().to_string();
            let mounted = once(flow, response(input.status, Vec::new(), ""))?;
            return Ok(json!({ "asked": asked, "mounted": mounted }));
        };
        let mut flow = flow.or_upload(media::OCI_EMPTY, content.into_bytes())?;
        let asked = flow.start().url.expose().to_string();
        let headers = input
            .location
            .map(|location| vec![("Location", location)])
            .unwrap_or_default();
        let (put, pushed) = match flow.answer(response(input.status, headers, ""))? {
            Step::Done(pushed) => (None, pushed),
            Step::Send(put) => {
                let stored = input
                    .stored
                    .expect("the case says how the upload is answered");
                match flow.answer(response(stored, Vec::new(), ""))? {
                    Step::Done(pushed) => (Some(put.url.expose().to_string()), pushed),
                    Step::Send(_) => panic!("the flow asks for more"),
                }
            }
        };
        Ok(json!({
            "asked": asked,
            "pushed": if pushed.mounted() { "mounted" } else { "uploaded" },
            "put": put,
            "digest": pushed.descriptor().digest().to_string(),
            "size": pushed.descriptor().size(),
        }))
    }

    fn blob(input: Json) -> Answer {
        let input: Blobbed = serde_json::from_value(input).unwrap();
        let registry = Registry::at("https://registry.example")?
            .redirecting(["https://blobs.example"])?
            .redirecting_below(&input.below)?;
        let mut session = Session::pull(&registry, "acme/app")?;
        let mut flow = session.blob(Artifact::config().digest(), None)?;
        let shown = |request: &Request| json!({ "url": request.url.expose().as_str(), "authorization": authorization(request) });
        let mut asked = vec![shown(&flow.start())];
        for answer in input.answers {
            let headers = answer
                .headers
                .iter()
                .map(|(name, value)| (name.as_str(), value.clone()))
                .collect();
            let body = answer.body.unwrap_or_default();
            match flow.answer(response(answer.status, headers, &body))? {
                Step::Send(request) => asked.push(shown(&request)),
                Step::Done(blob) => {
                    let blob = blob.map(|bytes| String::from_utf8(bytes).unwrap());
                    return Ok(json!({ "blob": blob, "asked": asked }));
                }
            }
        }
        panic!("the blob asked for more than the case answers: {asked:?}");
    }

    fn renewal(input: Json) -> Answer {
        let input: Renewing = serde_json::from_value(input).unwrap();
        let clock = StoppedClock::default();
        let registry = Registry::at("https://registry.example")?.clock(clock.clone());
        let registry = match &input.only_to {
            Some(hosts) => {
                let password: Secret<String> = Secret::new("hunter2");
                let password = password.only_to(hosts).unwrap();
                registry.credentials(Credentials::new("robot", &password)?)
            }
            None => registry,
        };
        let mut session = Session::pull(&registry, "acme/app")?;
        {
            let mut flow = session.manifest("v1")?;
            flow.start();
            let challenge =
                r#"Bearer realm="https://registry.example/token",service="registry.example""#;
            sent(flow.answer(response(
                401,
                vec![("WWW-Authenticate", challenge.to_owned())],
                "",
            ))?);
            sent(flow.answer(response(200, Vec::new(), &input.token))?);
        }
        clock.advance(Duration::from_secs(input.elapsed));
        let mut flow = session.manifest("v2")?;
        let first = flow.start();
        let asked = match input.refused {
            None => Some(first),
            Some(status) => match flow.answer(response(status, Vec::new(), ""))? {
                Step::Send(request) => Some(request),
                Step::Done(_) => None,
            },
        };
        let mut answer = json!({
            "asked": asked.as_ref().map(|request| request.url.expose().to_string()),
        });
        if input.only_to.is_some() {
            let refused = asked.as_ref().and_then(Request::misdirected);
            answer["misdirected"] = refused.map_or(
                Json::Null,
                |refused| json!({ "kind": refused.kind(), "host": refused.host() }),
            );
        }
        Ok(answer)
    }

    fn answer(case: &str, input: Json) -> Json {
        let answer = match case.split('/').next() {
            Some("reference") => reference(input),
            Some("digest") => digest(input),
            Some("platform") => platform(input),
            Some("manifest") => manifest(input),
            Some("challenge") => challenge(input),
            Some("credentials") => credentials(input),
            Some("tags") => tags(input),
            Some("catalog") => catalog(input),
            Some("referrers") => referrers(input),
            Some("signatures") => signatures(input),
            Some("exists") => exists(input),
            Some("blob") => blob(input),
            Some("mount") => mount(input),
            Some("renewal") => renewal(input),
            _ => panic!("{case}: no such kind of case"),
        };
        match answer {
            Ok(answer) => json!({ "ok": answer }),
            Err(error) => json!({ "error": error.kind() }),
        }
    }

    #[test]
    fn every_vector_is_answered_as_it_expects() {
        lunarlight_testkit::vectors::answer_vectors(
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/oci"),
            "oci",
            |vector: Vector| {
                let answer = answer(&vector.case, vector.input);
                (vector.expect, answer)
            },
        )
        .unwrap();
    }
}
