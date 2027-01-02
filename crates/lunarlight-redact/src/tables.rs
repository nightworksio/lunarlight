//! The patterns and the lists of words the twins in other languages hold
//! themselves to, written into `tables.json` for their tests to read, each
//! under the name of its constant: the words of a key, the shapes that ship,
//! what a segment of a URL's path is written with, the parts of a private
//! key's block, the bounds of a line, what a line is made of to slow a
//! rule down, how long values learned are held and how many are many,
//! which names a marker shows and how short a marker may be, how many bytes
//! of a private key's body a stream holds, how a drawn marker begins, how
//! many bytes it writes and the shortest key it is drawn with, what a
//! reference's name is and what goes on a value handed, and which JSON
//! scalars after a quoted key are left or written between quotes.

use std::str;

use lunarlight_testkit::tables::Tables;
use lunarlight_withheld::{CREDENTIAL_ENDINGS, CREDENTIAL_LAST_WORDS};
use serde_json::json;

use crate::block::{
    BODY, BODY_START, FULL, HEADER, MOST_EDGE_BYTES, MOST_RUN, NAME, PATTERN, WITHIN,
};
use crate::checksum::Checksum;
use crate::drawn::{DRAWN, DRAWN_BYTES};
use crate::fields::flags::{BETWEEN, DATABASES, LOGIN_COMMANDS, LOGINS, PROSE};
use crate::fields::opener::{DELIMITERS, ENTRY, KNOWN_TAG};
use crate::fields::{
    ABOUT, BELOW, ESCAPED_AMPERSAND, ESCAPED_EQUALS, LITERALS, MOST_KEY_BYTES, NESTED, NEXT,
    NUMBER, ONE_WORD, PLACE, SHORTEST_KEY, SHORTEST_PASSWORD, SOURCE, SOURCE_ENDS, WORDS,
};
use crate::keys::{ACCOUNTS, CREDENTIALS, PRIVATE_CONTENT, RESULTS, UNITS};
use crate::reference;
use crate::rules::MOST_READINGS;
use crate::rules::body::MOST_HELD_BYTES;
use crate::rules::marked::{MOST_SHOWN_NAME, SHORTEST_MARKER, SHOWN_NAME_SIGNS};
use crate::scan::{MOST_LOOK, PREFIXES};
use crate::shape::{ESCAPED, RANDOM, SEGMENT, SHAPES, SLASH};
use crate::spared::{GLUED, GLUED_AFTER, NAMED_MARKER};
use crate::stream::LONGEST_LINE;
use crate::testing::PARTS;
use crate::{Learned, MOST_LAYERS, MarkerKey};

#[test]
fn the_tables_are_the_constants() {
    // `json!` reads an object of this many members past the compiler's
    // recursion limit, so the tables are written in parts, joined.
    let mut tables = json!({
        "ABOUT": ABOUT,
        "ACCOUNTS": ACCOUNTS,
        "BELOW": BELOW,
        "BETWEEN": BETWEEN,
        "BODY": BODY,
        "BODY_START": BODY_START,
        "CREDENTIALS": CREDENTIALS,
        "ENTRY": ENTRY,
        "ESCAPED": ESCAPED,
        "GLUED": GLUED,
        "GLUED_AFTER": GLUED_AFTER,
        "CREDENTIAL_ENDINGS": CREDENTIAL_ENDINGS,
        "CREDENTIAL_LAST_WORDS": CREDENTIAL_LAST_WORDS,
        "MANY_VALUES": Learned::MANY_VALUES,
        "DATABASES": DATABASES,
        "DELIMITERS": DELIMITERS,
        "DRAWN": DRAWN,
        "DRAWN_BYTES": DRAWN_BYTES,
        "FULL": FULL,
        "HEADER": HEADER,
        "KNOWN_TAG": KNOWN_TAG,
        "LITERALS": LITERALS,
        "LOGINS": LOGINS,
        "LONGEST_LINE": LONGEST_LINE,
        "MOST_EDGE_BYTES": MOST_EDGE_BYTES,
        "MOST_KEY_BYTES": MOST_KEY_BYTES,
        "MOST_LOOK": MOST_LOOK,
        "MARGIN_SECONDS": Learned::MARGIN.as_secs(),
        "MOST_BYTES": reference::MOST_BYTES,
        "MOST_HELD_BYTES": MOST_HELD_BYTES,
        "MOST_LAYERS": MOST_LAYERS,
        "MOST_WORD_BYTES": reference::MOST_WORD_BYTES,
    });
    let more = json!({
        "MOST_SHOWN_NAME": MOST_SHOWN_NAME,
        "NAME": NAME,
        "NAMED_MARKER": NAMED_MARKER,
        "NESTED": NESTED,
        "NEXT": NEXT,
        "NUMBER": NUMBER,
        "ONE_WORD": ONE_WORD,
        "PARTS": PARTS.as_slice(),
        "PATTERN": PATTERN,
        "PLACE": PLACE,
        "PREFIXES": PREFIXES,
        "PRIVATE_CONTENT": PRIVATE_CONTENT,
        "RANDOM": RANDOM,
        "MOST_READINGS": MOST_READINGS,
        "RESULTS": RESULTS,
        "RETAINED_SECONDS": Learned::RETAINED.as_secs(),
        "MOST_RUN": MOST_RUN,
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
        "SHORTEST_MARKER": SHORTEST_MARKER,
        "SHORTEST_MARKER_KEY": MarkerKey::SHORTEST,
        "SHORTEST_PASSWORD": SHORTEST_PASSWORD,
        "SHOWN_NAME_SIGNS": SHOWN_NAME_SIGNS,
        "SLASH": SLASH,
        "SOURCE": str::from_utf8(SOURCE).unwrap(),
        "SOURCE_ENDS": str::from_utf8(SOURCE_ENDS).unwrap(),
        "UNITS": UNITS,
        "WITHIN": WITHIN,
        "WORDS": WORDS,
    });
    let fields = json!({
        "ESCAPED_AMPERSAND": ESCAPED_AMPERSAND,
        "ESCAPED_EQUALS": ESCAPED_EQUALS,
        "LOGIN_COMMANDS": LOGIN_COMMANDS,
        "PROSE": PROSE,
    });
    for part in [more, fields] {
        tables
            .as_object_mut()
            .unwrap()
            .extend(part.as_object().unwrap().clone());
    }
    Tables::new(env!("CARGO_MANIFEST_DIR"))
        .check(&tables)
        .unwrap();
}
