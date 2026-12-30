//! A repository made for a test: its files signed with keys the test names
//! by a number, served from memory, and changed as an attacker or a
//! keyholder would.

use std::collections::{BTreeMap, BTreeSet};
use std::future::{Future, ready};
use std::sync::{Mutex, PoisonError};

use jiff::Timestamp;
use lunarlight_crypto::{Algorithm, Hash, Material, PrivateKey, PublicKey, SigningKey};
use lunarlight_crypto_rustcrypto::RustCrypto;
use lunarlight_encoding::encode_hex;
use lunarlight_http::{Headers, Http, HttpError, Request, Response};
use lunarlight_secret::Secret;
use lunarlight_store::{Current, Kv};
use lunarlight_testkit::{FakeRandom, answered};
use lunarlight_tuf::{Client, Error, File, Kind, Limits, Repository};
use serde_json::{Value as Json, json};

/// Where the metadata is.
pub const METADATA: &str = "https://tuf.example/metadata";
/// Where the targets are.
pub const TARGETS: &str = "https://tuf.example/targets";
/// When every test renews.
pub const NOW: &str = "2027-01-01T00:00:00Z";
/// When a file expires that a test has not expired.
pub const LATER: &str = "2030-01-01T00:00:00Z";

/// The keys the four roles are signed with at first.
const ROOT: u8 = 1;
const TIMESTAMP: u8 = 2;
const SNAPSHOT: u8 = 3;
const TARGETS_KEY: u8 = 4;

/// The Ed25519 key of the number `number`.
fn private(number: u8) -> PrivateKey {
    PrivateKey::from_ed25519(&Secret::new(vec![number; 32])).unwrap()
}

/// What signs, whose random bytes no Ed25519 signature takes.
fn signing() -> RustCrypto<FakeRandom> {
    RustCrypto::new(FakeRandom::seeded(1))
}

/// The key of the number `number` as a file lists it.
pub fn listed(number: u8) -> Json {
    let public: PublicKey = signing().public_half(&private(number)).unwrap();
    let Material::Ed25519(bytes) = public.material() else {
        panic!("it is an Ed25519 key");
    };
    json!({
        "keytype": "ed25519",
        "scheme": "ed25519",
        "keyval": { "public": encode_hex(bytes) },
    })
}

/// The canonical form of `said`: what `serde_json` writes, with each line
/// end as it is. No text here holds another control character, or a
/// backslash before an `n`, and no number that is taken a fraction.
fn canonical(said: &Json) -> String {
    said.to_string().replace("\\n", "\n")
}

/// The id of the key `listed` writes.
pub fn id(listed: &Json) -> String {
    encode_hex(&Hash::Sha256.digest(canonical(listed).as_bytes()))
}

/// The signature the key `number` makes over `signed`.
pub fn signature(number: u8, signed: &Json) -> Json {
    let made = signing()
        .signed(
            Algorithm::Ed25519,
            SigningKey::Private(&private(number)),
            canonical(signed).as_bytes(),
        )
        .unwrap();
    json!({ "keyid": id(&listed(number)), "sig": encode_hex(&made) })
}

/// The file that says `signed`, signed by `keys`.
pub fn file(signed: &Json, keys: &[u8]) -> Vec<u8> {
    let signatures: Vec<Json> = keys.iter().map(|key| signature(*key, signed)).collect();
    json!({ "signatures": signatures, "signed": signed })
        .to_string()
        .into_bytes()
}

/// What a file lists `bytes` as: their length and their SHA-256.
pub fn described(bytes: &[u8]) -> Json {
    json!({
        "length": bytes.len(),
        "hashes": { "sha256": encode_hex(&Hash::Sha256.digest(bytes)) },
    })
}

/// A role a targets file trusts with `paths`, signed for by the key `key`.
pub fn delegated(name: &str, key: u8, paths: &[&str], terminating: bool) -> Json {
    json!({
        "name": name,
        "keyids": [id(&listed(key))],
        "threshold": 1,
        "terminating": terminating,
        "paths": paths,
    })
}

