//! What the store holds of a repository, and where.
//!
//! Every file has a key of its own, and says itself who signed it, so there
//! is no list of what is kept that could disagree with the files. Each write
//! is whole by itself, and a renewal that stops after any of them leaves
//! what the next can go on from:
//!
//! - **A root under the hash of what the one before it says.** So the roots
//!   that are kept are a chain that begins at the first root handed in, and
//!   are walked from there, each held to the one before it. No root is found
//!   that the first does not lead to, whoever wrote it there. The hash is of
//!   what is signed, so a root signed once more is the same root.
//! - **Every other file under the hash of who signs the timestamp and the
//!   snapshot.** A root that gives either other signers thereby has none
//!   kept, in the write that keeps the root, and nothing has to be deleted
//!   before or after it. A client that has not seen that root writes under
//!   the old signers' key, where nobody who has seen it reads.
//! - **Each of those with the version of the root it was taken by**, in a
//!   line before the file. Signers that a later root gives back find what
//!   was kept before they went to be of an older root than that, and it is
//!   as good as none ([`Era`]).
//! - **All of it under the hash of the repository's address**, so that two
//!   repositories never read each other's.
//!
//! A file is replaced only by one that may follow it. Whoever finds that
//! another wrote first reads again and judges anew, so what is kept never
//! goes back, whatever the order of two clients' writes. A file this
//! client's verifier cannot check may be one another client could: it is not
//! used, and its version still bounds what is written in its place.

use jiff::Timestamp;
use lunarlight_crypto::{Hash, Verifier};
use lunarlight_encoding::encode_hex;
use lunarlight_encoding::percent::{Kept, encode};
use lunarlight_http::Http;
use lunarlight_store::{Current, Kv, StoreError, Versionstamp};

use crate::client::Client;
use crate::error::{Error, File, Kind};
use crate::key::{Keys, Signers};
use crate::roles::Root;
use crate::signed::{Role, Signed};

/// How often a file is judged anew because another client wrote first. Each
/// time is another client's write, so a renewal that comes to the end of
/// them shares its store with something that is no client.
pub(crate) const MOST_TURNS: usize = 16;

/// A file that was fetched, and its bytes.
pub(crate) type Written<T> = (Signed<T>, Vec<u8>);

/// Under whom files are kept: who signs the timestamp and the snapshot, and
/// since when.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Era {
    /// The hash of the signers.
    signers: String,
    /// The version of the root that gave the two these signers, and 0 where
    /// that is the first root or one before it.
    since: u64,
    /// The version of the root that is trusted.
    root: u64,
}

impl Era {
    /// The era of the first root.
    pub(crate) fn first(root: &Signed<Root>) -> Self {
        Self {
            signers: signers(&root.role),
            since: 0,
            root: root.version,
        }
    }

    /// The era of `root`, which was followed from the root of this one.
    pub(crate) fn followed(self, root: &Signed<Root>) -> Self {
        let signers = signers(&root.role);
        let since = if signers == self.signers {
            self.since
        } else {
            root.version
        };
        Self {
            signers,
            since,
            root: root.version,
        }
    }

    /// `file` as it is kept in this era.
    fn with(&self, file: &[u8]) -> Vec<u8> {
        [format!("{}\n", self.root).as_bytes(), file].concat()
    }

    /// The version of the root the file kept as `value` was taken by, and
    /// the file, where its signers have been the same ever since.
    fn of<'v>(&self, value: &'v [u8]) -> Option<(u64, &'v [u8])> {
        let mut parts = value.splitn(2, |byte| *byte == b'\n');
        let (root, file) = (parts.next()?, parts.next()?);
        let root = std::str::from_utf8(root).ok()?.parse().ok()?;
        (root >= self.since).then_some((root, file))
    }
}

