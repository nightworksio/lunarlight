//! The types of a document of any writer that a contract holds: each
//! schema that reads as types, and names none that does not.

use std::collections::{BTreeMap, BTreeSet};

use super::Skips;
use super::skipped::{Reason, Skipped};
use crate::contract::{Contract, length};
use crate::error::{Error, Kind};
use crate::format::Formats;
use crate::limits::Limits;

/// How many types are left out for a schema that does not read, each
/// after the model of every type was read anew, before the document is
/// refused. What those rounds read is charged beside what the document's
/// references lead to, so they cost no more than that bound says.
pub(super) const MOST_ROUNDS: usize = 64;

/// A type a document may give a contract: a component, or the schema of a
/// body or an answer written in place.
pub(super) struct Candidate {
    pub(super) name: String,
    /// Its schema, written as the contract reads one.
    pub(super) schema: String,
    /// The name of each type it names.
    pub(super) names: Vec<String>,
    /// Where it is in the document, as a pointer and as a byte.
    pub(super) at: String,
    pub(super) position: usize,
    /// Where it holds a reference to no type of the document, where it
    /// does.
    pub(super) broken: Option<(usize, String)>,
}

/// The contract of the types among `candidates` that read as types, and
/// their names. A type is left out, and listed in `skips`, where it holds
/// a reference to no type, where its schema is refused, and where it names
/// one left out. The contract reads them within `limits`: types longer
/// together than those take are refused in the first round, before any is
/// read.
pub(super) fn kept(
    candidates: &[Candidate],
    skips: &mut Skips,
    limits: Limits,
) -> Result<(Contract, BTreeSet<String>), Error> {
    let by: BTreeMap<&str, usize> = candidates
        .iter()
        .enumerate()
        .map(|(at, candidate)| (candidate.name.as_str(), at))
        .collect();
    let mut users: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    let mut first = Vec::new();
    for (at, candidate) in candidates.iter().enumerate() {
        let mut whole = true;
        for name in &candidate.names {
            if let Some(to) = by.get(name.as_str()) {
                users.entry(*to).or_default().push(at);
            } else {
                whole = false;
            }
        }
        if let Some((position, place)) = &candidate.broken {
            skips.add(*position, Skipped::new(Reason::Reference, place.clone()));
            first.push(at);
        } else if !whole {
            let place = candidate.at.clone();
            skips.add(candidate.position, Skipped::new(Reason::Reference, place));
            first.push(at);
        }
    }
    let mut left = Left {
        candidates,
        users,
        out: first.iter().copied().collect(),
    };
    for at in first {
        left.leave(at, skips);
    }
    let mut rounds: usize = 0;
    loop {
        let held = candidates
            .iter()
            .enumerate()
            .filter(|(at, _)| !left.out.contains(at))
            .map(|(_, candidate)| (candidate.name.as_str(), candidate.schema.as_str()));
        let error = match Contract::new()
            .within(limits)
            .naming(held.clone(), Formats::Any)
        {
            Ok(contract) => {
                let names = held.map(|(name, _)| name.to_owned()).collect();
                return Ok((contract, names));
            }
            Err(error) => error,
        };
        let alone = error.reason() != Kind::TooLarge && rounds < MOST_ROUNDS;
        let refused = by.get(error.at()).copied().filter(|_| alone);
        let Some((at, candidate)) = refused.and_then(|at| Some((at, candidates.get(at)?))) else {
            return Err(error);
        };
        rounds = rounds.saturating_add(1);
        let skipped = Skipped::with(Reason::Schema, candidate.at.clone(), error);
        skips.add(candidate.position, skipped);
        left.leave(at, skips);
        // What the next round reads again is charged before it is read.
        let again = candidates
            .iter()
            .enumerate()
            .filter(|(at, _)| !left.out.contains(at))
            .map(|(_, candidate)| length(&candidate.name, &candidate.schema));
        skips.charge(again.fold(0, usize::saturating_add));
        skips.bounded()?;
    }
}

/// The types left out, and which type names which.
struct Left<'c> {
    candidates: &'c [Candidate],
    /// Each type that names a type, by the one named.
    users: BTreeMap<usize, Vec<usize>>,
    out: BTreeSet<usize>,
}

impl Left<'_> {
    /// Leaves out the type `at`, which is listed already, and each type
    /// that names one left out, listed as it is found.
    fn leave(&mut self, at: usize, skips: &mut Skips) {
        self.out.insert(at);
        let mut open = vec![at];
        while let Some(gone) = open.pop() {
            for user in self.users.get(&gone).into_iter().flatten() {
                if !self.out.insert(*user) {
                    continue;
                }
                if let Some(candidate) = self.candidates.get(*user) {
                    let skipped = Skipped::new(Reason::Reference, candidate.at.clone());
                    skips.add(candidate.position, skipped);
                }
                open.push(*user);
            }
        }
    }
}