/// A server of files, which keeps what it was asked for.
#[derive(Default)]
pub struct Site {
    files: Mutex<BTreeMap<String, (u16, Vec<u8>)>>,
    asked: Mutex<Vec<String>>,
}

impl Site {
    /// Answers `address` with `bytes`.
    pub fn serves(&self, address: &str, bytes: impl Into<Vec<u8>>) {
        self.answers(address, 200, bytes);
    }

    /// Answers `address` with `status` and `bytes`.
    pub fn answers(&self, address: &str, status: u16, bytes: impl Into<Vec<u8>>) {
        let mut files = self.files.lock().unwrap_or_else(PoisonError::into_inner);
        files.insert(address.to_owned(), (status, bytes.into()));
    }

    /// A server of the same files.
    pub fn copied(&self) -> Self {
        let files = self.files.lock().unwrap_or_else(PoisonError::into_inner);
        Self {
            files: Mutex::new(files.clone()),
            asked: Mutex::default(),
        }
    }

    /// What it was asked for since it was last asked this, below its host.
    pub fn asked(&self) -> Vec<String> {
        let mut asked = self.asked.lock().unwrap_or_else(PoisonError::into_inner);
        std::mem::take(&mut *asked)
    }
}

impl Http for Site {
    fn send(&self, request: Request) -> impl Future<Output = Result<Response, HttpError>> + Send {
        let address = request.url.expose().to_string();
        let below = address.strip_prefix("https://tuf.example/").unwrap();
        let mut asked = self.asked.lock().unwrap_or_else(PoisonError::into_inner);
        asked.push(below.to_owned());
        let files = self.files.lock().unwrap_or_else(PoisonError::into_inner);
        let (status, bytes) = files.get(&address).cloned().unwrap_or((404, Vec::new()));
        let answer = Response::new(status, Headers::new(), bytes);
        ready(Ok(answer.within(request.reads())))
    }
}

/// A repository as its keyholders have it, and the site it is served from.
pub struct Repo {
    pub site: Site,
    /// What each role says, by its name.
    pub roles: BTreeMap<String, Json>,
    /// The keys that sign for each role.
    pub keys: BTreeMap<String, Vec<u8>>,
    /// Whether the snapshot and the timestamp list what they list with its
    /// length and its hash.
    pub hashed: bool,
    pub limits: Limits,
    /// Whether the client takes a key under its hash alone.
    pub ids_hashed: bool,
    published: BTreeSet<String>,
}

/// What a role of the type `kind` says at first, with `more`.
pub fn said(kind: &str, more: Json) -> Json {
    let mut said = json!({
        "_type": kind,
        "spec_version": "1.0.31",
        "version": 1,
        "expires": LATER,
    });
    let Json::Object(more) = more else {
        panic!("an object is said");
    };
    said.as_object_mut().unwrap().extend(more);
    said
}

impl Repo {
    /// A repository of one target, `a.txt`, at version 1 of every file, and
    /// a root at version 1.
    pub fn new() -> Self {
        let signers = [
            ("root", ROOT),
            ("timestamp", TIMESTAMP),
            ("snapshot", SNAPSHOT),
            ("targets", TARGETS_KEY),
        ];
        let mut keys = json!({});
        let mut roles = json!({});
        for (name, key) in signers {
            let listed = listed(key);
            roles[name] = json!({ "keyids": [id(&listed)], "threshold": 1 });
            let listed_as = id(&listed);
            keys[listed_as] = listed;
        }
        let root = json!({ "consistent_snapshot": true, "keys": keys, "roles": roles });
        let said = [
            ("root", said("root", root)),
            ("timestamp", said("timestamp", json!({ "meta": {} }))),
            ("snapshot", said("snapshot", json!({ "meta": {} }))),
            ("targets", said("targets", json!({ "targets": {} }))),
        ];
        let mut repo = Self {
            site: Site::default(),
            roles: said
                .into_iter()
                .map(|(name, said)| (name.to_owned(), said))
                .collect(),
            keys: signers
                .into_iter()
                .map(|(name, key)| (name.to_owned(), vec![key]))
                .collect(),
            hashed: false,
            limits: Limits::new(),
            ids_hashed: false,
            published: BTreeSet::new(),
        };
        repo.has("targets", "a.txt", b"the first");
        repo.publish(&["root", "targets", "snapshot", "timestamp"]);
        repo
    }