/// A file the store holds.
pub(crate) struct KeptFile<T> {
    pub(crate) file: Signed<T>,
    /// Its bytes, as they were served.
    pub(crate) bytes: Vec<u8>,
    /// Whether the verifier could check it. Where it could not, the file is
    /// not used, and is no less there.
    pub(crate) checked: bool,
}

/// What the store holds under one key.
pub(crate) struct Held<T> {
    /// The file, where there is one that is not known to be unsigned.
    pub(crate) kept: Option<KeptFile<T>>,
    /// What a write in its place names, so that it replaces no other.
    at: Option<Versionstamp>,
}

/// The root the store holds after another.
pub(crate) struct HeldRoot {
    /// The root, where there is one that is trusted.
    pub(crate) file: Option<Signed<Root>>,
    /// Why the root that is there could not be checked, where it could not.
    pub(crate) unchecked: Option<Error>,
    at: Option<Versionstamp>,
}

/// What becomes of a file that was fetched, beside the one that is kept.
pub(crate) enum Verdict {
    /// It is kept in the other's place, and used.
    Replaces,
    /// It is used, and the other, which is newer, stays.
    Beside,
    /// The other is used.
    Yields,
}

/// The hash of `bytes`, as a part of a key.
pub(crate) fn named(bytes: &[u8]) -> String {
    encode_hex(&Hash::Sha256.digest(bytes))
}

/// The hash of who signs the timestamp and the snapshot by `root`, under
/// which its files are kept. What is
/// hashed of each is of a length that tells how many keys it has, so no two
/// lists of signers are written alike.
fn signers(root: &Root) -> String {
    let both = [&root.timestamp, &root.snapshot].map(|signers| {
        let mut written = signers.threshold.to_be_bytes().to_vec();
        for id in &signers.keys {
            written.extend(Hash::Sha256.digest(id.as_bytes()));
        }
        Hash::Sha256.digest(&written)
    });
    named(&both.concat())
}

impl<H: Http, K: Kv + Current, V: Verifier> Client<H, K, V> {
    /// The key of `parts`, below those of this repository.
    fn key(&self, parts: &[&str]) -> Vec<String> {
        let mut key = self.prefix.clone();
        key.push(self.repository.place());
        key.extend(parts.iter().map(|part| (*part).to_owned()));
        key
    }

    /// Where the root after `before` is kept.
    fn root_after(&self, before: &Signed<Root>) -> Vec<String> {
        self.key(&[File::Root.name(), &named(before.said())])
    }

    /// Where the timestamp or the snapshot of `era` is kept.
    pub(crate) fn of_era(&self, file: File, era: &Era) -> Vec<String> {
        self.key(&[file.name(), &era.signers])
    }

    /// Where the targets file of the role `name` is kept that a snapshot of
    /// `era` lists.
    pub(crate) fn of_role(&self, era: &Era, name: &str) -> Vec<String> {
        let name = encode(name.as_bytes(), Kept::UNRESERVED);
        self.key(&[File::Targets.name(), &era.signers, &name])
    }

    /// Where the target at `path` is kept.
    pub(crate) fn of_target(&self, path: &str) -> Vec<String> {
        let path = encode(path.as_bytes(), Kept::UNRESERVED);
        self.key(&[File::Target.name(), &path])
    }

