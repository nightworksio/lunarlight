//! The roles a targets file trusts with some of the paths.

use std::sync::Arc;

use lunarlight_crypto::Hash;
use lunarlight_encoding::encode_hex;
use lunarlight_glob::{Glob, Options};
use lunarlight_json::{Node, Value};

use crate::error::{File, Kind};
use crate::key::{Keys, Signers, keys};
use crate::once::each_once;

/// The names of the four roles of the root, which no other role is given:
/// its file would stand in for theirs.
const TOP_LEVEL: [File; 4] = [File::Root, File::Timestamp, File::Snapshot, File::Targets];

/// The roles a targets file trusts, the first before the second.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct Delegations {
    keys: Keys,
    /// Whether a key is listed under an id that is not its hash.
    pub(crate) unhashed: bool,
    roles: Vec<Delegated>,
}

/// A role a targets file trusts with some paths.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Delegated {
    pub(crate) name: String,
    /// Which keys of the file that trusts it sign for it.
    pub(crate) signers: Signers,
    /// Whether no other role is asked about a path it is trusted with.
    pub(crate) terminating: bool,
    paths: Paths,
}

/// The paths a role is trusted with.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Paths {
    /// Those one of the patterns matches.
    Patterns(Vec<Glob>),
    /// Those whose SHA-256, in hexadecimal, begins with one of the texts.
    Hashed(Vec<String>),
}

/// The roles of one file still to ask about a path, the first before the
/// second. Each is looked for as it is asked, and the file's keys are never
/// copied, so what a long list of roles costs is what of it is asked.
#[derive(Debug, Clone)]
pub(crate) struct Asking {
    by: Arc<Delegations>,
    /// How many roles have been passed.
    passed: usize,
}

impl Asking {
    /// Every role `by` trusts.
    pub(crate) const fn all(by: Arc<Delegations>) -> Self {
        Self { by, passed: 0 }
    }

    /// The file that trusts them.
    pub(crate) const fn by(&self) -> &Arc<Delegations> {
        &self.by
    }

    /// The place of the next role that is trusted with `path`.
    pub(crate) fn next(&mut self, path: &str) -> Option<usize> {
        let mut left = self.by.roles.iter().enumerate().skip(self.passed);
        let (place, _) = left.find(|(_, role)| role.paths.hold(path))?;
        self.passed = place.saturating_add(1);
        Some(place)
    }
}

impl Delegations {
    /// The delegations `node` writes.
    pub(crate) fn of(node: &Node<'_>) -> Result<Self, Kind> {
        let Some(Value::Array(listed)) = node.get("roles".into()).map(|roles| roles.value()) else {
            return Err(Kind::Malformed);
        };
        let roles = listed
            .items()
            .map(|role| Delegated::of(&role))
            .collect::<Result<Vec<_>, Kind>>()?;
        each_once(roles.iter().map(|role| Ok((role.name.as_str(), ()))))?;
        let (keys, unhashed) = keys(&node.get("keys".into()).ok_or(Kind::Malformed)?)?;
        Ok(Self {
            keys,
            unhashed,
            roles,
        })
    }

    /// The keys of the file, among them those of every role it trusts.
    pub(crate) const fn keys(&self) -> &Keys {
        &self.keys
    }

    /// The role at `place`.
    pub(crate) fn role(&self, place: usize) -> Option<&Delegated> {
        self.roles.get(place)
    }
}

impl Delegated {
    fn of(node: &Node<'_>) -> Result<Self, Kind> {
        let name = node
            .get("name".into())
            .and_then(|name| name.as_str())
            .filter(|name| TOP_LEVEL.iter().all(|top| top.name() != *name))
            .ok_or(Kind::Malformed)?;
        let Some(Value::Bool(terminating)) =
            node.get("terminating".into()).map(|ends| ends.value())
        else {
            return Err(Kind::Malformed);
        };
        Ok(Self {
            name: name.to_owned(),
            signers: Signers::of(node)?,
            terminating,
            paths: Paths::of(node)?,
        })
    }
}

impl Paths {
    /// The paths the role `node` is trusted with, written the one way or
    /// the other. A role written with neither is trusted with none.
    fn of(node: &Node<'_>) -> Result<Self, Kind> {
        match (
            node.get("paths".into()),
            node.get("path_hash_prefixes".into()),
        ) {
            (Some(_), Some(_)) => Err(Kind::Malformed),
            (None, Some(prefixes)) => texts(&prefixes).map(Self::Hashed),
            (None, None) => Ok(Self::Patterns(Vec::new())),
            (Some(patterns), None) => {
                // The shell's patterns: no wildcard takes a `/`, and `**`
                // is a `*`.
                let options = Options::new().deep(false).classes(true);
                texts(&patterns)?
                    .iter()
                    .map(|pattern| Glob::with(pattern, options).map_err(|_| Kind::Malformed))
                    .collect::<Result<_, _>>()
                    .map(Self::Patterns)
            }
        }
    }

    fn hold(&self, path: &str) -> bool {
        match self {
            Self::Patterns(patterns) => patterns.iter().any(|pattern| pattern.matches(path)),
            Self::Hashed(prefixes) => {
                let hash = encode_hex(&Hash::Sha256.digest(path.as_bytes()));
                prefixes.iter().any(|prefix| hash.starts_with(prefix))
            }
        }
    }
}

/// The texts the array `node` lists.
fn texts(node: &Node<'_>) -> Result<Vec<String>, Kind> {
    let Value::Array(listed) = node.value() else {
        return Err(Kind::Malformed);
    };
    listed
        .items()
        .map(|text| text.as_str().map(str::to_owned).ok_or(Kind::Malformed))
        .collect()
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;

    /// However many roles match, those that are not asked are not looked
    /// at, and nothing of the file is copied for those that are.
    #[test]
    fn a_role_is_looked_for_as_it_is_asked() {
        let role = |place: usize| Delegated {
            name: place.to_string(),
            signers: Signers {
                keys: BTreeSet::new(),
                threshold: 1,
            },
            terminating: false,
            // One in ten is trusted with the path.
            paths: Paths::Hashed(vec![if place % 10 == 9 { "" } else { "-" }.to_owned()]),
        };
        let by = Arc::new(Delegations {
            keys: Keys::new(),
            unhashed: false,
            roles: (0..1000).map(role).collect(),
        });
        let mut asking = Asking::all(Arc::clone(&by));
        for (place, passed) in [(9, 10), (19, 20), (29, 30)] {
            assert_eq!(asking.next("a"), Some(place));
            assert_eq!(asking.passed, passed);
        }
        assert_eq!(Arc::strong_count(&by), 2);
        asking.passed = 1000;
        assert_eq!(asking.next("a"), None);
        assert_eq!(by.role(29).map(|role| role.name.as_str()), Some("29"));
        assert!(by.role(1000).is_none());
    }
}