    /// What the role `name` says.
    pub fn role(&mut self, name: &str) -> &mut Json {
        self.roles.get_mut(name).unwrap()
    }

    /// Lists the target `path` of the role `name` as `bytes`, and serves
    /// it.
    pub fn has(&mut self, name: &str, path: &str, bytes: &[u8]) {
        self.role(name)["targets"][path] = described(bytes);
        let hash = encode_hex(&Hash::Sha256.digest(bytes));
        let (directory, file) = path.rsplit_once('/').map_or_else(
            || (String::new(), path),
            |(directory, file)| (format!("{directory}/"), file),
        );
        self.site
            .serves(&format!("{TARGETS}/{directory}{hash}.{file}"), bytes);
    }

    /// Has the role `by` trust the role `role`, whose one key is `key`.
    pub fn trusts(&mut self, by: &str, role: Json, key: u8) {
        let name = role["name"].as_str().unwrap().to_owned();
        let said = self.role(by);
        if said.get("delegations").is_none() {
            said["delegations"] = json!({ "keys": {}, "roles": [] });
        }
        let listed = listed(key);
        let listed_as = id(&listed);
        said["delegations"]["keys"][listed_as] = listed;
        said["delegations"]["roles"]
            .as_array_mut()
            .unwrap()
            .push(role);
        self.keys.entry(name.clone()).or_insert_with(|| vec![key]);
        self.roles
            .entry(name)
            .or_insert_with(|| self::said("targets", json!({ "targets": {} })));
    }

    /// Has the role `name` signed by `keys` alone, `threshold` of them, as
    /// the root says.
    pub fn signed_by(&mut self, name: &str, keys: &[u8], threshold: u64) {
        let ids: Vec<String> = keys.iter().map(|key| id(&listed(*key))).collect();
        let root = self.role("root");
        for key in keys {
            let listed = listed(*key);
            let listed_as = id(&listed);
            root["keys"][listed_as] = listed;
        }
        root["roles"][name] = json!({ "keyids": ids, "threshold": threshold });
        self.keys.insert(name.to_owned(), keys.to_vec());
    }

    /// Whether files are asked for by their version.
    fn consistent(&self) -> bool {
        self.roles["root"]["consistent_snapshot"] == json!(true)
    }

    /// Where the role `name` is served, at the version it is at.
    pub fn address(&self, name: &str) -> String {
        let version = &self.roles[name]["version"];
        if name == "root" || (name != "timestamp" && self.consistent()) {
            format!("{METADATA}/{version}.{name}.json")
        } else {
            format!("{METADATA}/{name}.json")
        }
    }

    /// Signs each role of `names` at its next version and serves it, and
    /// lists it in the file above it.
    pub fn publish(&mut self, names: &[&str]) {
        for name in names {
            if !self.published.insert((*name).to_owned()) {
                let version = self.roles[*name]["version"].as_u64().unwrap();
                self.role(name)["version"] = json!(version + 1);
            }
            self.publish_as_it_is(name);
        }
    }

    /// Signs the role `name` at the version it is at, serves it, and lists
    /// it in the file above it.
    pub fn publish_as_it_is(&mut self, name: &str) {
        let bytes = file(&self.roles[name], &self.keys[name]);
        self.site.serves(&self.address(name), bytes.clone());
        let mut listed = if self.hashed {
            described(&bytes)
        } else {
            json!({})
        };
        listed["version"] = self.roles[name]["version"].clone();
        let above = match name {
            "root" | "timestamp" => return,
            "snapshot" => "timestamp",
            _ => "snapshot",
        };
        self.role(above)["meta"][format!("{name}.json")] = listed;
    }

