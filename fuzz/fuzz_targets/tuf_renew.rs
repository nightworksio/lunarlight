//! `lunarlight_tuf` reads any change to each file of a repository without
//! ever stopping the process.
//!
//! The repository is Sigstore's own, as it was recorded, and the verifier
//! takes every signature, so a file goes as far as what it says lets it.
//! One file is changed at one place, or replaced whole, over a store that
//! has seen the repository as it was or over an empty one, and then put back.
//! No root is gone back from, and a target that is answered is one that was
//! published, unless the file that lists it is the one changed.

#![no_main]

use std::collections::BTreeMap;
use std::future::{Future, ready};
use std::sync::LazyLock;

use jiff::Timestamp;
use libfuzzer_sys::fuzz_target;
use lunarlight_crypto::{Algorithm, CryptoError, Verifier, VerifyingKey};
use lunarlight_http::{Headers, Http, HttpError, Request, Response};
use lunarlight_store::{Kv, MemoryKv};
use lunarlight_testkit::answered;
use lunarlight_tuf::{Client, Repository};
use serde_json::Value;

/// The repository, and the root a client starts from.
const RECORDED: &str = include_str!("../../crates/lunarlight-tuf/tests/fixtures/sigstore.cassette");
const FIRST: &[u8] = include_bytes!("../../crates/lunarlight-tuf/tests/fixtures/12.root.json");

const AT: &str = "https://tuf-repo-cdn.sigstore.dev";

/// The targets asked for: one of the root's own targets file, and one of a
/// role's that it trusts.
const ASKED: [&str; 2] = ["trusted_root.json", "registry.npmjs.org/keys.json"];

/// Each file that was served, by its address.
static FILES: LazyLock<BTreeMap<String, Vec<u8>>> = LazyLock::new(|| {
    let recorded: Value = serde_json::from_str(RECORDED).expect("the recording");
    let exchanges = recorded["exchanges"].as_array().expect("its exchanges");
    exchanges
        .iter()
        .filter(|exchange| exchange["response"]["status"] == 200)
        .map(|exchange| {
            let text = exchange["response"]["body"]["text"].as_array();
            let pieces = text.expect("a text").iter().filter_map(Value::as_str);
            let address = exchange["request"]["url"].as_str().expect("an address");
            (address.to_owned(), pieces.collect::<String>().into_bytes())
        })
        .collect()
});

/// The repository with the file at one address replaced.
struct Changed<'a> {
    address: &'a str,
    bytes: &'a [u8],
}

impl Http for Changed<'_> {
    fn send(&self, request: Request) -> impl Future<Output = Result<Response, HttpError>> + Send {
        let address = request.url.expose().to_string();
        let served = if address == self.address {
            Some(self.bytes)
        } else {
            FILES.get(&address).map(Vec::as_slice)
        };
        let answer = match served {
            Some(bytes) => Response::new(200, Headers::new(), bytes),
            None => Response::new(404, Headers::new(), ""),
        };
        ready(Ok(answer.within(request.reads())))
    }
}

/// A verifier that takes every signature.
struct Taking;

impl Verifier for Taking {
    fn verify(
        &self,
        _: Algorithm,
        _: VerifyingKey<'_>,
        _: &[u8],
        _: &[u8],
    ) -> impl Future<Output = Result<bool, CryptoError>> + Send {
        ready(Ok(true))
    }
}

/// The highest version `store` keeps of a root, or `None` where it keeps
/// none, or one with more within one another than this reader follows.
fn root(store: &MemoryKv) -> Option<u64> {
    let held = answered(store.list(&["tuf".to_owned()])).expect("nothing waits");
    let held = held.expect("it is there").into_iter();
    let roots = held.filter(|pair| pair.key.get(2).is_some_and(|kind| kind == "root"));
    let versions = roots.map(|pair| {
        let root: Value = serde_json::from_slice(&pair.value).ok()?;
        root["signed"]["version"].as_u64()
    });
    versions.max().flatten()
}

/// Renews what `store` keeps from `http`, and asks for the two targets.
fn renew(http: &Changed<'_>, store: &MemoryKv) {
    let targets = format!("{AT}/targets");
    let repository = Repository::new(AT, &targets, FIRST).expect("the recorded root");
    let client = Client::new(repository, http, store, Taking);
    let now: Timestamp = "2026-12-27T13:12:45Z".parse().expect("a time");
    let before = root(store);
    let renewed = answered(client.renew(now)).expect("nothing waits");
    if let (Some(before), Some(after)) = (before, root(store)) {
        assert!(before <= after, "a root is never gone back from");
    }
    let Ok(renewed) = renewed else { return };
    // Whatever stands in the place of any file but those that list the two
    // targets, their hashes tell what is one of them.
    let lists = [".targets.json", ".registry.npmjs.org.json"];
    let whole = !lists.iter().any(|file| http.address.ends_with(file));
    for path in ASKED {
        let found = answered(renewed.target(path)).expect("nothing waits");
        if let (true, Ok(bytes)) = (whole, found) {
            assert!(FILES.values().any(|published| *published == bytes));
        }
    }
}

/// The file at one address as the fuzzer changed it: the bytes from a place
/// in it on, as many as it says, are others. A place past the file's end
/// replaces it whole.
fn changed(recorded: &[u8], at: usize, taken: usize, by: &[u8]) -> Vec<u8> {
    match recorded.split_at_checked(at) {
        Some((before, after)) => [before, by, after.get(taken..).unwrap_or_default()].concat(),
        None => by.to_vec(),
    }
}

fuzz_target!(|data: &[u8]| {
    let [which, high, low, taken, by @ ..] = data else {
        return;
    };
    let (which, seen) = (usize::from(which >> 1), which & 1 == 1);
    let (address, recorded) = FILES.iter().nth(which % FILES.len()).expect("a file");
    let at = usize::from(u16::from_be_bytes([*high, *low]));
    let bytes = changed(recorded, at, usize::from(*taken), by);
    let store = MemoryKv::new();
    let untouched = Changed {
        address: "",
        bytes: &[],
    };
    if seen {
        renew(&untouched, &store);
    }
    renew(
        &Changed {
            address,
            bytes: &bytes,
        },
        &store,
    );
    renew(&untouched, &store);
});
