//! An actor's document read for its inboxes, and for the key a signature
//! names.

use serde_json::{Value as Json, json};

use super::*;
use crate::testing::{pem, rsa};

const KEY: &str = "https://social.example/users/ana#main-key";
const ANA: &str = "https://social.example/users/ana";
const ALONE: &str = "https://social.example/users/ana/main-key";
const STREAMS: &str = "https://www.w3.org/ns/activitystreams";

/// `members` as a document that names the Activity Streams context.
fn streamed(members: Json) -> String {
    let mut document = members;
    document.as_object_mut().unwrap().insert(
        "@context".to_owned(),
        json!([STREAMS, "https://w3id.org/security/v1"]),
    );
    document.to_string()
}

fn read(document: Json, key_id: &str) -> Result<Found, &'static str> {
    key(streamed(document).as_bytes(), key_id, &Rules::new()).map_err(|error| error.kind())
}

fn held() -> Found {
    Found::Held(Owned {
        key_id: KEY.to_owned(),
        actor: ANA.to_owned(),
        key: rsa().public().unwrap().clone(),
        kept: false,
    })
}

#[test]
fn a_kept_key_is_held_to_its_actor_s_origin_and_told_from_a_confirmed_one() {
    let public = || rsa().public().unwrap().clone();
    let keeping = |key_id: &str, actor: &str| {
        Owned::kept(key_id, actor, public(), &Rules::new()).map_err(|error| error.kind())
    };
    for key_id in [KEY, ALONE] {
        let owned = keeping(key_id, ANA).unwrap();
        assert_eq!((owned.key_id(), owned.actor()), (key_id, ANA));
        assert_eq!(owned.key(), &public());
        assert!(owned.is_kept());
    }
    let Found::Held(confirmed) = held() else {
        panic!("the key is held");
    };
    assert!(!confirmed.is_kept());
    assert_ne!(keeping(KEY, ANA), Ok(confirmed));
    // The key's id is judged first, whoever holds it.
    assert_eq!(keeping("http://social.example/key", ANA), Err("bad_id"));
    assert_eq!(keeping("no id", "no id"), Err("bad_id"));
    for actor in [
        "https://victim.example/users/ana",
        "https://social.example:8443/users/ana",
        "https://social.example/users/x/../ana",
        "ana",
        "",
    ] {
        assert_eq!(keeping(KEY, actor), Err("misnamed"), "{actor}");
    }
    let http = Rules {
        ids: crate::Ids::new().with_http(),
        ..Rules::new()
    };
    let plain = "http://social.example/users/ana";
    assert!(Owned::kept(plain, plain, public(), &http).is_ok());
}

#[test]
fn an_actor_s_own_document_lists_the_key_it_holds() {
    let pem = pem(&rsa());
    let actor = json!({
        "id": ANA,
        "type": "Person",
        "publicKey": { "id": KEY, "owner": ANA, "publicKeyPem": pem },
    });
    assert_eq!(read(actor, KEY), Ok(held()));
    let unowned =
        json!({ "id": ANA, "type": "Service", "publicKey": { "id": KEY, "publicKeyPem": pem } });
    assert_eq!(read(unowned, KEY), Ok(held()));
    let untyped = json!({ "id": ANA, "publicKey": { "id": KEY, "publicKeyPem": pem } });
    assert_eq!(read(untyped, KEY), Err("not_actor"));
    let note =
        json!({ "id": ANA, "type": "Note", "publicKey": { "id": KEY, "publicKeyPem": pem } });
    assert_eq!(read(note, KEY), Err("not_actor"));
    let listed = json!({
        "id": ANA,
        "type": "Person",
        "publicKey": [
            { "id": "https://social.example/users/ana#old", "owner": ANA, "publicKeyPem": "old" },
            "https://social.example/users/ana#bare",
            { "id": KEY, "owner": { "id": ANA }, "publicKeyPem": pem },
        ],
    });
    assert_eq!(read(listed, KEY), Ok(held()));
    let Ok(Found::Held(owned)) = read(
        json!({ "id": ANA, "type": "Person", "publicKey": { "id": KEY, "publicKeyPem": pem } }),
        KEY,
    ) else {
        panic!("the key is held");
    };
    assert_eq!((owned.key_id(), owned.actor()), (KEY, ANA));
    assert_eq!(owned.key().bits(), 2048);
    assert!(!owned.is_kept());
}