    /// What the store holds at `key` of `era`, held to those who sign it by
    /// `keys` and `signers`. What cannot be read, or was signed by a key that
    /// signs no more, is as good as none, so that a client is never stuck on
    /// it.
    ///
    /// A timestamp or a snapshot that was taken by a later root than this
    /// client has says that there is one, and is a rollback of the root. This
    /// client could not keep its own there: to whoever has the later root it
    /// may be none, by signers that went and came back. And what it would
    /// not keep, nothing would remember.
    pub(crate) async fn held<T: Role>(
        &self,
        key: &[String],
        (keys, signers): (&Keys, &Signers),
        era: &Era,
    ) -> Result<Held<T>, Error> {
        let Some(stamped) = self.store.get(key).await? else {
            return Ok(Held {
                kept: None,
                at: None,
            });
        };
        let mut held = Held {
            kept: None,
            at: Some(stamped.versionstamp),
        };
        let Some((root, bytes)) = era.of(&stamped.value) else {
            return Ok(held);
        };
        let Ok(file) = Signed::<T>::read(bytes, self.repository.ids) else {
            return Ok(held);
        };
        let checked = match file.verify(&self.verifier, keys, signers).await {
            Ok(()) => true,
            Err(error) if error.reason() == Kind::Unverifiable => false,
            Err(_) => return Ok(held),
        };
        if T::REMEMBERED && root > era.root {
            return Err(Error::new(Kind::Rollback).about(File::Root));
        }
        held.kept = Some(KeptFile {
            file,
            bytes: bytes.to_vec(),
            checked,
        });
        Ok(held)
    }

    /// The root the store holds after `before`.
    pub(crate) async fn held_root(&self, before: &Signed<Root>) -> Result<HeldRoot, Error> {
        let Some(stamped) = self.store.get(&self.root_after(before)).await? else {
            return Ok(HeldRoot {
                file: None,
                unchecked: None,
                at: None,
            });
        };
        let (file, unchecked) = match self.next_root(&stamped.value, before).await {
            Ok(root) => (Some(root), None),
            Err(error) if error.reason() == Kind::Unverifiable => (None, Some(error)),
            Err(_) => (None, None),
        };
        Ok(HeldRoot {
            file,
            unchecked,
            at: Some(stamped.versionstamp),
        })
    }

    /// Keeps the root `newer` after `before`, and answers the root to go on
    /// from. Where another client kept one there meanwhile, that one is as
    /// good, and is answered. One that is there and could not be checked is
    /// of the same version, and is left to whoever can.
    pub(crate) async fn keep_root(
        &self,
        before: &Signed<Root>,
        (newer, bytes): Written<Root>,
        mut held: HeldRoot,
    ) -> Result<Signed<Root>, Error> {
        let key = self.root_after(before);
        for _ in 0..MOST_TURNS {
            if let Some(theirs) = held.file {
                return Ok(theirs);
            }
            if held.unchecked.is_some() {
                return Ok(newer);
            }
            let written = self.store.set_if(&key, bytes.clone(), held.at).await?;
            if written.is_some() {
                return Ok(newer);
            }
            held = self.held_root(before).await?;
        }
        Err(crowded())
    }

    /// Keeps the file `newer` at `key` of `era`, unless `judge` says
    /// otherwise of the one that is kept there and it. Where another client
    /// wrote there meanwhile it is asked again, of what that one wrote and
    /// with `true`.
    ///
    /// The file that is used is answered, and has not expired by `now`.
    pub(crate) async fn keep<T: Role>(
        &self,
        (key, era): (&[String], &Era),
        by: (&Keys, &Signers),
        (newer, bytes): Written<T>,
        mut held: Held<T>,
        now: Timestamp,
        judge: impl Fn(&KeptFile<T>, &Signed<T>, bool) -> Result<Verdict, Kind>,
    ) -> Result<Signed<T>, Error> {
        for turn in 0..MOST_TURNS {
            if let Some(kept) = held.kept {
                match judge(&kept, &newer, turn > 0)? {
                    Verdict::Yields => {
                        kept.file.current(now)?;
                        return Ok(kept.file);
                    }
                    Verdict::Replaces => {}
                    Verdict::Beside => {
                        newer.current(now)?;
                        return Ok(newer);
                    }
                }
            }
            newer.current(now)?;
            let written = self.store.set_if(key, era.with(&bytes), held.at).await?;
            if written.is_some() {
                return Ok(newer);
            }
            held = self.held(key, by, era).await?;
        }
        Err(crowded())
    }
}

/// Others wrote first each time.
pub(crate) fn crowded() -> Error {
    StoreError::unavailable("others wrote to the same key first, each time").into()
}
