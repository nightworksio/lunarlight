import { utf8 } from '@nightworksio/lunarlight-bytes';
import { hex } from '@nightworksio/lunarlight-encoding';
import { expect, test } from 'vitest';

import { DIGEST_HASHES, type DigestHash, digestBy, digestHashNamed } from '../src/index.ts';

// Held to the answers the Rust crate's unit tests hold it to; the shared vectors hold the rest.

test('each hash digests abc as FIPS 180 gives it', async () => {
    const abc: Readonly<Record<DigestHash, string>> = {
        'SHA-1': 'a9993e364706816aba3e25717850c26c9cd0d89d',
        'SHA-256': 'ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad',
        'SHA-384':
            'cb00753f45a35e8bb5a03d699ac65007272c32ab0eded1631a8b605a43ff5bed8086072ba1e7cc2358baeca134c825a7',
        'SHA-512':
            'ddaf35a193617abacc417349ae20413112e6fa4e89a97ea20a9eeee64b55d39a2192992a274fc1a836ba3c23a3feebbd454d4423643ce80e2a9ac94fa54ca49f',
    };
    for (const hash of DIGEST_HASHES) {
        expect(hex(await digestBy(hash, utf8('abc'))), hash).toBe(abc[hash]);
    }
});

test('every hash is listed shortest first', async () => {
    const lengths = [];
    for (const hash of DIGEST_HASHES) {
        lengths.push((await digestBy(hash, new Uint8Array())).length);
    }
    expect(lengths).toEqual([20, 32, 48, 64]);
});

test('a hash is found by its name in its case alone, and digests by no other', async () => {
    for (const hash of DIGEST_HASHES) {
        expect(digestHashNamed(hash)).toBe(hash);
    }
    for (const name of ['sha-256', 'Sha-256', 'SHA256', 'SHAKE256', 'SHA-256 ', '']) {
        expect(digestHashNamed(name), name).toBeUndefined();
        await expect(digestBy(name as DigestHash, utf8('abc')), name).rejects.toThrow(
            new TypeError(`no hash is named ${JSON.stringify(name)}`),
        );
    }
});
