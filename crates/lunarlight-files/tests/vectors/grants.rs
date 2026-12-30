//! The vectors below `grant/`, as the head of `tests/vectors.rs` describes
//! them.

#![cfg(feature = "grants")]

use lunarlight_crypto::SharedKey;
use lunarlight_crypto::jws::Compact;
use lunarlight_files::{Below, GrantError, Granted, Grants, Lifetime, Upload, UploadError};
use lunarlight_secret::Secret;
use lunarlight_testkit::StoppedClock;
use lunarlight_testkit::vectors::{hex, unhex};
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Value as Json, json};
use std::time::Duration;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Held {
    media_type: String,
    most: u64,
    sha256_hex: Option<String>,
}

impl Held {
    fn upload(&self) -> Upload {
        let upload = Upload::new(&self.media_type, self.most);
        match &self.sha256_hex {
            Some(sha256) => upload.sha256(unhex(sha256).unwrap().try_into().unwrap()),
            None => upload,
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Made {
    key_hex: String,
    route: String,
    now: String,
    seconds: u64,
    path: String,
    upload: Option<Held>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Checked {
    key_hex: String,
    route: String,
    now: String,
    grant: String,
    method: String,
    path: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Taken {
    upload: Held,
    sent_as: Option<String>,
    contents_hex: String,
}

/// The input of a kind of case, each member of it known.
fn read<T: DeserializeOwned>(input: &Json) -> T {
    serde_json::from_value(input.clone()).unwrap()
}

fn grants(key_hex: &str, route: &str, now: &str) -> Result<Grants<StoppedClock>, &'static str> {
    let key = SharedKey::new(Secret::new(unhex(key_hex).unwrap())).unwrap();
    let clock = StoppedClock::at(now.parse().unwrap());
    Grants::new(key, route, clock).map_err(GrantError::kind)
}

fn made(input: &Made) -> Result<Json, &'static str> {
    let grants = grants(&input.key_hex, &input.route, &input.now)?;
    let held = Lifetime::new(Duration::from_secs(input.seconds)).map_err(|error| error.kind())?;
    let granted = match &input.upload {
        Some(upload) => Granted::Write(upload.upload()),
        None => Granted::Read,
    };
    let path = Below::new(&input.path).unwrap();
    let (grant, expires) = grants
        .grant(&granted, &path, held)
        .map_err(|error| error.kind())?;
    let grant = grant.expose();
    let token = Compact::read(grant).unwrap();
    let claims = String::from_utf8(token.payload().to_vec()).unwrap();
    // What is made is taken, for what it was made for.
    let checked = grants.check(grant, granted.method().as_str(), &path);
    assert!(checked.is_ok(), "{checked:?}");
    Ok(json!({ "claims": claims, "grant": grant, "expires": expires }))
}

fn checked(input: &Checked) -> Result<Json, &'static str> {
    let grants = grants(&input.key_hex, &input.route, &input.now)?;
    let path = Below::new(&input.path).unwrap();
    let granted = grants
        .check(&input.grant, &input.method, &path)
        .map_err(GrantError::kind)?;
    Ok(match granted {
        Granted::Read => Json::Null,
        Granted::Write(upload) => {
            let mut held = json!({ "media_type": upload.media_type(), "most": upload.most() });
            if let Some(sha256) = upload.checksum() {
                held["sha256_hex"] = json!(hex(sha256));
            }
            held
        }
    })
}

fn taken(input: &Taken) -> Result<Json, &'static str> {
    let contents = unhex(&input.contents_hex).unwrap();
    let taken = input
        .upload
        .upload()
        .takes(input.sent_as.as_deref(), &contents);
    taken.map(|()| Json::Null).map_err(UploadError::kind)
}

/// The answer to a vector of `case`, as a vector holds it.
pub(super) fn answer(case: &str, input: &Json) -> Json {
    let answer = match case.split('/').nth(1) {
        Some("make") => made(&read(input)),
        Some("check") => checked(&read(input)),
        Some("takes") => taken(&read(input)),
        _ => panic!("{case} is no kind of case this runner knows"),
    };
    match answer {
        Ok(answer) => json!({ "ok": answer }),
        Err(kind) => json!({ "error": kind }),
    }
}
