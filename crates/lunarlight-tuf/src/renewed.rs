//! What a renewal trusts, and the targets asked of it.

use std::collections::BTreeSet;
use std::fmt;
use std::sync::Arc;

use jiff::Timestamp;
use lunarlight_crypto::Verifier;
use lunarlight_http::Http;
use lunarlight_store::{Current, Kv};

use crate::client::{Client, Wanted};
use crate::delegations::{Asking, Delegated, Delegations};
use crate::error::{Error, File, Kind};
use crate::kept::Era;
use crate::roles::{Snapshot, Target, Targets};
use crate::signed::Signed;

/// What a [`Client`] trusts of its repository, as one renewal found it.
///
/// Every target asked of it is held to the one snapshot and the one moment
/// of the renewal, so two of them belong together. It is asked while it is
/// new: whoever holds one for a day misses what was published since, and
/// renews instead.
pub struct Renewed<'c, H, K, V> {
    client: &'c Client<H, K, V>,
    now: Timestamp,
    consistent: bool,
    /// Under whom the files the snapshot lists are kept.
    era: Era,
    snapshot: Snapshot,
    targets: Targets,
}

/// The moment alone: the rest is the repository's.
impl<H, K, V> fmt::Debug for Renewed<'_, H, K, V> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Renewed")
            .field("now", &self.now)
            .finish_non_exhaustive()
    }
}

impl<'c, H, K, V> Renewed<'c, H, K, V> {
    pub(crate) const fn new(
        client: &'c Client<H, K, V>,
        now: Timestamp,
        consistent: bool,
        era: Era,
        snapshot: Snapshot,
        targets: Targets,
    ) -> Self {
        Self {
            client,
            now,
            consistent,
            era,
            snapshot,
            targets,
        }
    }
}

impl<H: Http, K: Kv + Current, V: Verifier> Renewed<'_, H, K, V> {
    /// The bytes of the target at `path`, held to the length and the hashes
    /// it is listed with: [`find`](Self::find), then
    /// [`fetch`](Self::fetch).
    ///
    /// # Errors
    ///
    /// As those two say.
    pub async fn target(&self, path: &str) -> Result<Vec<u8>, Error> {
        self.fetch(&self.find(path).await?).await
    }

    /// The target at `path`, as the first role that is trusted with the
    /// path lists it (5.6.7).
    ///
    /// The targets file of the root is asked first, then the roles it
    /// trusts with the path, each followed by those it trusts in turn
    /// before the one after it. A role that is terminating is the last that
    /// is asked, with those it trusts. Each role is asked once.
    ///
    /// # Errors
    ///
    /// [`Kind::BadPath`] where the path has an empty part, a `.`, a `..` or
    /// a backslash, before anybody is asked; [`Kind::NoTarget`] where no
    /// such role lists it; [`Kind::TooManyRoles`] where more would have to
    /// be asked than the limits allow; and as a role's file is refused: the
    /// search ends there, as a role that cannot be read might have been the
    /// one to list it.
    pub async fn find(&self, path: &str) -> Result<Target, Error> {
        if !is_path(path) {
            return Err(Error::new(Kind::BadPath).about(File::Target));
        }
        if let Some(target) = self.targets.targets.get(path) {
            return Ok(target.clone());
        }
        let limits = self.client.repository.limits;
        // The file whose roles are asked next stands last.
        let mut waiting = vec![Asking::all(Arc::clone(&self.targets.delegations))];
        let mut asked = BTreeSet::new();
        while let Some(mut asking) = waiting.pop() {
            let by = Arc::clone(asking.by());
            let Some(role) = asking.next(path).and_then(|place| by.role(place)) else {
                continue;
            };
            // Nobody after a role that ends the search is asked, though it
            // was asked already itself.
            if role.terminating {
                waiting.clear();
            } else {
                waiting.push(asking);
            }
            if asked.contains(&role.name) {
                continue;
            }
            if asked.len() >= limits.most_roles() {
                return Err(Error::new(Kind::TooManyRoles).about(File::Target));
            }
            let file = self.delegated(&by, role).await?.role;
            if let Some(target) = file.targets.get(path) {
                return Ok(target.clone());
            }
            waiting.push(Asking::all(file.delegations));
            asked.insert(role.name.clone());
        }
        Err(Error::new(Kind::NoTarget).about(File::Target))
    }

    /// The bytes of `target`, held to its length and its hashes: those the
    /// store holds where they are still the target's, and otherwise those
    /// the repository has, which are kept where the limits say so.
    ///
    /// # Errors
    ///
    /// [`Kind::WrongTarget`] where the repository has other bytes, and
    /// [`Kind::UnknownHash`] where there is no hash to hold them to; and
    /// where they are longer than is read, or are not there, or the store
    /// fails.
    pub async fn fetch(&self, target: &Target) -> Result<Vec<u8>, Error> {
        self.client
            .target(target, self.consistent)
            .await
            .map_err(|error| error.about(File::Target))
    }

    /// The targets file of `role`, held to the keys of the file `by` that
    /// trusts it each time it is asked, whoever else trusts it.
    async fn delegated(
        &self,
        by: &Delegations,
        role: &Delegated,
    ) -> Result<Signed<Targets>, Error> {
        let listed = self
            .snapshot
            .role(&role.name)
            .ok_or_else(|| Error::new(Kind::Mix).about(File::Delegated))?;
        let wanted = Wanted {
            file: File::Delegated,
            name: &role.name,
            key: self.client.of_role(&self.era, &role.name),
            listed,
            keys: by.keys(),
            signers: &role.signers,
            most: self.client.repository.limits.most_targets(),
            consistent: self.consistent,
        };
        self.client.listed(wanted, &self.era, self.now).await
    }
}

/// Whether `path` is one a target can have. Its parts are encoded into the
/// address, so a `:` or a `?` is a part's own. What an address is read by
/// before anybody asks for it are its empty parts, `.` and `..`, and a
/// backslash, which some read as a `/`.
fn is_path(path: &str) -> bool {
    let is_part = |part: &str| !matches!(part, "" | "." | "..");
    !path.contains('\\') && path.split('/').all(is_part)
}
