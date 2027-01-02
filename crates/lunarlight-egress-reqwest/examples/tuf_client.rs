//! A TUF client on the command line, as the conformance suite of TUF
//! clients starts one: `lunarlight-tuf` over this crate's client, with the
//! files it trusts and the targets it fetched each in a directory.
//!
//! ```bash
//! tuf_client --metadata-dir trusted init root.json
//! tuf_client --metadata-dir trusted --metadata-url https://tuf.example refresh
//! tuf_client --metadata-dir trusted --metadata-url https://tuf.example \
//!   --target-dir fetched --target-base-url https://tuf.example/targets \
//!   --target-name trusted_root.json download
//! ```
//!
//! `--target-name` may be given more than once. The command ends with 0
//! where all was done, and with 1, and why, where any of it was not.
//! `.github/scripts/tuf-suite.sh` runs the suite over it.

use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};

use jiff::Timestamp;
use lunarlight_crypto_rustcrypto::RustCrypto;
use lunarlight_egress::{Outward, Policy};
use lunarlight_encoding::percent::{Kept, encode};
use lunarlight_store::{Kv, MemoryKv, Pair};
use lunarlight_tuf::{Client, Repository};

/// Below the directory of the trusted files: the root the client was given,
/// and what its store holds, each part of a key a directory.
const FIRST: &str = "first";
const STORE: &str = "store";

type Answer<T> = Result<T, Box<dyn Error>>;

/// What the command was given.
#[derive(Default)]
struct Asked {
    metadata: PathBuf,
    metadata_url: String,
    targets: Option<PathBuf>,
    targets_url: Option<String>,
    names: Vec<String>,
    /// The command, and the file `init` is given.
    command: Vec<String>,
}

impl Asked {
    fn read(mut given: impl Iterator<Item = String>) -> Answer<Self> {
        let mut asked = Self::default();
        while let Some(word) = given.next() {
            let mut value = || given.next().ok_or(format!("{word} is given no value"));
            match word.as_str() {
                "--metadata-dir" => asked.metadata = value()?.into(),
                "--metadata-url" => asked.metadata_url = value()?,
                "--target-dir" => asked.targets = Some(value()?.into()),
                "--target-base-url" => asked.targets_url = Some(value()?),
                "--target-name" => asked.names.push(value()?),
                _ => asked.command.push(word),
            }
        }
        Ok(asked)
    }
}

fn main() -> Answer<()> {
    let asked = Asked::read(std::env::args().skip(1))?;
    let command: Vec<&str> = asked.command.iter().map(String::as_str).collect();
    match command.as_slice() {
        ["init", root] => {
            fs::copy(root, asked.metadata.join("root.json"))?;
            fs::copy(root, asked.metadata.join(FIRST))?;
            Ok(())
        }
        ["refresh" | "download"] => {
            let first = fs::read(asked.metadata.join(FIRST))?;
            let before = held(&asked.metadata)?;
            // Files are read before the client runs and written after it, so
            // that nothing it waits for waits for a disk.
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()?;
            let mut fetched = Vec::new();
            let (now, done) =
                runtime.block_on(run(&asked, &first, before.clone(), &mut fetched))?;
            // What was taken before a refusal is trusted, so it is written
            // whatever came of it.
            write_trusted(&asked.metadata, &before, &now)?;
            for (name, bytes) in fetched {
                let directory = asked.targets.as_ref().ok_or("--target-dir is not given")?;
                let file = directory.join(file_of(name));
                // A file that is there already is left with its time, by
                // which the suite tells the last.
                if fs::read(&file).ok().as_ref() != Some(&bytes) {
                    fs::write(file, bytes)?;
                }
            }
            done
        }
        _ => Err("the command is init with a file, refresh or download".into()),
    }
}