#[test]
fn an_actor_s_document_cannot_hand_its_key_to_another_actor() {
    let pem = pem(&rsa());
    let given = json!({
        "id": ANA,
        "type": "Person",
        "publicKey": { "id": KEY, "owner": "https://social.example/users/bob", "publicKeyPem": pem },
    });
    assert_eq!(read(given, KEY), Err("misnamed"));
    let moved = json!({
        "id": "https://social.example/users/bob",
        "type": "Person",
        "publicKey": { "id": KEY, "owner": ANA, "publicKeyPem": pem },
    });
    assert_eq!(read(moved, KEY), Err("misnamed"));
    let anonymous = json!({ "type": "Person", "publicKey": { "id": KEY, "publicKeyPem": pem } });
    assert_eq!(read(anonymous, KEY), Err("misnamed"));
    let elsewhere = json!({
        "id": "https://victim.example/users/ana",
        "type": "Person",
        "publicKey": { "id": KEY, "publicKeyPem": pem },
    });
    assert_eq!(read(elsewhere, KEY), Err("misnamed"));
}

#[test]
fn a_key_s_own_document_claims_an_owner_whose_document_must_list_it() {
    let pem = pem(&rsa());
    let alone = json!({ "id": ALONE, "type": "Key", "owner": ANA, "publicKeyPem": pem });
    let Ok(Found::Claimed(claimed)) = read(alone, ALONE) else {
        panic!("the key is claimed");
    };
    assert_eq!((claimed.key_id(), claimed.owner()), (ALONE, ANA));
    assert_eq!(
        claimed
            .fetch(&Rules::new(), "agent")
            .unwrap()
            .url
            .expose()
            .as_str(),
        ANA
    );
    assert_eq!(
        read(json!({ "id": ALONE, "publicKeyPem": pem }), ALONE),
        Err("no_key")
    );
    assert_eq!(
        read(json!({ "id": ALONE, "owner": ANA }), ALONE),
        Err("no_key")
    );
    assert_eq!(
        read(
            json!({ "id": ALONE, "owner": ANA, "publicKeyPem": "no key" }),
            ALONE
        ),
        Err("bad_key")
    );
    let foreign =
        json!({ "id": ALONE, "owner": "https://victim.example/users/admin", "publicKeyPem": pem });
    assert_eq!(read(foreign, ALONE), Err("misnamed"));
    let other = json!({ "id": "https://social.example/keys/9", "owner": ANA, "publicKeyPem": pem });
    assert_eq!(read(other, ALONE), Err("misnamed"));

    let confirm = |keys: Json| {
        claimed
            .clone()
            .confirm(
                streamed(json!({ "id": ANA, "type": "Person", "publicKey": keys })).as_bytes(),
                &Rules::new(),
            )
            .map_err(|error| error.kind())
    };
    let owned = confirm(json!({ "id": ALONE, "owner": ANA })).unwrap();
    assert!(!owned.is_kept());
    assert_eq!((owned.key_id(), owned.actor()), (ALONE, ANA));
    assert!(confirm(json!([{ "id": "other" }, { "id": ALONE }])).is_ok());
    assert_eq!(
        confirm(json!({ "id": ALONE, "owner": "https://social.example/users/bob" })),
        Err("unconfirmed")
    );
    assert_eq!(
        confirm(json!({ "id": "https://social.example/users/ana#other" })),
        Err("unconfirmed")
    );
    assert_eq!(confirm(json!("text")), Err("shape"));
    let confirming = |document: Json| {
        claimed
            .clone()
            .confirm(streamed(document).as_bytes(), &Rules::new())
            .map_err(|error| error.kind())
    };
    assert_eq!(
        confirming(json!({ "id": ANA, "publicKey": { "id": ALONE } })),
        Err("not_actor")
    );
    assert_eq!(
        confirming(json!({ "id": ANA, "type": "Person" })),
        Err("unconfirmed")
    );
    assert_eq!(
        confirming(
            json!({ "id": "https://social.example/users/bob", "type": "Person", "publicKey": { "id": ALONE } })
        ),
        Err("misnamed")
    );
    assert_eq!(
        claimed
            .clone()
            .confirm(b"[]", &Rules::new())
            .map_err(|e| e.kind()),
        Err("not_object")
    );
}

