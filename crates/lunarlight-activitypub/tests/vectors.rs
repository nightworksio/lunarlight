//! The shared vectors of `vectors/activitypub/`, run through this crate.
//!
//! # The shape of a vector
//!
//! A case's kind is told by its first directory. Where `input` has
//! `rules`, it is `{ "http", "ports", "assumed" }`, each `false` where it
//! is left out: whether an id may be plain HTTP, may name a port, and
//! whether a document that names no context is read as Activity Streams.
//!
//! - `id/…`: `input` is `{ "id" }`. `expect` is `{ "ok": { "origin",
//!   "document" } }`: the id's origin, and the id without its fragment.
//! - `media/…`: `input` is `{ "content_type" }`, or `null` for none, and
//!   may say `reading`: `strict`, as it is where it says nothing, or
//!   `lenient`. `expect` is `{ "ok": <whether it is ActivityPub JSON> }`.
//! - `actor/…`: an actor's document, fetched from `id`. `input` is
//!   `{ "id", "body" }`. `expect` is `{ "ok": { "id", "type",
//!   "preferred_username", "name", "inbox", "shared_inbox", "delivered",
//!   "outbox", "followers", "following", "keys" } }`, each key
//!   `{ "id", "owner" }`, and what is not given `null`.
//! - `key/…`: the document `key_id` names, `body`, and where it names the
//!   key's owner, the owner's own document, `owner`. `input` is
//!   `{ "key_id", "body" }` and may have `owner`. `expect` is `{ "ok": {
//!   "actor", "claimed", "key": { "type", "bits" } } }`: the actor that
//!   holds the key, whether its owner was named by another document than
//!   its own, and the key's type, as `lunarlight-crypto` names it, and
//!   size. A claimed key with no `owner` given answers its owner as the
//!   `actor`.
//! - `activity/…`: `input` is `{ "body" }`. `expect` is `{ "ok": { "type",
//!   "id", "actor", "object" } }`, `object` `null` or `{ "id", "type",
//!   "actor", "object" }`.
//! - `inbox/…`: a delivery to the inbox of `host`, checked at `now` and,
//!   once signed as the inbox demands, verified with the key that the
//!   document `key_document` (and where it names the key's owner,
//!   `owner_document`) holds. `input` is `{ "host", "method", "path",
//!   "headers", "body", "now", "key_document" }`, `headers` a list of
//!   `[name, value]`, and may have `owner_document` and `window`, the
//!   window either side of now in seconds, 300 where it is left out. A
//!   case with `kept`, `{ "key_id", "actor", "pem" }`, a key kept from an
//!   earlier delivery, is verified with that key and gives no document.
//!   `expect` is `{ "ok": { "actor", "key_id", "type", "name" } }`: the
//!   sender, the key it signed with, its activity's type, and the
//!   delivery's name in hexadecimal. The cases of `inbox/named/` are one
//!   delivery each, or two that hold for the same signing string. Those of
//!   `inbox/rfc9421/` are signed by RFC 9421.
//! - `webfinger/request/…`: `input` is `{ "resource", "rels" }`, and may
//!   have `agent`, who the request says sends it, `vectors` where it is
//!   left out. `expect` is `{ "ok": { "url" } }`, the URL asked.
//! - `webfinger/asked/…`: `input` is `{ "query" }`, a request's query.
//!   `expect` is `{ "ok": { "resource", "host", "rels" } }`.
//! - `webfinger/read/…`: `input` is `{ "body" }` and may have `resource`.
//!   `expect` is `{ "ok": { "subject", "aliases", "links", "actor",
//!   "names" } }`: each link `{ "rel", "type", "href", "template" }`, the
//!   actor's id or `null`, and whether it names `resource`, `null` where
//!   none is given.
//! - `webfinger/written/…`: `input` is `{ "body" }`, a JRD read and
//!   written back. `expect` is `{ "ok": <the JSON text written> }`, the
//!   same bytes in every language.
//! - `nodeinfo/located/…`: `input` is `{ "body" }`, a discovery document.
//!   `expect` is `{ "ok": { "version", "href" } }`.
//! - `nodeinfo/read/…`: `input` is `{ "body" }`. `expect` is `{ "ok": {
//!   "version", "software": { "name", "version", "repository",
//!   "homepage" }, "protocols", "open_registrations", "usage": { "users",
//!   "active_half_year", "active_month", "local_posts" }, "node_name" } }`.
//! - `nodeinfo/written/…`: `input` is `{ "body" }`, a document read and
//!   written back in schema 2.1, and may have `metadata`, a list of
//!   `[name, value]` the server's own metadata is written with, each value
//!   any JSON. `expect` is `{ "ok": <the JSON text written> }`.
//! - `nodeinfo/ordered/…`: `input` is `{ "body", "order", "metadata" }`,
//!   a document read and written back in schema 2.1 in `order`, `schema`
//!   or `sorted`, with `metadata`, a list of `[name, text]`, each text a
//!   value written as JSON already, written in as it is or, sorted, read
//!   and sorted. `expect` is `{ "ok": <the JSON text written> }`.
//! - `nodeinfo/links/…`: `input` is `{ "href" }`. `expect` is `{ "ok":
//!   <the discovery document written> }`.
//! - `outbox/deliver/…`: `body` delivered to `inbox` by `agent`, signed
//!   with `key`, a JWK, whose id is `key_id`, at `now`. `input` is
//!   `{ "inbox", "body", "key_id", "key", "now", "agent" }`. `expect` is
//!   `{ "ok": { "method", "url", "headers", "held" } }`, the request as it is
//!   sent, `headers` a list of `[name, value]` in order, and `held` the
//!   names of those whose value a log does not show, as it is a secret.
//!   It may have `message`, `true` where it is signed by RFC 9421 and
//!   `false` where it is left out, signed by the draft.
//! - `outbox/fetch/…`: the document `id` names, fetched by `agent` and
//!   signed as a delivery is. `input` is `{ "id", "key_id", "key", "now",
//!   "agent" }`, and may have `message`, and `expect` as for a delivery.
//! - `outbox/sign/…`: a `POST` of `body` to `url`, a URL of any scheme,
//!   with no header, signed as a delivery is. `input` is `{ "url", "body",
//!   "key_id", "key", "now" }`, and `expect` as for a delivery.
//! - `outbox/outcome/…`: an inbox's answer to a delivery. `input` is
//!   `{ "status", "headers" }`. `expect` is `{ "ok": { "outcome", "retry_after",
//!   "status" } }`: `delivered`, `gone`, `later` or `refused`, the wait a
//!   later one names in seconds, and the status a refused one answered,
//!   each `null` where it is not given.
//!
//! An error is its kind, as `Error::kind` writes it. A request whose
//! `agent` cannot be written as one header is refused by the kind of
//! `lunarlight-http`'s `HeaderError` and the byte it is at, `at`, as
//! `http`'s `call/request/` vectors write one: the crate holds the request
//! as one no client sends, and every other language refuses it as it is
//! made.

