//! The client's workflow: section 5 of the specification, step by step.

use std::cmp::Ordering;
use std::fmt;

use jiff::Timestamp;
use lunarlight_crypto::Verifier;
use lunarlight_http::{Http, Method, Request};
use lunarlight_secret::SecretText;
use lunarlight_store::{Current, Kv};

use crate::error::{Error, File, Kind};
use crate::kept::{Era, KeptFile, MOST_TURNS, Verdict, crowded};
use crate::key::{Keys, Signers};
use crate::renewed::Renewed;
use crate::repository::Repository;
use crate::roles::{Latest, Listed, Root, Snapshot, Target, Targets};
use crate::signed::{Role, Signed};

/// What a repository answers where it has no file: S3 says 403 to whoever
/// may not list what there is.
const ABSENT: [u16; 2] = [403, 404];

/// Renews what is trusted of a [`Repository`], and fetches its targets:
/// each file through an [`Http`], held to its signatures through a
/// [`Verifier`], and kept in a [`Kv`].
///
/// The store is what tells a rollback: an older file is refused because the
/// newer one is kept. So its reads have to be [`Current`]: one that answers
/// what was there before the last write would let an older file by. Several
/// clients may share one, and what it keeps never goes back, whichever of
/// them writes first.
///
/// It keeps the files as they were served, each held again to those who
/// sign for it, and the roots from the first one on. So nobody who writes to
/// the store can have a client trust what the first root does not lead to.
/// They can have it forget: put back whole as it was a month ago, the store
/// lets a client take the files of a month ago, as far as they have not
/// expired. So it belongs to the application alone, as its other secrets'
/// store does, and is not one its users write to.
pub struct Client<H, K, V> {
    pub(crate) repository: Repository,
    http: H,
    pub(crate) store: K,
    pub(crate) verifier: V,
    pub(crate) prefix: Vec<String>,
}

/// The repository and the prefix: the ports are the application's.
impl<H, K, V> fmt::Debug for Client<H, K, V> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Client")
            .field("repository", &self.repository)
            .field("prefix", &self.prefix)
            .finish_non_exhaustive()
    }
}

/// A file that the file above it lists, and what it is held to.
pub(crate) struct Wanted<'a> {
    pub(crate) file: File,
    /// The role's name.
    pub(crate) name: &'a str,
    /// Where it is kept.
    pub(crate) key: Vec<String>,
    pub(crate) listed: &'a Listed,
    /// The keys of the file that trusts the role.
    pub(crate) keys: &'a Keys,
    /// Which of them sign for it.
    pub(crate) signers: &'a Signers,
    /// The most bytes of it that are read.
    pub(crate) most: usize,
    /// Whether it is asked for by its version.
    pub(crate) consistent: bool,
}

impl<H, K, V> Client<H, K, V> {
    /// A client of `repository`, which asks through `http`, keeps in
    /// `store` and checks signatures through `verifier`. Its files are kept
    /// under the key `tuf`, unless [`under`](Self::under) names another.
    pub fn new(repository: Repository, http: H, store: K, verifier: V) -> Self {
        Self {
            repository,
            http,
            store,
            verifier,
            prefix: vec!["tuf".to_owned()],
        }
    }

    /// The same client, keeping its files under `prefix`. Repositories at
    /// different addresses may share one.
    #[must_use]
    pub fn under(mut self, prefix: Vec<String>) -> Self {
        self.prefix = prefix;
        self
    }
}