    /// The root of version 1, as it was published.
    pub fn first(&self) -> Vec<u8> {
        self.served(&format!("{METADATA}/1.root.json"))
    }

    /// What the site answers `address` with.
    pub fn served(&self, address: &str) -> Vec<u8> {
        let files = self
            .site
            .files
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        files[address].1.clone()
    }

    /// A client that trusts `first`, and keeps its files in `store`.
    pub fn trusting<'r, K: Kv + Current>(
        &'r self,
        first: &[u8],
        store: K,
    ) -> Client<&'r Site, K, RustCrypto<()>> {
        let mut repository = Repository::new(METADATA, TARGETS, first)
            .unwrap()
            .within(self.limits);
        if self.ids_hashed {
            repository = repository.only_hashed_key_ids().unwrap();
        }
        Client::new(repository, &self.site, store, RustCrypto::verifying())
    }

    /// Renews what `store` keeps, as of `now`.
    pub fn renew_at(&self, store: impl Kv + Current, now: &str) -> Result<(), Error> {
        let client = self.trusting(&self.first(), store);
        answered(client.renew(at(now))).unwrap().map(drop)
    }

    /// Renews what `store` keeps.
    pub fn renew(&self, store: impl Kv + Current) -> Result<(), Error> {
        self.renew_at(store, NOW)
    }

    /// Renews what `store` keeps, and asks for the target at `path`.
    pub fn target(&self, store: impl Kv + Current, path: &str) -> Result<Vec<u8>, Error> {
        let client = self.trusting(&self.first(), store);
        let renewed = answered(client.renew(at(NOW))).unwrap()?;
        answered(renewed.target(path)).unwrap()
    }
}

/// The moment `text` writes.
pub fn at(text: &str) -> Timestamp {
    text.parse().unwrap()
}

/// Which file was refused, and why.
pub fn refused<T>(answer: Result<T, Error>) -> Option<(File, Kind)> {
    let error = answer.err()?;
    Some((error.file().unwrap(), error.reason()))
}

/// The key of what was written last to `store` of the role `name`.
pub fn key(store: &impl Kv, name: &str) -> Option<Vec<String>> {
    let pairs = answered(store.list(&["tuf".to_owned()])).unwrap().unwrap();
    let keys = pairs.into_iter().map(|pair| pair.key).filter(|key| {
        let [_, _, kind, .., last] = key.as_slice() else {
            panic!("a key of another shape: {key:?}");
        };
        match name {
            "root" | "timestamp" | "snapshot" => kind == name,
            _ => kind == "targets" && last == name,
        }
    });
    // The store in memory counts its writes in its versionstamps.
    keys.max_by_key(|key| {
        let held = answered(store.get(key)).unwrap().unwrap().unwrap();
        held.versionstamp.0.parse::<u64>().unwrap()
    })
}

/// The file kept as `value`: all but a root stand after a line that says by
/// which root they were taken.
pub fn unlined(value: &[u8]) -> &[u8] {
    if value.first().is_some_and(u8::is_ascii_digit) {
        value.splitn(2, |byte| *byte == b'\n').last().unwrap()
    } else {
        value
    }
}

/// The version of the role `name` that `store` keeps.
pub fn kept(store: &impl Kv, name: &str) -> Option<u64> {
    let held = answered(store.get(&key(store, name)?)).unwrap().unwrap()?;
    let file: Json = serde_json::from_slice(unlined(&held.value)).unwrap();
    file["signed"]["version"].as_u64()
}

/// The versions that are trusted by `store` of the root, the timestamp, the
/// snapshot and the targets file. The first root is handed in and not kept,
/// so one is trusted where none is there.
pub fn trusted(store: &impl Kv) -> [Option<u64>; 4] {
    let [root, others @ ..] =
        ["root", "timestamp", "snapshot", "targets"].map(|name| kept(store, name));
    let [timestamp, snapshot, targets] = others;
    [root.or(Some(1)), timestamp, snapshot, targets]
}
