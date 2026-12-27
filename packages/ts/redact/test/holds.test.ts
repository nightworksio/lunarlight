// Whether a name alone says that what is under it is to be removed. The vectors of
// `vectors/redact/holds/` hold the answers; these hold what a call is made with.
import { expect, test } from 'vitest';

import { Redactor, holdsKey } from '../src/index.ts';

test('a name is held by any of the kinds of key it is asked by', () => {
    const keys = {
        sets: ['private_content'],
        named: ['pin'],
        holding: ['seed'],
        ending: ['_code'],
    } as const;
    for (const name of ['filename', 'PIN', 'my-seed-words', 'doorCode']) {
        expect(holdsKey(keys, name), name).toBe(true);
    }
    for (const name of ['password', 'spin', 'coder', '']) {
        expect(holdsKey(keys, name), name).toBe(false);
    }
    expect(holdsKey({}, 'password')).toBe(false);
});

test('a name that is held is one whose value a redactor of the same keys removes', () => {
    const keys = { sets: ['credentials'] } as const;
    const redactor = new Redactor({ keys });
    for (const name of ['DB_PASSWORD', 'clientSecret', 'max_tokens', 'compass']) {
        const shown = JSON.stringify(redactor.value({ [name]: 'correct horse' }));
        expect(shown.includes('correct horse'), name).toBe(!holdsKey(keys, name));
    }
});
