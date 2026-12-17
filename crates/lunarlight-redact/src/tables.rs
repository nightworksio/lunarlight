//! The patterns and the lists of words the twins in other languages hold
//! themselves to, written into `tables.json` for their tests to read, each
//! under the name of its constant: the words of a key, the shapes that ship,
//! what a segment of a URL's path is written with, the parts of a private
//! key's block, the bounds of a line, what a line is made of to slow a
//! rule down, how long values learned are held and how many are many,
//! which names a marker shows, what a reference's name is and what goes on
//! a value handed, and which JSON scalars after a quoted key are left or
//! written between quotes.

use std::str;

use lunarlight_testkit::tables::Tables;
use serde_json::json;

use crate::block::{BODY, BODY_START, FULL, HEADER, LONGEST_EDGE, NAME, PATTERN, RUN, WITHIN};
use crate::checksum::Checksum;
use crate::fields::flags::{BETWEEN, DATABASES, LOGINS};
use crate::fields::{
    ABOUT, BELOW, LITERALS, LONGEST_NAME, NESTED, NEXT, NUMBER, ONE_WORD, PLACE, SHORTEST_KEY,
    SHORTEST_PASSWORD, SOURCE, SOURCE_ENDS, WORDS,
};
use crate::keys::{
    ACCOUNTS, CREDENTIAL_ENDINGS, CREDENTIAL_LAST_WORDS, CREDENTIALS, PRIVATE_CONTENT, RESULTS,
    UNITS,
};
use crate::reference;
use crate::rules::READINGS;
use crate::rules::marked::{LONGEST_SHOWN_NAME, SHOWN_NAME_SIGNS};
use crate::scan::LOOK;
use crate::shape::{ESCAPED, RANDOM, SEGMENT, SHAPES, SLASH};
use crate::spared::{GLUED, GLUED_AFTER, NAMED_MARKER};
use crate::stream::LONGEST;
use crate::testing::PARTS;
use crate::{Learned, MOST_LAYERS};

#[test]
fn the_tables_are_the_constants() {
    // `json!` reads an object of this many members past the compiler's
    // recursion limit, so the tables are written as two halves, joined.
    let mut tables = json!({
        "ABOUT": ABOUT,
        "ACCOUNTS": ACCOUNTS,
        "BELOW": BELOW,
        "BETWEEN": BETWEEN,
        "BODY": BODY,
        "BODY_START": BODY_START,
        "CREDENTIALS": CREDENTIALS,
        "ESCAPED": ESCAPED,
        "GLUED": GLUED,
        "GLUED_AFTER": GLUED_AFTER,
        "CREDENTIAL_ENDINGS": CREDENTIAL_ENDINGS,
        "CREDENTIAL_LAST_WORDS": CREDENTIAL_LAST_WORDS,
        "MANY_VALUES": Learned::MANY_VALUES,
        "DATABASES": DATABASES,
        "FULL": FULL,
        "HEADER": HEADER,
        "LITERALS": LITERALS,
        "LOGINS": LOGINS,
        "LONGEST": LONGEST,
        "LONGEST_EDGE": LONGEST_EDGE,
        "LONGEST_NAME": LONGEST_NAME,
        "LONGEST_REFERENCE": reference::MOST_BYTES,
        "LONGEST_WORD": reference::MOST_WORD_BYTES,
        "LOOK": LOOK,
        "MARGIN_SECONDS": Learned::MARGIN.as_secs(),
        "MOST_LAYERS": MOST_LAYERS,
    });
    let more = json!({
        "LONGEST_SHOWN_NAME": LONGEST_SHOWN_NAME,
        "NAME": NAME,
        "NAMED_MARKER": NAMED_MARKER,
        "NESTED": NESTED,
        "NEXT": NEXT,
        "NUMBER": NUMBER,
        "ONE_WORD": ONE_WORD,
        "PARTS": PARTS.as_slice(),
        "PATTERN": PATTERN,
        "PLACE": PLACE,
        "PRIVATE_CONTENT": PRIVATE_CONTENT,
        "RANDOM": RANDOM,
        "READINGS": READINGS,
        "RESULTS": RESULTS,
        "RETAINED_SECONDS": Learned::RETAINED.as_secs(),
        "RUN": RUN,
        "SEGMENT": SEGMENT,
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
        "SHOWN_NAME_SIGNS": SHOWN_NAME_SIGNS,
        "SLASH": SLASH,
        "SOURCE": str::from_utf8(SOURCE).unwrap(),
        "SOURCE_ENDS": str::from_utf8(SOURCE_ENDS).unwrap(),
        "UNITS": UNITS,
        "WITHIN": WITHIN,
        "WORDS": WORDS,
    });
    tables
        .as_object_mut()
        .unwrap()
        .extend(more.as_object().unwrap().clone());
    Tables::new(env!("CARGO_MANIFEST_DIR"))
        .check(&tables)
        .unwrap();
}