#[test]
fn a_key_served_as_a_stub_of_its_actor_is_claimed_by_that_actor() {
    let pem = pem(&rsa());
    let stub = json!({
        "id": ANA,
        "type": "Person",
        "publicKey": { "id": ALONE, "owner": ANA, "publicKeyPem": pem },
    });
    let Ok(Found::Claimed(claimed)) = read(stub, ALONE) else {
        panic!("the stub's actor claims the key");
    };
    assert_eq!(claimed.owner(), ANA);
    let foreign = json!({
        "id": "https://victim.example/users/ana",
        "type": "Person",
        "publicKey": { "id": ALONE, "publicKeyPem": pem },
    });
    assert_eq!(read(foreign, ALONE), Err("misnamed"));
}

#[test]
fn a_document_without_the_key_or_its_pem_or_no_object_names_none() {
    let pem = pem(&rsa());
    let other = json!({ "id": ANA, "type": "Person", "publicKey": { "id": "https://social.example/users/ana#other", "publicKeyPem": pem } });
    assert_eq!(read(other, KEY), Err("no_key"));
    let pemless = json!({ "id": ANA, "type": "Person", "publicKey": { "id": KEY, "owner": ANA } });
    assert_eq!(read(pemless, KEY), Err("no_key"));
    let unreadable = json!({ "id": ANA, "type": "Person", "publicKey": { "id": KEY, "publicKeyPem": "-----BEGIN PUBLIC KEY-----\nAQAB\n-----END PUBLIC KEY-----\n" } });
    assert_eq!(read(unreadable, KEY), Err("bad_key"));
    let scalar = json!({ "id": ANA, "type": "Person", "publicKey": 1 });
    assert_eq!(read(scalar, KEY), Err("shape"));
    assert_eq!(read(json!({ "id": 1 }), KEY), Err("shape"));
    assert_eq!(
        key(b"[]", KEY, &Rules::new()).map_err(|e| e.kind()),
        Err("not_object")
    );
    assert_eq!(
        key(b"not json", KEY, &Rules::new()).map_err(|e| e.kind()),
        Err("not_json")
    );
    assert_eq!(
        key(br#"{"id":"x"}"#, KEY, &Rules::new()).map_err(|e| e.kind()),
        Err("context")
    );
}

#[test]
fn a_key_or_owner_not_written_as_every_parser_reads_it_is_refused() {
    let pem = pem(&rsa());
    let dotted = "https://social.example/users/x/../ana#main-key";
    let actor = json!({ "id": "https://social.example/users/x/../ana", "type": "Person", "publicKey": { "id": dotted, "publicKeyPem": pem } });
    assert_eq!(read(actor, dotted), Err("bad_id"));
    let claimed = json!({ "id": ALONE, "owner": "https://social.example/users/%2e%2e/ana", "publicKeyPem": pem });
    assert_eq!(read(claimed, ALONE), Err("misnamed"));
}

fn actor(document: Json) -> Result<Actor, &'static str> {
    Actor::read(streamed(document).as_bytes(), ANA, &Rules::new()).map_err(|error| error.kind())
}

