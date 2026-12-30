//! What each of the four roles says.

use std::collections::BTreeMap;
use std::sync::Arc;

use lunarlight_crypto::Hash;
use lunarlight_encoding::{decode_hex_lower, encode_hex};
use lunarlight_json::{Node, Value};

use crate::delegations::Delegations;
use crate::error::{File, Kind};
use crate::key::{Keys, Signers, keys};
use crate::signed::{Role, version};

/// What the root says: which keys sign for each role, itself among them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Root {
    /// Every key of the four roles.
    pub(crate) keys: Keys,
    /// Whether a key is listed under an id that is not its hash.
    unhashed: bool,
    /// Who signs a root, this one and the next.
    pub(crate) own: Signers,
    /// Who signs the timestamp.
    pub(crate) timestamp: Signers,
    /// Who signs the snapshot.
    pub(crate) snapshot: Signers,
    /// Who signs the first targets file.
    pub(crate) targets: Signers,
    /// Whether a file is asked for by its version or its hash, so that a
    /// repository that is written to is still read whole.
    pub(crate) consistent: bool,
}

impl Role for Root {
    const TYPE: &str = "root";

    fn read(signed: &Node<'_>) -> Result<Self, Kind> {
        let roles = signed.get("roles".into()).ok_or(Kind::Malformed)?;
        let signers = |file: File| {
            let role = roles.get(file.name().into()).ok_or(Kind::Malformed)?;
            Signers::of(&role)
        };
        let consistent = match signed.get("consistent_snapshot".into()) {
            None => false,
            Some(consistent) => match consistent.value() {
                Value::Bool(consistent) => consistent,
                _ => return Err(Kind::Malformed),
            },
        };
        let (keys, unhashed) = keys(&signed.get("keys".into()).ok_or(Kind::Malformed)?)?;
        Ok(Self {
            keys,
            unhashed,
            own: signers(File::Root)?,
            timestamp: signers(File::Timestamp)?,
            snapshot: signers(File::Snapshot)?,
            targets: signers(File::Targets)?,
            consistent,
        })
    }

    fn unhashed(&self) -> bool {
        self.unhashed
    }
}

/// A file as the file above it lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Listed {
    /// Its version.
    pub(crate) version: u64,
    /// How long it is, where that is said.
    pub(crate) length: Option<u64>,
    /// Its hashes, where any are said.
    hashes: Option<Hashes>,
}

impl Listed {
    fn of(node: &Node<'_>) -> Result<Self, Kind> {
        Ok(Self {
            version: version(node)?,
            length: match node.get("length".into()) {
                None => None,
                Some(length) => Some(length.as_u64().ok_or(Kind::Malformed)?),
            },
            hashes: match node.get("hashes".into()) {
                None => None,
                Some(hashes) => Some(Hashes::of(&hashes)?),
            },
        })
    }

    /// Refuses `bytes` where they are not the file that is listed.
    pub(crate) fn check(&self, bytes: &[u8]) -> Result<(), Kind> {
        if self.length.is_some_and(|length| !is_long(bytes, length)) {
            return Err(Kind::Mix);
        }
        match &self.hashes {
            Some(hashes) => hashes.check(bytes, Kind::Mix),
            None => Ok(()),
        }
    }
}

/// Every file the object `meta` of `signed` lists, by its name.
fn listed(signed: &Node<'_>) -> Result<BTreeMap<String, Listed>, Kind> {
    let Some(Value::Object(files)) = signed.get("meta".into()).map(|meta| meta.value()) else {
        return Err(Kind::Malformed);
    };
    files
        .members()
        .map(|file| Ok((file.name().to_owned(), Listed::of(&file)?)))
        .collect()
}

/// Whether `bytes` are `length` bytes.
pub(crate) fn is_long(bytes: &[u8], length: u64) -> bool {
    u64::try_from(bytes.len()).is_ok_and(|long| long == length)
}

/// The hashes a file is listed by, of those that are computed here.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Hashes(Vec<(Hash, String)>);

impl Hashes {
    /// The hashes the object `node` lists. One by a name that is not known
    /// here is passed over: the others say what the file is.
    pub(crate) fn of(node: &Node<'_>) -> Result<Self, Kind> {
        let Value::Object(named) = node.value() else {
            return Err(Kind::Malformed);
        };
        let mut hashes = Vec::new();
        for value in named.members() {
            let written = value.as_str().ok_or(Kind::Malformed)?;
            let hash = match value.name() {
                "sha256" => Hash::Sha256,
                "sha384" => Hash::Sha384,
                "sha512" => Hash::Sha512,
                _ => continue,
            };
            // It is part of the address a target is asked for by.
            if decode_hex_lower(written).is_none_or(|bytes| bytes.len() != hash.length()) {
                return Err(Kind::Malformed);
            }
            hashes.push((hash, written.to_owned()));
        }
        // The shortest stands first, whatever order they are written in, so
        // that a target is asked for by the same one each time.
        hashes.sort();
        Ok(Self(hashes))
    }

