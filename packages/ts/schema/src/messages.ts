// What this package says to a person, each message a function of its arguments.
//
// Written from the crate's `messages/en.toml` by `lunarlight-catalog`, and never by hand: a test
// fails where the two differ.

import * as said from '@nightworksio/lunarlight-said';

/** A keyword is a word of the language schemas are written in. */
export function kindUntaken(): said.Message {
    return new said.Message('schema.kind.untaken', 'the keyword is not one this reader takes');
}

/** The number names the edition of JSON Schema and stays as it is. */
export function kindDialect(): said.Message {
    return new said.Message('schema.kind.dialect', 'the schema is of another dialect than 2020-12');
}

/** Each keyword takes a value of its own kind, such as a number. */
export function kindInvalid(): said.Message {
    return new said.Message('schema.kind.invalid', 'the keyword holds what it does not take');
}

/** A pattern is a regular expression a text is matched by. */
export function kindPattern(): said.Message {
    return new said.Message('schema.kind.pattern', 'the pattern is not one this reader takes');
}

/** A reference names another schema. Nothing is fetched from the network. */
export function kindRemote(): said.Message {
    return new said.Message('schema.kind.remote', 'the reference names a document that was not handed over');
}

/** A reference names another schema by its place in a document. */
export function kindUnresolved(): said.Message {
    return new said.Message('schema.kind.unresolved', 'the reference names no schema of its document');
}

/** The name is that of a document, a schema, a key or a type. */
export function kindDuplicate(): said.Message {
    return new said.Message('schema.kind.duplicate', 'the name is given twice');
}

/** The value is the one that is checked; a check of this schema would never end. */
export function kindCycle(): said.Message {
    return new said.Message('schema.kind.cycle', 'the schema reaches itself without reading into the value');
}

/** The limits are set by the application. The limit is a count of bytes, documents, schemas, instructions of a pattern or digits. */
export function kindTooLarge(limit: number | bigint): said.Message {
    return new said.Message('schema.kind.too_large', `the schema or the text is past its limit of ${limit}`, [
        said.publicly('limit', said.whole(limit)),
    ]);
}

/** The limit is how many arrays and objects a text holds within each other, or how many schemas a check or a model applies within each other. */
export function kindTooDeep(limit: number | bigint): said.Message {
    return new said.Message('schema.kind.too_deep', `the schema or the text nests past its limit of ${limit}`, [
        said.publicly('limit', said.whole(limit)),
    ]);
}

/** The work of a check is counted, and the limits hold it. */
export function kindTooMuch(limit: number | bigint): said.Message {
    return new said.Message('schema.kind.too_much', `the check does more work than its limit of ${limit}`, [
        said.publicly('limit', said.whole(limit)),
    ]);
}

/** A model of types is what code is written from. */
export function kindUnmodelled(): said.Message {
    return new said.Message('schema.kind.unmodelled', 'the schema has no place in a model of types');
}

/** What is one of the messages under `kind`, the first half of this sentence. The document is the name of the schema's, and the other text a place in it. */
export function placeSchema(what: said.Message, document: string, at: string): said.Message {
    return new said.Message('schema.place.schema', `${what.english}, in ${said.quoted(document)} at ${said.quoted(at)}`, [
        said.publicly('what', said.nested(what.said)),
        said.privately('document', said.text(document)),
        said.privately('at', said.text(at)),
    ]);
}

/** What is one of the messages under `kind`, the first half of this sentence. The keyword is one of the schema's own, the document its name, and the last a place in it. */
export function placeKeyword(what: said.Message, keyword: string, document: string, at: string): said.Message {
    return new said.Message('schema.place.keyword', `${what.english}: \`${keyword}\`, in ${said.quoted(document)} at ${said.quoted(at)}`, [
        said.publicly('what', said.nested(what.said)),
        said.privately('keyword', said.text(keyword)),
        said.privately('document', said.text(document)),
        said.privately('at', said.text(at)),
    ]);
}

/** What is one of the messages under `kind`, the first half of this sentence. The document is the name of the schema's; its lines are counted from 1 and its bytes from 0. */
export function placeSchemaByte(what: said.Message, document: string, line: number | bigint, byte: number | bigint): said.Message {
    return new said.Message('schema.place.schema_byte', `${what.english}, in ${said.quoted(document)} on line ${line} at byte ${byte}`, [
        said.publicly('what', said.nested(what.said)),
        said.privately('document', said.text(document)),
        said.publicly('line', said.whole(line)),
        said.publicly('byte', said.whole(byte)),
    ]);
}

/** What is one of the messages under `kind`, the first half of this sentence. The value is the document that is checked; its lines are counted from 1 and its bytes from 0. */
export function placeValueByte(what: said.Message, line: number | bigint, byte: number | bigint): said.Message {
    return new said.Message('schema.place.value_byte', `${what.english}, in the value checked on line ${line} at byte ${byte}`, [
        said.publicly('what', said.nested(what.said)),
        said.publicly('line', said.whole(line)),
        said.publicly('byte', said.whole(byte)),
    ]);
}

/** What is one of the messages under `kind`, the first half of this sentence. The value is the document that is checked. */
export function placeValue(what: said.Message): said.Message {
    return new said.Message('schema.place.value', `${what.english}, in the value checked`, [
        said.publicly('what', said.nested(what.said)),
    ]);
}
