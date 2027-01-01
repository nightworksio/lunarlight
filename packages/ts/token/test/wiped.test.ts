// The bytes of a secret that is refused are left nowhere: what was read of it is wiped.
import { expect, test, vi } from 'vitest';

import { TokenError, Totp } from '../src/index.ts';

test('what was read of a secret that is no base32 is wiped', () => {
    const made = vi.spyOn(globalThis, 'Uint8Array');
    const refused: string[] = [
        // A letter that is none, after twelve of a secret, and a last letter that is half of one.
        'GEZDGNBVGY3T1OJQ',
        'GEZDGNBVGY3TQOJQB',
    ];
    for (const text of refused) {
        made.mockClear();
        expect(() => Totp.fromBase32(text)).toThrow(TokenError);
        const bytes = made.mock.results.map(({ value }) => value as Uint8Array);
        expect(bytes.map((each) => each.length)).toContain(10);
        expect(bytes.flatMap((each) => [...each]).every((byte) => byte === 0)).toBe(true);
    }
    made.mockRestore();
});
