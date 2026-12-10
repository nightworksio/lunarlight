//! The patterns and the lists of words the twins in other languages hold
//! themselves to, written into `tables.json` for their tests to read, each
//! under the name of its constant: the words of a key, the shapes that ship
//! and the parts of a private key's block, the length of each country's IBAN,
//! the bounds of a line, and what a line is made of to slow a rule down.

use std::str;

use lunarlight_testkit::tables::Tables;
use serde_json::json;

use crate::MOST_LAYERS;
use crate::block::{BODY, BODY_START, FULL, HEADER, LONGEST_EDGE, NAME, PATTERN, RUN, WITHIN};
use crate::checksum::{Checksum, IBAN_LENGTHS};
use crate::fields::flags::{BETWEEN, DATABASES, LOGINS};
use crate::fields::{
    ABOUT, BELOW, LONGEST_NAME, NESTED, NEXT, ONE_WORD, PLACE, SHORTEST_KEY, SHORTEST_PASSWORD,
    SOURCE, SOURCE_ENDS, WORDS,
};
use crate::keys::{
    ACCOUNTS, CREDENTIAL_ENDINGS, CREDENTIAL_LAST_WORDS, CREDENTIALS, PRIVATE_CONTENT, RESULTS,
    UNITS,
};
use crate::rules::READINGS;
use crate::scan::LOOK;
use crate::shape::{RANDOM, SHAPES};
use crate::stream::LONGEST;
use crate::testing::PARTS;

#[test]
fn the_tables_are_the_constants() {
    Tables::new(env!("CARGO_MANIFEST_DIR"))
        .check(&json!({
            "ABOUT": ABOUT,
            "ACCOUNTS": ACCOUNTS,
            "BELOW": BELOW,
            "BETWEEN": BETWEEN,
            "BODY": BODY,
            "BODY_START": BODY_START,
            "CREDENTIALS": CREDENTIALS,
            "CREDENTIAL_ENDINGS": CREDENTIAL_ENDINGS,
            "CREDENTIAL_LAST_WORDS": CREDENTIAL_LAST_WORDS,
            "DATABASES": DATABASES,
            "FULL": FULL,
            "HEADER": HEADER,
            "LOGINS": LOGINS,
            "LONGEST": LONGEST,
            "LONGEST_EDGE": LONGEST_EDGE,
            "LONGEST_NAME": LONGEST_NAME,
            "LOOK": LOOK,
            "MOST_LAYERS": MOST_LAYERS,
            "NAME": NAME,
            "NESTED": NESTED,
            "NEXT": NEXT,
            "ONE_WORD": ONE_WORD,
            "PARTS": PARTS.as_slice(),
            "PATTERN": PATTERN,
            "PLACE": PLACE,
            "PRIVATE_CONTENT": PRIVATE_CONTENT,
            "RANDOM": RANDOM,
            "READINGS": READINGS,
            "RESULTS": RESULTS,
            "RUN": RUN,
            "IBAN_LENGTHS": IBAN_LENGTHS
                .iter()
                .map(|(country, length)| ((*country).to_owned(), json!(length)))
                .collect::<serde_json::Map<_, _>>(),
            "SHAPES": SHAPES
                .iter()
                .map(|(name, pattern, proof, checksum)| json!([
                    name,
                    pattern,
                    proof,
                    checksum.map(Checksum::name)
                ]))
                .collect::<Vec<_>>(),
            "SHORTEST_KEY": SHORTEST_KEY,
            "SHORTEST_PASSWORD": SHORTEST_PASSWORD,
            "SOURCE": str::from_utf8(SOURCE).unwrap(),
            "SOURCE_ENDS": str::from_utf8(SOURCE_ENDS).unwrap(),
            "UNITS": UNITS,
            "WITHIN": WITHIN,
            "WORDS": WORDS,
        }))
        .unwrap();
}
