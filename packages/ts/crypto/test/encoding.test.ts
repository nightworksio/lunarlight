// The vectors of `vectors/encoding/` that ask for base64 and hexadecimal, answered by what this
// package and `bytes` write and read: the standard alphabet, base64url without its padding, and
// hexadecimal digits. The Rust crate writes and reads more spellings than a package here does, and
// a vector that asks for one of those is passed over.
import { expect, test } from 'vitest';
import { base64 as written, isLowerHex } from '@nightworksio/lunarlight-bytes';

import { vectorsOf } from '../../tools/files.ts';
import { type Fields, type Vector, failures, fields, hexBytes, text } from '../../tools/vectors.ts';
import { base64, base64url, fromBase64, fromBase64url, fromHex, hex } from '../src/index.ts';

/** A choice of a vector, which is `false` where it is left out. */
function chosen(value: unknown): boolean {
    if (value !== undefined && typeof value !== 'boolean') {
        throw new TypeError(`${JSON.stringify(value)} is no choice`);
    }
    return value === true;
}

/** The vectors below `kind` whose input `carried` says a package here answers. */
function below(kind: string, carried: (input: Fields) => boolean): Vector[] {
    return vectorsOf('encoding').filter(
        ({ path, input }) => path.startsWith(kind) && carried(input),
    );
}

/** Whether a package here writes the spelling `input` asks: base64url without its padding alone. */
function writes(input: Fields): boolean {
    return !chosen(input['url']) || chosen(input['unpadded']);
}

/** Whether a package here reads the spelling `input` asks: each alphabet as it is written here. */
function reads(input: Fields): boolean {
    return chosen(input['url']) === chosen(input['unpadded']);
}

/** What `base64/encode/` asks: base64url is written without its padding alone. */
function encoded(input: Fields): string {
    const given = fields(input, ['hex', 'url', 'unpadded']);
    const bytes = hexBytes(given['hex']);
    if (chosen(given['url'])) {
        return base64url(bytes);
    }
    return chosen(given['unpadded']) ? written(bytes, false) : base64(bytes);
}

/** What `base64/decode/` asks: each alphabet is read in the one spelling it is written in here. */
function decoded(input: Fields): string | null {
    const given = fields(input, ['text', 'url', 'unpadded']);
    const asked = text(given['text']);
    const read = chosen(given['url']) ? fromBase64url(asked) : fromBase64(asked);
    return read === undefined ? null : hex(read);
}

/** What `hex/encode/` asks, in lower case. */
function digits(input: Fields): string {
    const given = fields(input, ['base64', 'upper']);
    const bytes = fromBase64(text(given['base64']));
    if (bytes === undefined) {
        throw new TypeError(`${JSON.stringify(given['base64'])} is no base64`);
    }
    return hex(bytes);
}

/** What `hex/decode/` asks: lower case alone is held to by `isLowerHex` beside the reader. */
function undigits(input: Fields): string | null {
    const given = fields(input, ['text', 'lower']);
    const asked = text(given['text']);
    const read = chosen(given['lower']) && !isLowerHex(asked) ? undefined : fromHex(asked);
    return read === undefined ? null : base64(read);
}

test('base64 is written as vectors/encoding/ expects it', async () => {
    const asked = below('base64/encode/', writes);
    expect(asked.length).toBeGreaterThanOrEqual(21);
    expect(await failures(asked, encoded)).toEqual([]);
});

test('base64 is read as vectors/encoding/ expects it', async () => {
    const asked = below('base64/decode/', reads);
    expect(asked.length).toBeGreaterThanOrEqual(31);
    expect(await failures(asked, decoded)).toEqual([]);
});

test('hexadecimal is written in lower case as vectors/encoding/ expects it', async () => {
    const asked = below('hex/encode/', (input) => !chosen(input['upper']));
    expect(asked.length).toBeGreaterThanOrEqual(9);
    expect(await failures(asked, digits)).toEqual([]);
});

test('hexadecimal is read in either case and in lower case alone', async () => {
    const asked = below('hex/decode/', () => true);
    expect(asked.length).toBeGreaterThanOrEqual(24);
    expect(await failures(asked, undigits)).toEqual([]);
});
