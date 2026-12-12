import { describe, expect, test } from 'vitest';

import { Failure } from '../src/index.ts';
import { bytesOf } from '../src/http.ts';

describe('a failure', () => {
    test('says its reason and what it names', () => {
        expect(new Failure('refused').message).toBe('the service refused');
        expect(
            new Failure('refused', { status: 400, code: 'invalid_grant', number: 7 }).message,
        ).toBe('the service refused: invalid_grant (7), status 400');
        expect(new Failure('refused', { number: 7 }).message).toBe('the service refused: 7');
        expect(new Failure('busy', { status: 429, retryAfter: 1_500_000_000n }).message).toBe(
            'the service asked to be asked again later, status 429, for 1s',
        );
        const unsigned = new Failure('unsigned', { crypto: 'refused' });
        expect([unsigned.name, unsigned.kind, unsigned.crypto]).toEqual([
            'Failure',
            'unsigned',
            'refused',
        ]);
    });
});

describe('a response', () => {
    const response = (headers: [string, string][], body: Uint8Array | string | null = null) => ({
        status: 429,
        headers,
        body,
    });

    test('is read as bytes, written as text or as bytes', () => {
        expect(bytesOf(response([], 'é'))).toEqual(new Uint8Array([0xc3, 0xa9]));
        const bytes = new Uint8Array([1]);
        expect(bytesOf(response([], bytes))).toBe(bytes);
        expect(bytesOf(response([]))).toBeNull();
    });
});
