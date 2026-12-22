// The vectors of `vectors/encoding/` that ask for percent-encoding, answered by this package's
// encoder and decoder, and those that ask the lenient reader of base64, answered by the one reader
// here that is as lenient and no more: a structured field's byte sequence.
import { expect, test } from 'vitest';
import { hex } from '@nightworksio/lunarlight-bytes';

import { vectorsOf } from '../../tools/files.ts';
import { type Fields, type Vector, failures, fields, text } from '../../tools/vectors.ts';
import {
    FORM_KEPT,
    StructuredError,
    UNRESERVED,
    dictionary,
    percentDecode,
    percentEncode,
    percentForm,
} from '../src/index.ts';

/** The vectors below `kind`. */
function below(kind: string): Vector[] {
    return vectorsOf('encoding').filter(({ path }) => path.startsWith(kind));
}

/** What `percent/encode/` asks. */
function encoded(input: Fields): string {
    const given = fields(input, ['text', 'kept', 'form']);
    const kept = given['kept'] === undefined ? '' : text(given['kept']);
    const base = given['form'] === true ? FORM_KEPT : UNRESERVED;
    return percentEncode(text(given['text']), kept, base);
}

/** What `percent/form/` asks. */
function form(input: Fields): string {
    return percentForm(text(fields(input, ['text'])['text']));
}

/** What `percent/decode/` asks. */
function decoded(input: Fields): number[] {
    return [...percentDecode(text(fields(input, ['text'])['text']))];
}

/**
 * What `base64/lenient/` asks, read as the byte sequence of a dictionary's one member: a text that
 * is none is no field, as is one that holds what a byte sequence cannot.
 */
function lenient(input: Fields): string | null {
    const written = text(fields(input, ['text'])['text']);
    try {
        const member = dictionary(`a=:${written}:`).get('a');
        const bare = member !== undefined && 'bare' in member ? member.bare : undefined;
        if (bare?.kind !== 'bytes') {
            throw new TypeError(`${JSON.stringify(written)} was read as no byte sequence`);
        }
        return hex(bare.value);
    } catch (refused) {
        if (refused instanceof StructuredError) {
            return null;
        }
        throw refused;
    }
}

test('bytes are percent-encoded as vectors/encoding/ expects them', async () => {
    const asked = below('percent/encode/');
    expect(asked.length).toBeGreaterThanOrEqual(15);
    expect(await failures(asked, encoded)).toEqual([]);
});

test('a form writes a value as vectors/encoding/ expects it', async () => {
    const asked = below('percent/form/');
    expect(asked.length).toBeGreaterThanOrEqual(6);
    expect(await failures(asked, form)).toEqual([]);
});

test('a text is percent-decoded as vectors/encoding/ expects it', async () => {
    const asked = below('percent/decode/');
    expect(asked.length).toBeGreaterThanOrEqual(11);
    expect(await failures(asked, decoded)).toEqual([]);
});

test('a byte sequence is read as leniently as vectors/encoding/ expects base64 to be', async () => {
    const asked = below('base64/lenient/');
    expect(asked.length).toBeGreaterThanOrEqual(24);
    expect(await failures(asked, lenient)).toEqual([]);
});
