import { expect, test } from 'vitest';

import { quick } from '../../tools/quick.ts';
import {
    Withholder,
    excerpt,
    isSecret,
    login,
    plainName,
    withheld,
    withoutCredentials,
} from '../src/index.ts';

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
    // A token handed back to a page in the fragment.
    [
        `said: https://app.example/cb#state=1&access_token=${SECRET} and more`,
        'said: https://app.example/cb#[REDACTED] and more',
    ],
    [
        `said: https://app.example/cb#access_token=${SECRET} and more`,
        'said: https://app.example/cb#[REDACTED] and more',
    ],
    // Pairs with no question mark, the secret one not first.
    [`said: a=1&token=${SECRET} and more`, 'said: a=1&token=[REDACTED] and more'],
    [
        `said: a=1&token=${SECRET}&b=2&api_key:${SECRET} and more`,
        'said: a=1&token=[REDACTED]&b=2&api_key:[REDACTED] and more',
    ],
    [`said: theme=dark;session=${SECRET} and more`, 'said: theme=dark;session=[REDACTED] and more'],
    // A password with a `/`, `?` or `#` written into it unencoded.
    [
        `said: https://ana:p/${SECRET}@api.example/v1 and more`,
        'said: https://[REDACTED]@api.example/v1 and more',
    ],
    [
        `said: https://ana:p?${SECRET}@api.example/v1?apikey=x and more`,
        'said: https://[REDACTED]@api.example/v1?[REDACTED] and more',
    ],
    [
        `said: https://ana:p#${SECRET}@api.example/ and more`,
        'said: https://[REDACTED]@api.example/ and more',
    ],
    [
        `said: https://ana:p/${SECRET}@x@api.example/v1 and more`,
        'said: https://[REDACTED]@api.example/v1 and more',
    ],
])('no rule shows a credential another rule is there to withhold: %#', (line, shown) => {
    const once = withheld(line);
    expect(once).toBe(shown);
    expect(withheld(once)).toBe(once);
});

test('an excerpt is withheld before it is cut, and the cut again', () => {
    // A URL's password is known by the `@` after it, which a cut before it takes away.
    const said = `refused https://ana:${'x'.repeat(40)}@host.example`;
    const shown = 'refused https://[REDACTED]@host.example';
    for (let most = 0; most <= said.length; most += 1) {
        expect(excerpt(said, most), String(most)).toBe(shown.slice(0, most));
    }
    expect(excerpt('é€\u{1F600}b', 3)).toBe('é€\u{1F600}');
    expect(excerpt('\u{1F600}\u{1F600}', 1)).toBe('\u{1F600}');
    expect(excerpt('abc', Number.MAX_SAFE_INTEGER)).toBe('abc');
    expect(excerpt('Session: a b', 10)).toBe('Session: [REDACTED]');
    // Half a character is read as its UTF-8 reads it, and a count is a whole number, not negative.
    expect(excerpt('a\ud800b', 2)).toBe('a\ufffd');
    expect(excerpt('\udc00', 1)).toBe('\ufffd');
    for (const wrong of [-1, 1.5, Number.NaN, Number.POSITIVE_INFINITY]) {
        expect(() => excerpt('abc', wrong), String(wrong)).toThrow(RangeError);
    }
    expect(Withholder.of('(set, not shown)')?.excerpt(said, 100)).toBe(
        'refused https://(set, not shown)@host.example',
    );
});

test('a word that runs past what is read is withheld where the excerpt reaches it', () => {
    // A JWT is known by the `.` after its claims, which is past what is read.
    const token = `eyJhbGciOiJIUzI1NiJ9.eyJ${'x'.repeat(1100)}.c2lnbmF0dXJl`;
    expect(excerpt(`refused ${token}`, 256)).toBe('refused [REDACTED]');
    expect(excerpt(`refused ${token}`, 5)).toBe('refus');
    expect(excerpt('z'.repeat(2000), 300)).toBe('[REDACTED]');
    expect(Withholder.of('(set, not shown)')?.excerpt('z'.repeat(2000), 300)).toBe(
        '(set, not shown)',
    );
    // What is read ends in a space, or is all there is: its last word is whole.
    // A line with a credential in it is written again without the space at its end.
    const read = `refused https://ana:${'x'.repeat(986)}@host.example and `;
    expect(Array.from(read)).toHaveLength(1024);
    expect(excerpt(`${read}tail`, 256)).toBe('refused https://[REDACTED]@host.example and');
    expect(excerpt(`refused https://ana:${'x'.repeat(900)}@host.example tail`, 256)).toBe(
        'refused https://[REDACTED]@host.example tail',
    );
});