#[test]
fn a_follower_is_delivered_to_at_its_server_s_shared_inbox_or_else_its_own() {
    let pem = pem(&rsa());
    let shared = actor(json!({
        "id": ANA,
        "type": "Person",
        "preferredUsername": "ana",
        "name": "Ana",
        "inbox": "https://social.example/users/ana/inbox",
        "outbox": "https://social.example/users/ana/outbox",
        "followers": "https://social.example/users/ana/followers",
        "following": { "id": "https://social.example/users/ana/following" },
        "endpoints": { "sharedInbox": "https://social.example/inbox" },
        "publicKey": [{ "id": KEY, "owner": ANA, "publicKeyPem": pem }, { "id": "x" }],
    }))
    .unwrap();
    assert_eq!(shared.id(), ANA);
    assert_eq!(shared.kind(), "Person");
    assert_eq!(shared.preferred_username(), Some("ana"));
    assert_eq!(shared.name(), Some("Ana"));
    assert_eq!(shared.inbox(), "https://social.example/users/ana/inbox");
    assert_eq!(shared.shared_inbox(), Some("https://social.example/inbox"));
    assert_eq!(shared.delivered(), "https://social.example/inbox");
    assert_eq!(
        shared.outbox(),
        Some("https://social.example/users/ana/outbox")
    );
    assert_eq!(
        shared.followers(),
        Some("https://social.example/users/ana/followers")
    );
    assert_eq!(
        shared.following(),
        Some("https://social.example/users/ana/following")
    );
    let [listed] = shared.keys() else {
        panic!("one key has a PEM");
    };
    assert_eq!(
        (listed.id(), listed.owner(), listed.pem()),
        (KEY, Some(ANA), pem.as_str())
    );
    assert_eq!(listed.public_key().unwrap().bits(), 2048);
    let alone = actor(
        json!({ "id": ANA, "type": "Service", "inbox": "https://social.example/users/ana/inbox" }),
    )
    .unwrap();
    assert_eq!(alone.shared_inbox(), None);
    assert_eq!(alone.delivered(), "https://social.example/users/ana/inbox");
    assert_eq!(alone.keys(), []);
    assert_eq!(
        (
            alone.name(),
            alone.outbox(),
            alone.followers(),
            alone.following()
        ),
        (None, None, None, None)
    );
    let top = actor(json!({
        "id": ANA,
        "type": "Person",
        "inbox": "https://social.example/users/ana/inbox",
        "sharedInbox": "https://social.example/inbox",
    }))
    .unwrap();
    assert_eq!(top.shared_inbox(), Some("https://social.example/inbox"));
}

#[test]
fn a_follower_s_inboxes_are_read_only_from_its_own_document_on_its_own_origin() {
    let foreign =
        json!({ "id": ANA, "type": "Person", "inbox": "https://elsewhere.example/inbox" });
    assert_eq!(actor(foreign).map(drop), Err("no_inbox"));
    let foreign_shared = json!({
        "id": ANA,
        "type": "Person",
        "inbox": "https://social.example/users/ana/inbox",
        "endpoints": { "sharedInbox": "https://elsewhere.example/inbox" },
    });
    assert_eq!(actor(foreign_shared).unwrap().shared_inbox(), None);
    let other = json!({ "id": "https://social.example/users/bo", "type": "Person", "inbox": "https://social.example/users/bo/inbox" });
    assert_eq!(actor(other).map(drop), Err("misnamed"));
    let note =
        json!({ "id": ANA, "type": "Note", "inbox": "https://social.example/users/ana/inbox" });
    assert_eq!(actor(note).map(drop), Err("not_actor"));
    assert_eq!(
        actor(json!({ "id": ANA, "type": "Person" })).map(drop),
        Err("no_inbox")
    );
    assert_eq!(actor(json!({ "id": ANA })).map(drop), Err("missing"));
    assert_eq!(
        actor(json!({ "id": ANA, "type": "Person", "inbox": "https://social.example/i", "endpoints": "x" })).map(drop),
        Err("shape")
    );
    assert_eq!(
        Actor::read(
            b"{}",
            "http://social.example/users/ana",
            &Rules {
                context: crate::Context::Assumed,
                ..Rules::new()
            }
        )
        .map_err(|e| e.kind()),
        Err("bad_id")
    );
}