    /// The hash a target is asked for by.
    pub(crate) fn first(&self) -> Result<&str, Kind> {
        self.0
            .first()
            .map(|(_, written)| written.as_str())
            .ok_or(Kind::UnknownHash)
    }

    /// Refuses `bytes` as `kind` where one of the hashes is not theirs, and
    /// as [`Kind::UnknownHash`] where there is none to hold them to.
    pub(crate) fn check(&self, bytes: &[u8], kind: Kind) -> Result<(), Kind> {
        self.first()?;
        let theirs = |(hash, written): &(Hash, String)| encode_hex(&hash.digest(bytes)) == *written;
        if self.0.iter().all(theirs) {
            Ok(())
        } else {
            Err(kind)
        }
    }
}

/// What the timestamp says: which snapshot is the latest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Latest {
    /// The snapshot.
    pub(crate) snapshot: Listed,
}

impl Role for Latest {
    const TYPE: &str = "timestamp";
    const REMEMBERED: bool = true;

    fn read(signed: &Node<'_>) -> Result<Self, Kind> {
        let mut files = listed(signed)?;
        let snapshot = files.remove("snapshot.json").ok_or(Kind::Malformed)?;
        Ok(Self { snapshot })
    }

    fn follows(&self, older: &Self) -> bool {
        older.snapshot.version <= self.snapshot.version
    }
}

/// What the snapshot says: which targets files there are.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Snapshot {
    files: BTreeMap<String, Listed>,
}

impl Snapshot {
    /// The targets file of the role `name`, where it is listed.
    pub(crate) fn role(&self, name: &str) -> Option<&Listed> {
        self.files.get(&format!("{name}.json"))
    }
}

impl Role for Snapshot {
    const TYPE: &str = "snapshot";
    const REMEMBERED: bool = true;

    fn read(signed: &Node<'_>) -> Result<Self, Kind> {
        Ok(Self {
            files: listed(signed)?,
        })
    }

    /// A file that was listed is listed still, at its version or a later
    /// one.
    fn follows(&self, older: &Self) -> bool {
        older.files.iter().all(|(name, older)| {
            let newer = self.files.get(name);
            newer.is_some_and(|newer| older.version <= newer.version)
        })
    }
}

/// What a targets file says: the targets the role vouches for, and the
/// roles it trusts with others.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Targets {
    /// Each target by its path.
    pub(crate) targets: BTreeMap<String, Target>,
    /// The roles it trusts, where it trusts any.
    pub(crate) delegations: Arc<Delegations>,
}

impl Role for Targets {
    const TYPE: &str = "targets";

    fn read(signed: &Node<'_>) -> Result<Self, Kind> {
        let Some(Value::Object(listed)) = signed.get("targets".into()).map(|list| list.value())
        else {
            return Err(Kind::Malformed);
        };
        let targets = listed
            .members()
            .map(|target| Ok((target.name().to_owned(), Target::of(&target)?)))
            .collect::<Result<_, Kind>>()?;
        Ok(Self {
            targets,
            delegations: Arc::new(match signed.get("delegations".into()) {
                None => Delegations::default(),
                Some(delegations) => Delegations::of(&delegations)?,
            }),
        })
    }

    fn unhashed(&self) -> bool {
        self.delegations.unhashed
    }
}

/// A target as the role that vouches for it lists it: its path, how long
/// it is, and what the repository says of it beside.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Target {
    path: String,
    length: u64,
    hashes: Hashes,
    custom: Option<String>,
}

impl Target {
    fn of(node: &Node<'_>) -> Result<Self, Kind> {
        let custom = match node.get("custom".into()) {
            None => None,
            Some(custom) => match custom.value() {
                Value::Object(_) => Some(custom.raw().to_owned()),
                _ => return Err(Kind::Malformed),
            },
        };
        let hashes = node.get("hashes".into()).ok_or(Kind::Malformed)?;
        Ok(Self {
            path: node.name().to_owned(),
            length: node
                .get("length".into())
                .and_then(|length| length.as_u64())
                .ok_or(Kind::Malformed)?,
            hashes: Hashes::of(&hashes)?,
            custom,
        })
    }

    /// Its path, by which it was asked for.
    #[must_use]
    pub fn path(&self) -> &str {
        &self.path
    }

    /// How many bytes it is.
    #[must_use]
    pub const fn length(&self) -> u64 {
        self.length
    }

    /// What the repository says of it for the application to read, as the
    /// JSON object it is written as, where it says anything.
    #[must_use]
    pub fn custom(&self) -> Option<&str> {
        self.custom.as_deref()
    }

    /// Its hashes.
    pub(crate) const fn hashes(&self) -> &Hashes {
        &self.hashes
    }

    /// Refuses `bytes` where they are not the target.
    pub(crate) fn check(&self, bytes: &[u8]) -> Result<(), Kind> {
        if is_long(bytes, self.length) {
            self.hashes.check(bytes, Kind::WrongTarget)
        } else {
            Err(Kind::WrongTarget)
        }
    }
}
