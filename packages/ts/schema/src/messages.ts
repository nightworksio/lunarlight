// What this package says to a person, each message a function of its arguments.
//
// Written from the crate's `messages/en.toml` by `lunarlight-check messages --write`, and never by
// hand: a test fails where the two differ.

import * as said from '@nightworksio/lunarlight-said';

/**
 * The limits are how large and how deeply nested a text may be.
 *
 * `schema.kind.json`
 */
export function kindJson(): said.Message {
    return new said.Message('schema.kind.json', 'the text is not JSON within the limits');
}

/**
 * A keyword is a word of the language schemas are written in.
 *
 * `schema.kind.untaken`
 */
export function kindUntaken(): said.Message {
    return new said.Message('schema.kind.untaken', 'the keyword is not one this reader takes');
}

/**
 * The number names the edition of JSON Schema and stays as it is.
 *
 * `schema.kind.dialect`
 */
export function kindDialect(): said.Message {
    return new said.Message('schema.kind.dialect', 'the schema is of another dialect than 2020-12');
}

/**
 * Each keyword takes a value of its own kind, such as a number.
 *
 * `schema.kind.invalid`
 */
export function kindInvalid(): said.Message {
    return new said.Message('schema.kind.invalid', 'the keyword holds what it does not take');
}

/**
 * A pattern is a regular expression a text is matched by.
 *
 * `schema.kind.pattern`
 */
export function kindPattern(): said.Message {
    return new said.Message('schema.kind.pattern', 'the pattern is not one this reader takes');
}

/**
 * A reference names another schema. Nothing is fetched from the network.
 *
 * `schema.kind.remote`
 */
export function kindRemote(): said.Message {
    return new said.Message('schema.kind.remote', 'the reference names a document that was not handed over');
}

/**
 * A reference names another schema by its place in a document.
 *
 * `schema.kind.unresolved`
 */
export function kindUnresolved(): said.Message {
    return new said.Message('schema.kind.unresolved', 'the reference names no schema of its document');
}

/**
 * The name is that of a document, a schema, a key or a type.
 *
 * `schema.kind.duplicate`
 */
export function kindDuplicate(): said.Message {
    return new said.Message('schema.kind.duplicate', 'the name is given twice');
}

/**
 * The value is the one that is checked; a check of this schema would never end.
 *
 * `schema.kind.cycle`
 */
export function kindCycle(): said.Message {
    return new said.Message('schema.kind.cycle', 'the schema reaches itself without reading into the value');
}

/**
 * The limits are set by the application.
 *
 * `schema.kind.too_large`
 */
export function kindTooLarge(): said.Message {
    return new said.Message('schema.kind.too_large', 'the schema is larger than the limits take');
}

/**
 * The check applies schemas within each other.
 *
 * `schema.kind.too_deep`
 */
export function kindTooDeep(): said.Message {
    return new said.Message('schema.kind.too_deep', 'the check nests deeper than the limits take');
}

/**
 * The work of a check is counted, and the limits hold it.
 *
 * `schema.kind.too_much`
 */
export function kindTooMuch(): said.Message {
    return new said.Message('schema.kind.too_much', 'the check does more work than the limits take');
}

/**
 * A model of types is what code is written from.
 *
 * `schema.kind.unmodelled`
 */
export function kindUnmodelled(): said.Message {
    return new said.Message('schema.kind.unmodelled', 'the schema has no place in a model of types');
}

/**
 * What is one of the messages under `kind`, the first half of this sentence. The document is the name of the schema's, and the other text a place in it.
 *
 * `schema.place.schema`
 */
export function placeSchema(what: said.Message, document: string, at: string): said.Message {
    return new said.Message('schema.place.schema', `${what.english}, in ${said.quoted(document)} at ${said.quoted(at)}`, [
        said.publicly('what', said.nested(what.said)),
        said.privately('document', said.text(document)),
        said.privately('at', said.text(at)),
    ]);
}

/**
 * What is one of the messages under `kind`, the first half of this sentence. The keyword is one of the schema's own, the document its name, and the last a place in it.
 *
 * `schema.place.keyword`
 */
export function placeKeyword(what: said.Message, keyword: string, document: string, at: string): said.Message {
    return new said.Message('schema.place.keyword', `${what.english}: \`${keyword}\`, in ${said.quoted(document)} at ${said.quoted(at)}`, [
        said.publicly('what', said.nested(what.said)),
        said.privately('keyword', said.text(keyword)),
        said.privately('document', said.text(document)),
        said.privately('at', said.text(at)),
    ]);
}

/**
 * What is one of the messages under `kind`, the first half of this sentence. The document is the name of the schema's; its bytes are counted from 0.
 *
 * `schema.place.schema_byte`
 */
export function placeSchemaByte(what: said.Message, document: string, byte: number | bigint): said.Message {
    return new said.Message('schema.place.schema_byte', `${what.english}, in ${said.quoted(document)} at byte ${byte}`, [
        said.publicly('what', said.nested(what.said)),
        said.privately('document', said.text(document)),
        said.publicly('byte', said.whole(byte)),
    ]);
}

/**
 * What is one of the messages under `kind`, the first half of this sentence. The value is the document that is checked; its bytes are counted from 0.
 *
 * `schema.place.value_byte`
 */
export function placeValueByte(what: said.Message, byte: number | bigint): said.Message {
    return new said.Message('schema.place.value_byte', `${what.english}, in the value checked at byte ${byte}`, [
        said.publicly('what', said.nested(what.said)),
        said.publicly('byte', said.whole(byte)),
    ]);
}

/**
 * What is one of the messages under `kind`, the first half of this sentence. The value is the document that is checked.
 *
 * `schema.place.value`
 */
export function placeValue(what: said.Message): said.Message {
    return new said.Message('schema.place.value', `${what.english}, in the value checked`, [
        said.publicly('what', said.nested(what.said)),
    ]);
}