#[cfg(test)]
mod runner {
    use jiff::{SignedDuration, Timestamp};
    use lunarlight_activitypub::nodeinfo::{self, Located, NodeInfo};
    use lunarlight_activitypub::outbox::{self, Outcome};
    use lunarlight_activitypub::webfinger::{self, Jrd, Resource};
    use lunarlight_activitypub::{
        Activity, Actor, Context, Delivery, Found, Ids, Inbox, Limits, Owned, Rules, document_of,
        fetch, key, media,
    };
    use lunarlight_crypto::{Jwk, PublicKey};
    use lunarlight_crypto_rustcrypto::RustCrypto;
    use lunarlight_http::{Headers, MediaReading, Method, Request, Response};
    use lunarlight_json::New;
    use lunarlight_secret::SecretText;
    use lunarlight_testkit::vectors::Vector;
    use lunarlight_testkit::{FakeRandom, StoppedClock, answered};
    use serde::Deserialize;
    use serde_json::{Value as Json, json};

    #[derive(Deserialize, Default)]
    #[serde(deny_unknown_fields, default)]
    struct Ruled {
        http: bool,
        ports: bool,
        assumed: bool,
    }

    impl Ruled {
        fn rules(&self) -> Rules {
            let mut ids = Ids::new();
            if self.http {
                ids = ids.with_http();
            }
            if self.ports {
                ids = ids.with_ports();
            }
            Rules {
                ids,
                context: if self.assumed {
                    Context::Assumed
                } else {
                    Context::Required
                },
                ..Rules::new()
            }
        }
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Identified {
        id: String,
        #[serde(default)]
        rules: Ruled,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Typed {
        content_type: Option<String>,
        reading: Option<String>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Described {
        id: String,
        body: String,
        #[serde(default)]
        rules: Ruled,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Keyed {
        key_id: String,
        body: String,
        owner: Option<String>,
        #[serde(default)]
        rules: Ruled,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Linked {
        href: String,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Bodied {
        body: String,
        resource: Option<String>,
        #[serde(default)]
        rules: Ruled,
        #[serde(default)]
        metadata: Vec<(String, Json)>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Ordered {
        body: String,
        order: String,
        metadata: Vec<(String, String)>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Delivered {
        host: String,
        method: String,
        path: String,
        headers: Vec<(String, String)>,
        body: String,
        now: String,
        key_document: Option<String>,
        owner_document: Option<String>,
        kept: Option<Keeping>,
        window: Option<i64>,
        #[serde(default)]
        rules: Ruled,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Keeping {
        key_id: String,
        actor: String,
        pem: String,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Asking {
        resource: String,
        #[serde(default)]
        rels: Vec<String>,
        agent: Option<String>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Queried {
        query: String,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Signing {
        inbox: Option<String>,
        body: Option<String>,
        id: Option<String>,
        key_id: String,
        key: Json,
        now: String,
        agent: String,
        #[serde(default)]
        rules: Ruled,
        #[serde(default)]
        message: bool,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Unchecked {
        url: String,
        body: String,
        key_id: String,
        key: Json,
        now: String,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Answered {
        status: u16,
        headers: Vec<(String, String)>,
    }

    /// Why a case is refused: by the crate, or for a header of a request it
    /// made that no client sends.
    type Refused = lunarlight_testkit::vectors::Refused<lunarlight_activitypub::Error>;

    type Answer = Result<Json, Refused>;

    fn id(input: Json) -> Answer {
        let input: Identified = serde_json::from_value(input).unwrap();
        let origin = input.rules.rules().ids.origin(&input.id).ok_or(
            lunarlight_activitypub::Error::from(lunarlight_activitypub::Kind::BadId),
        )?;
        Ok(json!({ "origin": origin, "document": document_of(&input.id) }))
    }

    fn media(input: Json) -> Json {
        let input: Typed = serde_json::from_value(input).unwrap();
        let reading = match input.reading.as_deref() {
            None | Some("strict") => MediaReading::Strict,
            Some("lenient") => MediaReading::Lenient,
            Some(other) => panic!("{other} is no reading"),
        };
        json!(media::is_activity_json(
            input.content_type.as_deref(),
            reading
        ))
    }

    fn actor(input: Json) -> Answer {
        let input: Described = serde_json::from_value(input).unwrap();
        let actor = Actor::read(input.body.as_bytes(), &input.id, &input.rules.rules())?;
        let keys: Vec<Json> = actor
            .keys()
            .iter()
            .map(|key| json!({ "id": key.id(), "owner": key.owner() }))
            .collect();
        Ok(json!({
            "id": actor.id(),
            "type": actor.kind(),
            "preferred_username": actor.preferred_username(),
            "name": actor.name(),
            "inbox": actor.inbox(),
            "shared_inbox": actor.shared_inbox(),
            "delivered": actor.delivered(),
            "outbox": actor.outbox(),
            "followers": actor.followers(),
            "following": actor.following(),
            "keys": keys,
        }))
    }

    fn held(actor: &str, claimed: bool, key: &lunarlight_crypto::PublicKey) -> Json {
        json!({
            "actor": actor,
            "claimed": claimed,
            "key": { "type": key.kind().name(), "bits": key.bits() },
        })
    }

    fn keyed(input: Json) -> Answer {
        let input: Keyed = serde_json::from_value(input).unwrap();
        let rules = input.rules.rules();
        match key(input.body.as_bytes(), &input.key_id, &rules)? {
            Found::Held(owned) => Ok(held(owned.actor(), false, owned.key())),
            Found::Claimed(claimed) => match input.owner {
                Some(document) => {
                    let owned = claimed.confirm(document.as_bytes(), &rules)?;
                    Ok(held(owned.actor(), true, owned.key()))
                }
                None => Ok(json!({ "actor": claimed.owner(), "claimed": true, "key": null })),
            },
        }
    }

    fn activity(input: Json) -> Answer {
        let input: Bodied = serde_json::from_value(input).unwrap();
        let activity = Activity::read(input.body.as_bytes(), &input.rules.rules())?;
        let object = activity.object().map(|object| {
            json!({
                "id": object.id(),
                "type": object.kind(),
                "actor": object.actor(),
                "object": object.object(),
            })
        });
        Ok(json!({
            "type": activity.kind(),
            "id": activity.id(),
            "actor": activity.actor(),
            "object": object,
        }))
    }

    /// The key `document` holds for `key_id`, confirmed by `listing`, its
    /// owner's document, where it names one.
    fn fetched(
        document: &str,
        listing: Option<&str>,
        key_id: &str,
        rules: &Rules,
    ) -> Result<Owned, lunarlight_activitypub::Error> {
        match key(document.as_bytes(), key_id, rules)? {
            Found::Held(owned) => Ok(owned),
            Found::Claimed(claimed) => {
                let listing = listing
                    .expect("the key's document names its owner, whose document the case gives");
                claimed.confirm(listing.as_bytes(), rules)
            }
        }
    }

    fn inbox(input: Json) -> Answer {
        let input: Delivered = serde_json::from_value(input).unwrap();
        let rules = input.rules.rules();
        let headers = Headers::received(input.headers);
        let delivery = Delivery {
            method: &input.method,
            path: &input.path,
            headers: &headers,
            body: input.body.as_bytes(),
        };
        let inbox =
            Inbox::new(&input.host).within(SignedDuration::from_secs(input.window.unwrap_or(300)));
        let signed = inbox.check(
            delivery,
            &StoppedClock::at(input.now.parse::<Timestamp>().unwrap()),
        )?;
        let asked = signed.fetch(&rules, "vectors")?;
        assert_eq!(asked.url.expose().as_str(), document_of(signed.key_id()));
        let owned = match (&input.kept, &input.key_document) {
            (Some(kept), None) => {
                let key = PublicKey::from_pem(&kept.pem).expect("the kept key is one");
                Owned::kept(&kept.key_id, &kept.actor, key, &rules)?
            }
            (None, Some(document)) => {
                let listing = input.owner_document.as_deref();
                fetched(document, listing, signed.key_id(), &rules)?
            }
            _ => panic!("a case gives the key's document or a kept key"),
        };
        let verified = answered(signed.verify(&RustCrypto::verifying(), &owned, &rules))
            .expect("a check through the library answers at once")?;
        Ok(json!({
            "actor": verified.actor(),
            "key_id": signed.key_id(),
            "type": verified.activity().kind(),
            "name": verified.name().hex(),
        }))
    }

    fn webfinger(case: &str, input: Json) -> Answer {
        match case.split('/').nth(1) {
            Some("request") => {
                let input: Asking = serde_json::from_value(input).unwrap();
                let resource = Resource::parse(&input.resource)?;
                let rels: Vec<&str> = input.rels.iter().map(String::as_str).collect();
                let agent = input.agent.as_deref().unwrap_or("vectors");
                let request = Refused::sendable(webfinger::request(
                    &resource,
                    &rels,
                    agent,
                    Limits::default(),
                ))?;
                Ok(json!({ "url": request.url.expose().as_str() }))
            }
            Some("asked") => {
                let input: Queried = serde_json::from_value(input).unwrap();
                let (resource, rels) = webfinger::asked(&input.query)?;
                Ok(json!({ "resource": resource.uri(), "host": resource.host(), "rels": rels }))
            }
            Some("written") => {
                let input: Bodied = serde_json::from_value(input).unwrap();
                Ok(json!(
                    Jrd::read(input.body.as_bytes(), Limits::default())?.to_json()
                ))
            }
            Some("read") => {
                let input: Bodied = serde_json::from_value(input).unwrap();
                let jrd = Jrd::read(input.body.as_bytes(), Limits::default())?;
                let names = input
                    .resource
                    .map(|resource| Resource::parse(&resource).map(|resource| jrd.names(&resource)))
                    .transpose()?;
                let links: Vec<Json> = jrd
                    .links()
                    .iter()
                    .map(|link| {
                        json!({
                            "rel": link.rel(),
                            "type": link.kind(),
                            "href": link.href(),
                            "template": link.template(),
                        })
                    })
                    .collect();
                Ok(json!({
                    "subject": jrd.subject(),
                    "aliases": jrd.aliases(),
                    "links": links,
                    "actor": jrd.actor(MediaReading::Strict).ok(),
                    "names": names,
                }))
            }
            _ => panic!("{case}: no such kind of case"),
        }
    }

    fn nodeinfo(case: &str, input: Json) -> Answer {
        if case.split('/').nth(1) == Some("links") {
            let input: Linked = serde_json::from_value(input).unwrap();
            return Ok(json!(nodeinfo::links(&input.href)));
        }
        if case.split('/').nth(1) == Some("ordered") {
            let input: Ordered = serde_json::from_value(input).unwrap();
            let metadata: Vec<(&str, New<'_>)> = input
                .metadata
                .iter()
                .map(|(name, text)| (name.as_str(), New::Raw(text)))
                .collect();
            let info = NodeInfo::read(input.body.as_bytes(), Limits::default())?;
            return match input.order.as_str() {
                "schema" => Ok(json!(info.to_json_with(&metadata))),
                "sorted" => Ok(json!(info.to_json_sorted_with(&metadata)?)),
                other => panic!("{case}: no such order as {other}"),
            };
        }
        let input: Bodied = serde_json::from_value(input).unwrap();
        match case.split('/').nth(1) {
            Some("written") => {
                let written: Vec<(&str, String)> = input
                    .metadata
                    .iter()
                    .map(|(name, value)| (name.as_str(), value.to_string()))
                    .collect();
                let metadata: Vec<(&str, New<'_>)> = written
                    .iter()
                    .map(|(name, value)| (*name, New::Raw(value)))
                    .collect();
                let info = NodeInfo::read(input.body.as_bytes(), Limits::default())?;
                Ok(json!(info.to_json_with(&metadata)))
            }
            Some("located") => {
                let located = Located::read(input.body.as_bytes(), Limits::default())?;
                Ok(json!({ "version": located.version(), "href": located.href() }))
            }
            Some("read") => {
                let info = NodeInfo::read(input.body.as_bytes(), Limits::default())?;
                Ok(json!({
                    "version": info.version,
                    "software": {
                        "name": info.software.name,
                        "version": info.software.version,
                        "repository": info.software.repository,
                        "homepage": info.software.homepage,
                    },
                    "protocols": info.protocols,
                    "open_registrations": info.open_registrations,
                    "usage": {
                        "users": info.usage.users,
                        "active_half_year": info.usage.active_half_year,
                        "active_month": info.usage.active_month,
                        "local_posts": info.usage.local_posts,
                    },
                    "node_name": info.node_name,
                }))
            }
            _ => panic!("{case}: no such kind of case"),
        }
    }

    fn signed(request: Request, key_id: &str, key: &Json, now: &str, message: bool) -> Answer {
        let key = Jwk::read(key.to_string().as_bytes()).unwrap();
        let crypto = RustCrypto::new(FakeRandom::seeded(7));
        let clock = StoppedClock::at(now.parse::<Timestamp>().unwrap());
        let key = key.private().unwrap();
        let signed = if message {
            answered(outbox::sign_message(request, key_id, &crypto, key, &clock))
        } else {
            answered(outbox::sign(request, key_id, &crypto, key, &clock))
        }
        .expect("a signature through the library is made at once")?;
        let headers: Vec<Json> = signed
            .headers
            .iter()
            .map(|(name, value)| json!([name, value.expose().to_string()]))
            .collect();
        let is_held = |value: &SecretText| value.to_string() != value.expose().as_str();
        let held: Vec<&str> = signed
            .headers
            .iter()
            .filter(|(_, value)| is_held(value))
            .map(|(name, _)| name.as_str())
            .collect();
        Ok(json!({
            "method": signed.method.as_str(),
            "url": signed.url.expose().as_str(),
            "headers": headers,
            "held": held,
        }))
    }

    fn outbox(case: &str, input: Json) -> Answer {
        if case.split('/').nth(1) == Some("outcome") {
            let input: Answered = serde_json::from_value(input).unwrap();
            let response = Response::new(input.status, Headers::received(input.headers), "");
            let outcome = outbox::outcome(&response);
            let (retry_after, status) = match outcome {
                Outcome::Later { retry_after } => {
                    (retry_after.map(|wait| wait.as_secs_f64()), None)
                }
                Outcome::Refused { status } => (None, Some(status)),
                _ => (None, None),
            };
            return Ok(json!({
                "outcome": outcome.name(),
                "retry_after": retry_after,
                "status": status,
            }));
        }
        if case.split('/').nth(1) == Some("sign") {
            let input: Unchecked = serde_json::from_value(input).unwrap();
            let request = Request::new(Method::Post, SecretText::plain(input.url))
                .body(input.body.into_bytes());
            return signed(request, &input.key_id, &input.key, &input.now, false);
        }
        let input: Signing = serde_json::from_value(input).unwrap();
        let rules = input.rules.rules();
        let request = match case.split('/').nth(1) {
            Some("deliver") => outbox::delivery(
                input.inbox.as_deref().unwrap(),
                input.body.as_deref().unwrap().as_bytes(),
                rules.ids,
                &input.agent,
            )?,
            Some("fetch") => fetch(input.id.as_deref().unwrap(), &rules, &input.agent)?,
            _ => panic!("{case}: no such kind of case"),
        };
        signed(
            Refused::sendable(request)?,
            &input.key_id,
            &input.key,
            &input.now,
            input.message,
        )
    }

    fn answer(case: &str, input: Json) -> Json {
        let answer = match case.split('/').next() {
            Some("id") => id(input),
            Some("media") => Ok(media(input)),
            Some("actor") => actor(input),
            Some("key") => keyed(input),
            Some("activity") => activity(input),
            Some("inbox") => inbox(input),
            Some("webfinger") => webfinger(case, input),
            Some("nodeinfo") => nodeinfo(case, input),
            Some("outbox") => outbox(case, input),
            _ => panic!("{case}: no such kind of case"),
        };
        match answer {
            Ok(answer) => json!({ "ok": answer }),
            Err(refused) => refused.answer(|error| json!({ "error": error.kind() })),
        }
    }

    #[test]
    fn every_vector_is_answered_as_it_expects() {
        lunarlight_testkit::vectors::answer_vectors(
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/activitypub"),
            "activitypub",
            |vector: Vector| {
                let answer = answer(&vector.case, vector.input);
                (vector.expect, answer)
            },
        )
        .unwrap();
    }
}