/// Runs the client over a store that holds `kept`, and answers what it holds
/// after that, and how the client ended.
async fn run<'a>(
    asked: &'a Asked,
    first: &[u8],
    kept: Vec<Pair>,
    fetched: &mut Vec<(&'a str, Vec<u8>)>,
) -> Answer<(Vec<Pair>, Answer<()>)> {
    let store = MemoryKv::new();
    for pair in kept {
        store.set_if(&pair.key, pair.value, None).await?;
    }
    let done = renewed(asked, first, &store, fetched).await;
    Ok((store.list(&[]).await?, done))
}

/// Renews what `store` holds, and fetches every target that is asked for.
async fn renewed<'a>(
    asked: &'a Asked,
    first: &[u8],
    store: &MemoryKv,
    fetched: &mut Vec<(&'a str, Vec<u8>)>,
) -> Answer<()> {
    let targets_url = asked.targets_url.as_ref().unwrap_or(&asked.metadata_url);
    let repository = Repository::new(&asked.metadata_url, targets_url, first)?;
    // The suite serves its repositories from this machine.
    let policy = Policy::STANDARD.outward(Outward::InternalAllowed);
    let http = lunarlight_egress_reqwest::client(policy)?;
    let client = Client::new(repository, http, store, RustCrypto::verifying());
    let renewed = client.renew(Timestamp::now()).await?;
    for name in &asked.names {
        fetched.push((name, renewed.target(name).await?));
    }
    Ok(())
}

/// The name of the file the target `name` is written to: one part, whatever
/// the name holds.
fn file_of(name: &str) -> String {
    encode(name.as_bytes(), Kept::UNRESERVED)
}

/// What the store held as the command before this one ended.
fn held(metadata: &Path) -> Answer<Vec<Pair>> {
    let mut pairs = Vec::new();
    let mut directories = vec![(metadata.join(STORE), Vec::new())];
    while let Some((directory, key)) = directories.pop() {
        let Ok(entries) = fs::read_dir(directory) else {
            continue;
        };
        for entry in entries {
            let path = entry?.path();
            let part = path.file_stem().unwrap_or_default().to_string_lossy();
            let key = [key.as_slice(), &[part.into_owned()]].concat();
            if path.is_dir() {
                directories.push((path, key));
            } else {
                let value = fs::read(path)?;
                pairs.push(Pair { key, value });
            }
        }
    }
    Ok(pairs)
}

/// Writes what is new in the store since `before`, and beside it each file
/// that is trusted under its role's name, where the suite reads it.
fn write_trusted(metadata: &Path, before: &[Pair], now: &[Pair]) -> Answer<()> {
    let mut roots = Vec::new();
    for pair in now {
        let [_, _, kind, .., name] = pair.key.as_slice() else {
            continue;
        };
        if kind == "root" {
            roots.push((version(&pair.value)?, &pair.value));
        }
        if before.contains(pair) {
            continue;
        }
        let file = pair
            .key
            .iter()
            .fold(metadata.join(STORE), |at, part| at.join(part));
        let file = file.with_file_name(format!("{name}.json"));
        fs::create_dir_all(file.parent().unwrap_or(metadata))?;
        fs::write(file, &pair.value)?;
        let role = match kind.as_str() {
            "timestamp" | "snapshot" => kind,
            "targets" => name,
            _ => continue,
        };
        // The file stands after a line of the client's own.
        let end = pair.value.iter().position(|byte| *byte == b'\n');
        let served = end.and_then(|end| pair.value.get(end.saturating_add(1)..));
        let served = served.ok_or("a file is kept without its line")?;
        fs::write(metadata.join(format!("{role}.json")), served)?;
    }
    if let Some((_, last)) = roots.into_iter().max() {
        fs::write(metadata.join("root.json"), last)?;
    }
    Ok(())
}

/// The version of the file `bytes`.
fn version(bytes: &[u8]) -> Result<Option<u64>, serde_json::Error> {
    let file: serde_json::Value = serde_json::from_slice(bytes)?;
    Ok(file
        .pointer("/signed/version")
        .and_then(serde_json::Value::as_u64))
}