impl<H: Http, K: Kv + Current, V: Verifier> Client<H, K, V> {
    /// Renews what is trusted, as of `now`: the root is followed to the
    /// latest, then the timestamp, the snapshot and the targets file are
    /// fetched where there are newer ones, and what they say is answered.
    ///
    /// `now` is one reading of the caller's clock. What expires is held to
    /// it for the whole renewal and for every target asked of the answer,
    /// so a file does not expire halfway.
    ///
    /// Each file is kept as it is trusted. A renewal that fails, or that
    /// nobody waits for to its end, leaves what is trusted at the last file
    /// it took, and the next goes on from there.
    ///
    /// # Errors
    ///
    /// As [`Kind`] says, about the [`File`] that was refused. Nothing after
    /// it was asked for.
    pub async fn renew(&self, now: Timestamp) -> Result<Renewed<'_, H, K, V>, Error> {
        match self.renewed(now).await {
            // Another client was shown a later root meanwhile, and has kept
            // it. Where this one still does not see it, the repository hides
            // it from this one.
            Err(error) if (error.file(), error.reason()) == (Some(File::Root), Kind::Rollback) => {
                self.renewed(now).await
            }
            answer => answer,
        }
    }

    /// What a renewal finds, going through the files once.
    async fn renewed(&self, now: Timestamp) -> Result<Renewed<'_, H, K, V>, Error> {
        let about = |file: File| move |error: Error| error.about(file);
        let (root, era) = self.root(now).await.map_err(about(File::Root))?;
        let latest = self
            .timestamp(&root, &era, now)
            .await
            .map_err(about(File::Timestamp))?;
        let snapshot = self.snapshot(&root, &era, latest, now).await?;
        let name = File::Targets.name();
        let listed = snapshot
            .role
            .role(name)
            .ok_or_else(|| Error::new(Kind::Mix).about(File::Targets))?;
        let targets: Signed<Targets> = self
            .listed(
                Wanted {
                    file: File::Targets,
                    name,
                    key: self.of_role(&era, name),
                    listed,
                    keys: &root.keys,
                    signers: &root.targets,
                    most: self.repository.limits.most_targets(),
                    consistent: root.consistent,
                },
                &era,
                now,
            )
            .await?;
        Ok(Renewed::new(
            self,
            now,
            root.consistent,
            era,
            snapshot.role,
            targets.role,
        ))
    }

    /// The latest root, followed from the first (5.2 and 5.3): through those
    /// that are kept, and then through those the repository has.
    async fn root(&self, now: Timestamp) -> Result<(Root, Era), Error> {
        let limits = self.repository.limits;
        let mut root = self.repository.first.clone();
        self.vouched(&root, &root.role).await?;
        let mut era = Era::first(&root);
        let mut left = limits.most_roots();
        loop {
            let mut held = self.held_root(&root).await?;
            let next = if let Some(kept) = held.file.take() {
                kept
            } else {
                let version = root.version.checked_add(1).ok_or(Kind::Malformed)?;
                let address = self.repository.metadata(File::Root.name(), Some(version));
                let bytes = match self.fetch(address, limits.most_root()).await {
                    Err(error)
                        if error
                            .status()
                            .is_some_and(|status| ABSENT.contains(&status)) =>
                    {
                        // One that is kept and could not be checked is one
                        // there is, whatever the repository says.
                        if let Some(error) = held.unchecked {
                            return Err(error);
                        }
                        root.current(now)?;
                        return Ok((root.role, era));
                    }
                    fetched => fetched?,
                };
                left = left.checked_sub(1).ok_or(Kind::TooManyRoots)?;
                let newer = self.next_root(&bytes, &root).await?;
                self.keep_root(&root, (newer, bytes), held).await?
            };
            era = era.followed(&next);
            root = next;
        }
    }

    /// The root `bytes`, held to be the next after `before`: signed by those
    /// who sign a root by that one, and by its own.
    pub(crate) async fn next_root(
        &self,
        bytes: &[u8],
        before: &Signed<Root>,
    ) -> Result<Signed<Root>, Error> {
        let newer = Signed::<Root>::read(bytes, self.repository.ids)?;
        self.vouched(&newer, &before.role).await?;
        self.vouched(&newer, &newer.role).await?;
        if before.version.checked_add(1) == Some(newer.version) {
            Ok(newer)
        } else {
            Err(Kind::Rollback.into())
        }
    }

    /// Refuses `root` unless those who sign a root by `by` signed it.
    async fn vouched(&self, root: &Signed<Root>, by: &Root) -> Result<(), Error> {
        root.verify(&self.verifier, &by.keys, &by.own).await
    }

    /// The latest timestamp (5.4). One of the version that is trusted says
    /// nothing new, whatever it says, and the trusted one is answered.
    async fn timestamp(
        &self,
        root: &Root,
        era: &Era,
        now: Timestamp,
    ) -> Result<Signed<Latest>, Error> {
        let key = self.of_era(File::Timestamp, era);
        let by = (&root.keys, &root.timestamp);
        let held = self.held::<Latest>(&key, by, era).await?;
        let address = self.repository.metadata(File::Timestamp.name(), None);
        let most = self.repository.limits.most_timestamp();
        let bytes = self.fetch(address, most).await?;
        let newer = Signed::<Latest>::read(&bytes, self.repository.ids)?;
        newer.verify(&self.verifier, by.0, by.1).await?;
        let at = (key.as_slice(), era);
        self.keep(at, by, (newer, bytes), held, now, |kept, newer, raced| {
            let follows = newer.role.follows(&kept.file.role);
            match kept.file.version.cmp(&newer.version) {
                Ordering::Equal if kept.checked => Ok(Verdict::Yields),
                Ordering::Equal | Ordering::Less if follows => Ok(Verdict::Replaces),
                // What another client was served meanwhile is the later one.
                _ if raced && kept.checked => Ok(Verdict::Yields),
                _ => Err(Kind::Rollback),
            }
        })
        .await
    }

    /// The snapshot `latest` lists (5.5).
    ///
    /// Another client may go on to a later timestamp meanwhile, and keep
    /// its snapshot. Beside that one the snapshot of `latest` is no
    /// rollback, and this goes on from the later timestamp.
    async fn snapshot(
        &self,
        root: &Root,
        era: &Era,
        mut latest: Signed<Latest>,
        now: Timestamp,
    ) -> Result<Signed<Snapshot>, Error> {
        let mut refused = None;
        for _ in 0..MOST_TURNS {
            let wanted = Wanted {
                file: File::Snapshot,
                name: File::Snapshot.name(),
                key: self.of_era(File::Snapshot, era),
                listed: &latest.role.snapshot,
                keys: &root.keys,
                signers: &root.snapshot,
                most: self.repository.limits.most_snapshot(),
                consistent: root.consistent,
            };
            let refusal = match self.listed(wanted, era, now).await {
                Ok(snapshot) => return Ok(snapshot),
                Err(refusal) => refusal,
            };
            match self.later(root, era, &latest, now).await? {
                Some(later) => latest = later,
                None => return Err(refusal),
            }
            refused = Some(refusal);
        }
        Err(refused.unwrap_or_else(crowded))
    }

    /// The timestamp another client kept since `latest` was taken, where
    /// there is one. Its clock may have been read before this one's, so it
    /// is held to `now` as what is fetched is.
    async fn later(
        &self,
        root: &Root,
        era: &Era,
        latest: &Signed<Latest>,
        now: Timestamp,
    ) -> Result<Option<Signed<Latest>>, Error> {
        let key = self.of_era(File::Timestamp, era);
        let held = self.held::<Latest>(&key, (&root.keys, &root.timestamp), era);
        let kept = held.await.ok().and_then(|held| held.kept);
        let newer = |kept: &KeptFile<Latest>| kept.checked && kept.file.version > latest.version;
        let Some(theirs) = kept.filter(newer) else {
            return Ok(None);
        };
        let ends = theirs.file.current(now);
        ends.map_err(|kind| Error::new(kind).about(File::Timestamp))?;
        Ok(Some(theirs.file))
    }

    /// The file `wanted`: the one that is kept, where that is the one
    /// listed, and otherwise the one the repository has (5.5 and 5.6).
    pub(crate) async fn listed<T: Role>(
        &self,
        wanted: Wanted<'_>,
        era: &Era,
        now: Timestamp,
    ) -> Result<Signed<T>, Error> {
        self.taken(&wanted, era, now)
            .await
            .map_err(|error| error.about(wanted.file))
    }

    async fn taken<T: Role>(
        &self,
        wanted: &Wanted<'_>,
        era: &Era,
        now: Timestamp,
    ) -> Result<Signed<T>, Error> {
        let listed = wanted.listed;
        let by = (wanted.keys, wanted.signers);
        let is_listed = |kept: &KeptFile<T>| {
            let same = kept.file.version == listed.version;
            kept.checked && same && listed.check(&kept.bytes).is_ok()
        };
        let mut held = self.held::<T>(&wanted.key, by, era).await?;
        if let Some(kept) = held.kept.take_if(|kept| is_listed(kept)) {
            kept.file.current(now)?;
            return Ok(kept.file);
        }
        let version = wanted.consistent.then_some(listed.version);
        let address = self.repository.metadata(wanted.name, version);
        let bytes = self
            .fetch(address, within(wanted.most, listed.length))
            .await?;
        listed.check(&bytes)?;
        let newer = Signed::<T>::read(&bytes, self.repository.ids)?;
        newer.verify(&self.verifier, by.0, by.1).await?;
        if newer.version != listed.version {
            return Err(Kind::Mix.into());
        }
        let at = (wanted.key.as_slice(), era);
        self.keep(at, by, (newer, bytes), held, now, |kept, newer, _| {
            if is_listed(kept) {
                Ok(Verdict::Yields)
            } else if !newer.role.follows(&kept.file.role) {
                Err(Kind::Rollback)
            } else if kept.file.version > newer.version {
                Ok(Verdict::Beside)
            } else {
                Ok(Verdict::Replaces)
            }
        })
        .await
    }

    /// The target `target`: the one that is kept, where that is still what
    /// is listed, and otherwise the one the repository has (5.7).
    pub(crate) async fn target(&self, target: &Target, consistent: bool) -> Result<Vec<u8>, Error> {
        let address = self.repository.target(target, consistent)?;
        let key = self.of_target(target.path());
        let kept = self.store.get(&key).await?;
        if let Some(kept) = &kept
            && target.check(&kept.value).is_ok()
        {
            return Ok(kept.value.clone());
        }
        let limits = self.repository.limits;
        let bytes = self
            .fetch(address, within(limits.most_target(), Some(target.length())))
            .await?;
        target.check(&bytes)?;
        if bytes.len() <= limits.most_kept() {
            // One another client wrote first is left: whoever reads it holds
            // it to what is listed, and fetches the target where it is not.
            let at = kept.map(|kept| kept.versionstamp);
            self.store.set_if(&key, bytes.clone(), at).await?;
        }
        Ok(bytes)
    }

    /// The file `address` names, of at most `most` bytes.
    async fn fetch(&self, address: String, most: usize) -> Result<Vec<u8>, Error> {
        let request = Request::new(Method::Get, SecretText::plain(address)).at_most(most);
        let response = self.http.send(request).await?;
        if !response.succeeded() {
            return Err(Error::status_of(response.status));
        }
        let response = response.within(most);
        match response.too_long() {
            Some(long) => Err(long.into()),
            None => Ok(response.body.unwrap_or_default()),
        }
    }
}

/// The most bytes that are read of a file that is `length` long, where that
/// is known: no more than `most`.
fn within(most: usize, length: Option<u64>) -> usize {
    let length = length.and_then(|length| usize::try_from(length).ok());
    length.map_or(most, |length| length.min(most))
}