test("a passphrase under a credential's name in small letters is withheld whole", () => {
    expect(withheld('password: correct horse battery staple')).toBe('password: [REDACTED]');
    expect(withheld('passphrase=correct horse battery')).toBe('passphrase= [REDACTED]');
    expect(withheld('tokens: two words')).toBe('tokens: [REDACTED]');
    for (const line of [
        'Password: the account is locked until tomorrow',
        'Secret: the vault answered nothing',
        'session: the cookie had expired',
        'passwordless: the link was sent',
    ]) {
        expect(withheld(line), line).toBe(line);
    }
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

test.each([
    // A fragment that is a place on a page, and a `#` that is not in an address.
    'said: https://app.example/docs#top and more',
    'said: https://app.example/#/settings/profile and more',
    'said: issue #3=closed and more',
    // Pairs no name of which is secret, and an ampersand in prose.
    'said: a=1&b=2;c=3 and more',
    'said: salt&pepper; nothing else',
    // An `@` in a path, after a host, a host and its port, or an IPv6 address.
    'said: https://social.example/@ana and more',
    'said: http://localhost:3000/@vite/client and more',
    'said: http://[::1]:5173/@vite/client and more',
    // A colon in the authority and an `@` only in a later word or address.
    'said: https://h:x/a and b@c',
    'said: https://h:x/a,https://two.example/ and more',
    // A password of digits before its slash reads as a port, as `localhost:3000` must.
    'said: https://ana:12/34@api.example/ and more',
])('a shape that only resembles one of those is shown as it was written: %#', (line) => {
    expect(withheld(line)).toBe(line);
});

test('a login cut short by a character it should have encoded is found whole', () => {
    expect(login('https://ana:p/ss@api.example/v1')).toEqual([
        'https',
        'ana:p/ss',
        '@api.example/v1',
    ]);
    expect(login('https://ana:p/s@s@api.example/v1')).toEqual([
        'https',
        'ana:p/s@s',
        '@api.example/v1',
    ]);
    expect(login('https://ana:p/ss@h more@x')).toEqual(['https', 'ana:p/ss', '@h more@x']);
    for (const none of [
        'https://ana:p/x more@h',
        'https://ana:p/x,https://bob@h',
        'http://localhost:3000/@vite',
        'http://[::1]:5173/@vite',
        'https://ana:/x@h',
        'https://ana:p/x',
    ]) {
        expect(login(none)).toBeUndefined();
    }
    expect(withoutCredentials(`https://app.example/cb#state=1&access_token=${SECRET}`)).toBe(
        'https://app.example/cb#[REDACTED]',
    );
    expect(withoutCredentials('https://app.example/docs#top')).toBe('https://app.example/docs#top');
});

test('a long run of white space inside a value is read once', () => {
    const run = ' \u3000'.repeat(40_000);
    const line = `note: a${run}b${run}`;
    expect(withheld(line)).toBe(line);
});

test('a long word reads as a word, as a short one does, and keeps the sentence after it', () => {
    const line = `Token${'\u00e9a'.repeat(20_000)}: the request was refused by the indexer`;
    expect(withheld(line)).toBe(line);
    expect(withheld('Token: the request was refused by the indexer')).toBe(
        'Token: the request was refused by the indexer',
    );
});

test('a word of ten million letters is read without running out of stack', () => {
    const word = 'a'.repeat(quick(10_000_000, 100_000));
    expect(withheld(`${word}=x`)).toBe(`${word}=x`);
    expect(withheld(`Token${word}: the request was refused`)).toBe(
        `Token${word}: the request was refused`,
    );
});

test('a run of ten million letters and digits is one to a strict reading', () => {
    const run = 'a1'.repeat(quick(5_000_000, 50_000));
    expect(Withholder.of().strict().withheld(`at ${run} done`)).toBe('at [REDACTED] done');
});

const HEX = '0123456789abcdef'.repeat(2);

test.each([
    ['GET /list?token%3Dx failed', 'GET /list?[REDACTED] failed'],
    ['GET /list?page%3D2%26token%3Dx#top failed', 'GET /list?[REDACTED]#top failed'],
    [`GET /x?${HEX} failed`, 'GET /x?[REDACTED] failed'],
    [`GET /x?a/${HEX} failed`, 'GET /x?[REDACTED] failed'],
    [
        'see https://app.example/x?/reset-token/two',
        'see https://app.example/x?/reset-token/[REDACTED]',
    ],
    ['{"path":"/list?token%3Dx"}', '{"path":"/list?[REDACTED]"}'],
    [String.raw`{\"path\":\"/list?token%3Dx\"}`, String.raw`{\"path\":\"/list?[REDACTED]\"}`],
])(
    'the query of a path alone is withheld where it asks a key, as an address is shown: %s',
    (given, shown) => {
        expect(withheld(given)).toBe(shown);
    },
);

test.each([
    'was it /a?',
    'GET /list?page%3D2  failed',
    'GET /list?token%3D[REDACTED]  failed',
    '/list?/reset-token/two',
    `/list?!/a/${HEX}`,
    `/list?/a/${HEX}`,
    `{"path":"/x?page","id":"${HEX}"}`,
    'why?token%3Dx',
    `why?${HEX}`,
    String.raw`opener=/\u200C?\uDB40\uDC28(x`,
])('the query of a path alone is kept where it asks none: %s', (given) => {
    expect(withheld(given)).toBe(given);
});

test('a name is compared in lower case without what parts its words', () => {
    expect(plainName('To_KEN-of a\tB')).toBe('tokenofa\tb');
    expect(plainName('_- ')).toBe('');
    expect(isSecret('TO_KEN') && isSecret('api key')).toBe(true);
});

test('a login is read out of the authority alone, empty or not', () => {
    // An `@` that opens the authority closes an empty login, which is withheld as any other.
    expect(login('https://@host.example/x')).toEqual(['https', '', '@host.example/x']);
    expect(withoutCredentials('https://@host.example/x')).toBe('https://[REDACTED]@host.example/x');
    // An address whose path opens at once has an empty authority, and so no login.
    expect(login('file:///home/ana:pw@host.example')).toBeUndefined();
    expect(withoutCredentials('file:///home/ana:pw@host.example')).toBe(
        'file:///home/ana:pw@host.example',
    );
});

test('a path segment is a key where it holds letters and digits both, and in the path alone', () => {
    const letters = 'abcdefghijklmnopqrstuvwxyz';
    const digits = '0123456789'.repeat(3);
    for (const kept of [
        `https://host.example/${letters}`,
        `https://host.example/${digits}`,
        // What opens with no slash is a place on a page.
        'https://app.example/docs#tokens/given',
    ]) {
        expect(withoutCredentials(kept)).toBe(kept);
    }
    expect(withoutCredentials(`https://app.example/docs#/${KEY}`)).toBe(
        'https://app.example/docs#[REDACTED]',
    );
    expect(withoutCredentials(`https://host.example/${letters}${digits}`)).toBe(
        'https://host.example/[REDACTED]',
    );
});

test.each([
    ['#/tokens/given', '#/tokens/[REDACTED]'],
    ['#!/tokens/given/edit', '#!/tokens/[REDACTED]/edit'],
    ['#%2Ftokens%2Fgiven', '#%2Ftokens%2F[REDACTED]'],
    ['#/settings', '#/settings'],
    ['#!tokens/given', '#!tokens/given'],
])('a fragment that opens with a slash is read as a path: %s', (given, shown) => {
    expect(withoutCredentials(`https://app.example${given}`)).toBe(`https://app.example${shown}`);
});

test('a strict reading withholds more, and leaves its marker', () => {
    const plain = Withholder.of('withheld0123456789withheld');
    const strict = plain?.strict();
    expect([plain?.isStrict, strict?.isStrict]).toEqual([false, true]);
    expect(strict?.marker).toBe(plain?.marker);
    const line = 'at 4f3c2b1a4f3c2b1a4f3c done';
    const shown = 'at withheld0123456789withheld done';
    expect(plain?.withheld(line)).toBe(line);
    expect(strict?.withheld(line)).toBe(shown);
    expect(strict?.withheld(shown)).toBe(shown);
});

test('what the rules withhold, a strict reading withholds too', () => {
    const parts = [
        ...['monkey', 'deploy-token', 'token', 'x', 'commit', '', 'auth', '4f3c2b1a4f3c2b1a4f3c'],
        ...[
            '0123456789abcdef0123456789abcdef01234567',
            'a@0123456789abcdef0123456789abcdef01234567',
        ],
    ];
    const plain = Withholder.of();
    const strict = plain.strict();
    const pairs = parts.flatMap((one) => parts.map((two) => [one, two] as const));
    for (const joint of ['/', '%2F']) {
        for (const [one, two] of pairs) {
            for (const [three, four] of pairs) {
                const path = `/${one}/${two}${joint}${three}/${four}`;
                // A segment a strict reading withholds whole is one part, where its two are shown.
                const shown = plain.pathWithoutCredentials(path).split(/\/|%2F/);
                const more = strict.pathWithoutCredentials(path).split(/\/|%2F/);
                const missing = shown.length - more.length;
                const beside = shown.toSpliced(3, missing);
                expect(
                    more.every((part, at) => part === plain.marker || part === beside[at]),
                    path,
                ).toBe(true);
            }
        }
    }
});

test('a front of a project’s own marker is a value', () => {
    const hidden = Withholder.of('hidden');
    expect(hidden?.withheld('password: hid')).toBe('password: hidden');
    expect(hidden?.withheld('refused: api_key=h')).toBe('refused: api_key=hidden');
    expect(hidden?.withheld('password: hidden')).toBe('password: hidden');
    // White space around a marker is no part of what is read back.
    const spaced = Withholder.of(' not shown ');
    const line = 'refused: api_key: not shown twice';
    expect(spaced?.withheld('password: not shown')).toBe('password: not shown');
    expect(spaced?.withheld(line)).toBe(line);
});
