import { expect, test } from 'vitest';

import { withheld, withoutCredentials } from '../src/index.ts';

/** A stand-in for a credential, assembled so no value that reads as one sits in this source. */
const SECRET = ['abcdef', '1234', '567890'].join('');

/** A key as a service puts one in a path: thirty-two hexadecimal digits. */
const KEY = ['0123456789', 'abcdef', '0123456789', 'abcdef'].join('');

// Each rule withholds one place in a word and shows the rest of it as it was written, and the rest
// is where another rule's credential stands. Each line is pinned whole, and read a second time.
test.each([
    // A login in front of an address whose query names a key.
    [
        `said: https://ana:${SECRET}@api.example/v1?apikey=${SECRET} and more`,
        'said: https://[REDACTED]@api.example/v1?[REDACTED] and more',
    ],
    // The marker word in the login, the host or the path rather than in the parameter.
    [
        `said: https://user:${SECRET}@api.example/v1?q=1 and more`,
        'said: https://[REDACTED]@api.example/v1?[REDACTED] and more',
    ],
    [
        `said: https://ana:${SECRET}@auth.example/v1?q=1 and more`,
        'said: https://[REDACTED]@auth.example/v1?[REDACTED] and more',
    ],
    // A login of a name alone, which can be the token itself.
    [
        `said: https://ana@api.example/v1?apikey=${SECRET} and more`,
        'said: https://[REDACTED]@api.example/v1?[REDACTED] and more',
    ],
    // A password with an equals sign in it.
    [
        `said: https://user:${SECRET}=${SECRET}@api.example/ and more`,
        'said: https://[REDACTED]@api.example/ and more',
    ],
    // A login written with its `@` and `:` percent-encoded.
    [
        `said: https://ana%40mail.example%3A${SECRET}@api.example/v1?apikey=x and more`,
        'said: https://[REDACTED]@api.example/v1?[REDACTED] and more',
    ],
    [
        `said: https://ana%3A${SECRET}@api.example/ and more`,
        'said: https://[REDACTED]@api.example/ and more',
    ],
    // A setting whose value is an address with a login, joined by `=` and by `:`.
    [`url=https://ana:${SECRET}@api.example/v1`, 'url=https://[REDACTED]@api.example/v1'],
    [
        `said: url=https://ana:${SECRET}@api.example/v1?apikey=${SECRET} and more`,
        'said: url=https://[REDACTED]@api.example/v1?[REDACTED] and more',
    ],
    [
        `said: api_key:https://ana:${SECRET}@api.example/x?k=v and more`,
        'said: api_key:[REDACTED] and more',
    ],
    // Several addresses in one word, and several on one line.
    [
        `PEERS=https://ana:${SECRET}@one.example,https://bob:${SECRET}@two.example`,
        'PEERS=https://[REDACTED]@one.example,https://[REDACTED]@two.example',
    ],
    [
        `said: https://one.example/,https://bob:${SECRET}@two.example/ and more`,
        'said: https://one.example/,https://[REDACTED]@two.example/ and more',
    ],
    [
        `from https://ana:${SECRET}@one.example/v1?apikey=${SECRET} to https://bob:${SECRET}@two.example/ failed`,
        'from https://[REDACTED]@one.example/v1?[REDACTED] to https://[REDACTED]@two.example/ failed',
    ],
    // A key in the path in front of the query, and one with an equals sign in it.
    [
        `said: https://api.example/Auth/Keys/${SECRET}?apikey=x and more`,
        'said: https://api.example/Auth/Keys/[REDACTED]?[REDACTED] and more',
    ],
    [
        `said: https://tracker.example/${KEY}/announce?passkey=x and more`,
        'said: https://tracker.example/[REDACTED]/announce?[REDACTED] and more',
    ],
    [
        `said: https://api.example/Auth/Keys/${SECRET}=x and more`,
        'said: https://api.example/Auth/Keys/[REDACTED] and more',
    ],
    // The whole line an address.
    [
        `https://ana:${SECRET}@api.example/v1?apikey=${SECRET}`,
        'https://[REDACTED]@api.example/v1?[REDACTED]',
    ],
    // A key ending on the `=` of base64, and a value with a colon in it.
    [`said: api_key:${SECRET}= and more`, 'said: api_key:[REDACTED] and more'],
    [`said: token=${SECRET}:${SECRET} and more`, 'said: token=[REDACTED] and more'],
    // An equals sign in the path names the key after it; the colon of the scheme names nothing.
    [
        `said: https://api.example/token=${SECRET}/x and more`,
        'said: https://api.example/token=[REDACTED] and more',
    ],
])('no rule shows a credential another rule is there to withhold: %#', (line, shown) => {
    const once = withheld(line);
    expect(once).toBe(shown);
    expect(withheld(once)).toBe(once);
});

test('every address in a value loses its login', () => {
    expect(
        withoutCredentials(`https://ana:${SECRET}@one.example,https://bob:${SECRET}@two.example/x`),
    ).toBe('https://[REDACTED]@one.example,https://[REDACTED]@two.example/x');
    expect(
        withoutCredentials(`https://proxy.example/via/https://bob:${SECRET}@two.example/x`),
    ).toBe('https://proxy.example/via/https://[REDACTED]@two.example/x');
    expect(withoutCredentials('https://one.example/,https://two.example/x')).toBe(
        'https://one.example/,https://two.example/x',
    );
});
