//! Which cases fail for each flaw, and why.

use super::Flaw;

/// Each flaw, and the cases about it, which fail where a store has it.
pub(super) const FLAWS: &[(Flaw, &[&str])] = &[
    (
        Flaw::AnswersForNothing,
        &["a key that was never set is absent"],
    ),
    (Flaw::KeepsText, &["a value is read back as it was set"]),
    (
        Flaw::MakesAgain,
        &[
            "a key is made only where there is none",
            "of writers making one key one wins",
        ],
    ),
    (
        Flaw::ReplacesBlindly,
        &[
            "a value is replaced only at its versionstamp",
            "of writers replacing one value one wins",
        ],
    ),
    (
        Flaw::NeverReplaces,
        &[
            "a value is replaced only at its versionstamp",
            "of writers replacing one value one wins",
        ],
    ),
    (
        Flaw::KeepsTheFirst,
        &[
            "a value is replaced only at its versionstamp",
            "of writers replacing one value one wins",
        ],
    ),
    (
        Flaw::DeletesAllTheSame,
        &["a key is deleted only at its versionstamp"],
    ),
    (
        Flaw::NeverDeletes,
        &["a key is deleted only at its versionstamp"],
    ),
    (
        Flaw::DeletesBlindly,
        &[
            "a key is deleted only at its versionstamp",
            "of a write and a delete at one versionstamp one wins",
        ],
    ),
    (
        Flaw::CountsAgain,
        &["a versionstamp is never given out again"],
    ),
    (
        Flaw::ListsThePrefix,
        &[
            "a prefix lists what lies under it and nothing else",
            "a prefix with nothing under it pages no key",
        ],
    ),
    (
        Flaw::ListsByText,
        &[
            "a prefix lists what lies under it and nothing else",
            "a page tells keys apart whatever bytes their parts hold",
        ],
    ),
    (
        Flaw::Joins,
        &[
            "a key is the list of its parts",
            "a key of no parts is refused",
        ],
    ),
    (
        Flaw::KeysEverything,
        &["the keys under a prefix are those it lists"],
    ),
    (
        Flaw::KeysBackwards,
        &["the keys under a prefix are those it lists"],
    ),
    (
        Flaw::LooksFirst,
        &[
            "of writers making one key one wins",
            "of writers replacing one value one wins",
            "of a write and a delete at one versionstamp one wins",
        ],
    ),
    (
        Flaw::WritesInTurn,
        &["a conflict on one key leaves every key of its batch untouched"],
    ),
    (
        Flaw::WritesBlindly,
        &["a conflict on one key leaves every key of its batch untouched"],
    ),
    (
        Flaw::NamesTheFirst,
        &["a conflict on one key leaves every key of its batch untouched"],
    ),
    (
        Flaw::FakesTogether,
        &["a store that writes nothing together refuses a batch and keeps none of it"],
    ),
    (Flaw::TakesAKeyTwice, &["a batch writes each key once"]),
    (Flaw::HoldsFewer, &["a batch is written whole"]),
    (
        Flaw::TakesMore,
        &["a batch of more writes than the store makes together is refused"],
    ),
    (Flaw::StampsNothing, &["a batch is written whole"]),
    (Flaw::KeepsARefusedBatch, &[REFUSED_WHOLE]),
    (Flaw::StampsAsItWas, &[WHOLE]),
    (
        Flaw::WritesThreeInTurn,
        &["a conflict on one key leaves every key of its batch untouched"],
    ),
    (
        Flaw::WritesTwoBlindly,
        &[WHOLE, "of batches that expect the same one is written"],
    ),
    (Flaw::ChecksNothing, &[CHECKED, SKEWED]),
    (Flaw::ChecksAlone, &[CHECKED]),
    (Flaw::WritesWhatItChecks, &[CHECKED]),
    (Flaw::StampsWhatItChecks, &[CHECKED]),
    (Flaw::WritesTwoAndChecksNothing, &[SKEWED]),
    (Flaw::RefusesEveryBatch, &[CHECKED, RECORDS]),
    (Flaw::WritesBlindly, &[CHECKED, SKEWED]),
    (Flaw::NamesTheFirst, &[CHECKED]),
    (Flaw::AnswersForNothing, &[LISTED]),
    (Flaw::RefusesSix, &[LISTED]),
    (Flaw::NeverReplaces, &[LATE]),
    (Flaw::NeverDeletes, &[LATE]),
    (Flaw::KeepsLongerKeys, &[LONGEST, BATCH_HELD]),
    (Flaw::RefusesTheLongest, &[LONGEST]),
    (Flaw::RefusesInItsOwnWords, &[LONGEST]),
    (Flaw::KeepsLargerValues, &[LARGEST, BATCH_HELD]),
    (Flaw::RefusesTheLargest, &[LARGEST]),
    (Flaw::WeighsLast, &[LARGEST]),
];

pub(super) const REFUSED_WHOLE: &str =
    "a store that writes nothing together refuses a batch and keeps none of it";
pub(super) const WHOLE: &str = "a batch is written whole";
pub(super) const CHECKED: &str = "a batch is held to the keys it only checks and leaves them";
pub(super) const SKEWED: &str =
    "of two batches that each write what the other checks one is written";
pub(super) const LISTED: &str =
    "a list of pairs is changed whole or refused before anything is decided";
pub(super) const LATE: &str =
    "a record left after a write went unanswered is unsettled as it may land";
pub(super) const RECORDS: &str =
    "records are changed together or refused before anything is decided";
pub(super) const BATCH_HELD: &str = "a batch is held to the most bytes of a key and of a value";

/// Each flaw of a batch whose case could fail for more than one reason, and
/// the reason it fails for.
pub(super) const BATCHED: &[(Flaw, &str, &str)] = &[
    (
        Flaw::FakesTogether,
        REFUSED_WHOLE,
        "a store that writes nothing together did not refuse a batch",
    ),
    (
        Flaw::KeepsARefusedBatch,
        REFUSED_WHOLE,
        "a store that writes nothing together kept a write of a batch",
    ),
    (
        Flaw::StampsAsItWas,
        WHOLE,
        "a value replaced in a batch kept its versionstamp",
    ),
    (
        Flaw::HoldsFewer,
        WHOLE,
        "a store that writes keys together writes fewer than three",
    ),
    (
        Flaw::ChecksNothing,
        CHECKED,
        "a batch did not name the key it checked that moved",
    ),
    (
        Flaw::WritesWhatItChecks,
        CHECKED,
        "a key that was only checked was written",
    ),
    (
        Flaw::StampsWhatItChecks,
        CHECKED,
        "a batch answered other than a versionstamp for each set and none for each check",
    ),
    (
        Flaw::ChecksNothing,
        SKEWED,
        "other than one of them was written",
    ),
    (
        Flaw::RefusesEveryBatch,
        RECORDS,
        "three records were not changed together",
    ),
    (Flaw::RefusesSix, LISTED, "a list was not changed whole"),
];

pub(super) const LONGEST: &str = "a key of the most bytes is kept and no longer one written";
pub(super) const LARGEST: &str = "a value of the most bytes is kept and a larger one refused";
