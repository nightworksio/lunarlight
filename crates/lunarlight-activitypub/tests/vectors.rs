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
//! - `media/…`: `input` is `{ "content_type" }`, or `null` for none.
//!   `expect` is `{ "ok": <whether it is ActivityPub JSON> }`.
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
//!   window either side of now in seconds, 300 where it is left out.
//!   `expect` is `{ "ok": { "actor", "key_id", "type" } }`: the sender,
//!   the key it signed with, and its activity's type.
//! - `webfinger/request/…`: `input` is `{ "resource", "rels" }`. `expect`
//!   is `{ "ok": { "url" } }`, the URL asked.
//! - `webfinger/asked/…`: `input` is `{ "query" }`, a request's query.
//!   `expect` is `{ "ok": { "resource", "host", "rels" } }`.
//! - `webfinger/read/…`: `input` is `{ "body" }` and may have `resource`.
//!   `expect` is `{ "ok": { "subject", "aliases", "links", "actor",
//!   "names" } }`: each link `{ "rel", "type", "href", "template" }`, the
//!   actor's id or `null`, and whether it names `resource`, `null` where
//!   none is given.
//! - `nodeinfo/located/…`: `input` is `{ "body" }`, a discovery document.
//!   `expect` is `{ "ok": { "version", "href" } }`.
//! - `nodeinfo/read/…`: `input` is `{ "body" }`. `expect` is `{ "ok": {
//!   "version", "software": { "name", "version", "repository",
//!   "homepage" }, "protocols", "open_registrations", "usage": { "users",
//!   "active_half_year", "active_month", "local_posts" }, "node_name" } }`.
//!
//! An error is its kind, as `Error::kind` writes it.

#[cfg(test)]
mod runner {
    use jiff::{SignedDuration, Timestamp};
    use lunarlight_activitypub::nodeinfo::{Located, NodeInfo};
    use lunarlight_activitypub::webfinger::{self, Jrd, Resource};
    use lunarlight_activitypub::{
        Activity, Actor, Context, Delivery, Found, Ids, Inbox, Limits, Rules, document_of, key,
        media,
    };
    use lunarlight_crypto_rustcrypto::RustCrypto;
    use lunarlight_http::Headers;
    use lunarlight_testkit::vectors::answer_every;
    use lunarlight_testkit::{FakeClock, answered};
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
    struct Bodied {
        body: String,
        resource: Option<String>,
        #[serde(default)]
        rules: Ruled,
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
        key_document: String,
        owner_document: Option<String>,
        window: Option<i64>,
        #[serde(default)]
        rules: Ruled,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Asking {
        resource: String,
        #[serde(default)]
        rels: Vec<String>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Queried {
        query: String,
    }

    type Answer = Result<Json, lunarlight_activitypub::Error>;

    fn id(input: Json) -> Answer {
        let input: Identified = serde_json::from_value(input).unwrap();
        let origin = input
            .rules
            .rules()
            .ids
            .origin(&input.id)
            .ok_or(lunarlight_activitypub::Kind::BadId)?;
        Ok(json!({ "origin": origin, "document": document_of(&input.id) }))
    }

    fn media(input: Json) -> Json {
        let input: Typed = serde_json::from_value(input).unwrap();
        json!(media::is_activity_json(input.content_type.as_deref()))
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
            &FakeClock::at(input.now.parse::<Timestamp>().unwrap()),
        )?;
        let asked = signed.fetch(&rules, "vectors")?;
        assert_eq!(asked.url.expose().as_str(), document_of(signed.key_id()));
        let owned = match key(input.key_document.as_bytes(), signed.key_id(), &rules)? {
            Found::Held(owned) => owned,
            Found::Claimed(claimed) => {
                let owner = input
                    .owner_document
                    .expect("the key's document names its owner, whose document the case gives");
                claimed.confirm(owner.as_bytes(), &rules)?
            }
        };
        let verified = answered(signed.verify(&RustCrypto::verifying(), &owned, &rules))
            .expect("a check through the library answers at once")?;
        Ok(json!({
            "actor": verified.actor(),
            "key_id": signed.key_id(),
            "type": verified.activity().kind(),
        }))
    }

    fn webfinger(case: &str, input: Json) -> Answer {
        match case.split('/').nth(1) {
            Some("request") => {
                let input: Asking = serde_json::from_value(input).unwrap();
                let resource = Resource::parse(&input.resource)?;
                let rels: Vec<&str> = input.rels.iter().map(String::as_str).collect();
                let request = webfinger::request(&resource, &rels, "vectors", Limits::default());
                Ok(json!({ "url": request.url.expose().as_str() }))
            }
            Some("asked") => {
                let input: Queried = serde_json::from_value(input).unwrap();
                let (resource, rels) = webfinger::asked(&input.query)?;
                Ok(json!({ "resource": resource.uri(), "host": resource.host(), "rels": rels }))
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
                    "actor": jrd.actor().ok(),
                    "names": names,
                }))
            }
            _ => panic!("{case}: no such kind of case"),
        }
    }

    fn nodeinfo(case: &str, input: Json) -> Answer {
        let input: Bodied = serde_json::from_value(input).unwrap();
        match case.split('/').nth(1) {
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
            _ => panic!("{case}: no such kind of case"),
        };
        match answer {
            Ok(answer) => json!({ "ok": answer }),
            Err(error) => json!({ "error": error.kind() }),
        }
    }

    #[test]
    fn every_vector_is_answered_as_it_expects() {
        let cases = lunarlight_testkit::vectors::read(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../vectors/activitypub"
        ))
        .unwrap()
        .into_iter()
        .map(|(path, text)| (path.clone(), (path, text)));
        answer_every(cases, |(path, text)| {
            let vector: Vector = serde_json::from_str(&text).unwrap();
            assert_eq!(vector.component, "activitypub");
            assert_eq!(vector.case, path);
            let answer = answer(&vector.case, vector.input);
            (vector.expect, answer)
        })
        .unwrap();
    }
}
