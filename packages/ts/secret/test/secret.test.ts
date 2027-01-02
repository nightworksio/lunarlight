import { format, inspect } from 'node:util';

import { expect, test } from 'vitest';

import { failures } from '../../tools/vectors.ts';
import { tables } from '../../tools/files.ts';
import {
    ACCOUNT_WORDS,
    CREDENTIAL_WORDS,
    REDACTED,
    REDACTED_PREFIX,
    STAND_IN,
    Secret,
    SecretText,
    type Secrets,
    WHOLE_WORDS,
    inspectedAs,
    redaction,
    same,
    withoutSecrets,
} from '../src/index.ts';
import {
    KEY_KINDED,
    KEY_LENGTH,
    KEY_PIECES,
    KEY_PREFIXES,
    either,
    isLongEnough,
    isMixed,
    keyPattern,
    literal,
} from '../src/key.ts';
import { SECRET_HEADERS } from '../src/login.ts';
import { COMMIT_WORDS, KEY_NAMES, SEGMENT_WORDS } from '../src/names.ts';
import { answer, places, templated } from './answer.ts';
import { cases } from './workerd.ts';

const VALUE = 'specimen-value-1234';

test('a secret shows its name and never its value', () => {
    const secret = Secret.named('API_TOKEN', VALUE);
    expect(secret.name).toBe('API_TOKEN');
    expect(secret.expose()).toBe(VALUE);
    expect([secret.redacted(), String(secret), JSON.stringify(secret)]).toEqual([
        '[REDACTED:API_TOKEN]',
        '[REDACTED:API_TOKEN]',
        '"[REDACTED:API_TOKEN]"',
    ]);
    expect(new Secret(VALUE, 'API_TOKEN').sameAs(secret)).toBe(true);
});

test('a secret with no name shows the marker alone', () => {
    const secret = Secret.of(VALUE);
    expect(secret.name).toBeUndefined();
    expect(secret.expose()).toBe(VALUE);
    expect(REDACTED).toBe('[REDACTED]');
    expect([secret.redacted(), String(secret), JSON.stringify(secret)]).toEqual([
        REDACTED,
        REDACTED,
        `"${REDACTED}"`,
    ]);
    expect(new Secret(VALUE).sameAs(secret)).toBe(true);
});

test('the marker is the Rust crate’s', () => {
    const rust = tables('secret');
    expect(rust['REDACTED']).toBe(REDACTED);
    expect(rust['REDACTED_PREFIX']).toBe(REDACTED_PREFIX);
    expect(Secret.named('A', VALUE).redacted()).toBe(`${String(rust['NAMED'])}A]`);
    expect(rust['STAND_IN']).toBe(STAND_IN);
});

test('a stand-in holds a value that is no credential and shows its name', () => {
    const standIn = Secret.standIn('FORGE_TOKEN');
    expect(standIn.sameAs(Secret.named('FORGE_TOKEN', STAND_IN))).toBe(true);
    expect([standIn.expose(), String(standIn)]).toEqual([STAND_IN, '[REDACTED:FORGE_TOKEN]']);
    expect(STAND_IN).toMatch(/^[A-Za-z0-9._~+/-]+$/u);
});

test('a redaction by a name is what a secret of that name shows, and opens as every one does', () => {
    expect(redaction('A')).toBe(Secret.named('A', VALUE).redacted());
    expect(redaction(undefined)).toBe(REDACTED);
    for (const shown of [redaction('A'), redaction(''), REDACTED]) {
        expect(shown.startsWith(REDACTED_PREFIX)).toBe(true);
    }
});

test('a secret expires at its instant and from then on, and one issued for no time never does', () => {
    const until = new Date('2026-12-14T13:00:00Z');
    const minted = Secret.named('TOKEN', VALUE).withExpires(until);
    expect(minted.expires).toEqual(until);
    expect(minted.expiredAt(new Date(until.getTime() - 1))).toBe(false);
    expect(minted.expiredAt(until)).toBe(true);
    expect(minted.expiredAt(new Date(until.getTime() + 1))).toBe(true);
    const unlimited = Secret.named('TOKEN', VALUE);
    expect(unlimited.expires).toBeUndefined();
    expect(unlimited.expiredAt(new Date(8.64e15))).toBe(false);
});

test('an expiry shows nothing more, keeps the name and the value, and is not changed from outside', () => {
    const until = new Date('2026-12-14T13:00:00Z');
    const minted = Secret.named('TOKEN', VALUE).withExpires(until);
    until.setTime(0);
    minted.expires?.setTime(0);
    expect(minted.expires).toEqual(new Date('2026-12-14T13:00:00Z'));
    expect([minted.name, minted.expose(), String(minted), JSON.stringify(minted)]).toEqual([
        'TOKEN',
        VALUE,
        '[REDACTED:TOKEN]',
        '"[REDACTED:TOKEN]"',
    ]);
    expect(Object.entries(minted)).toEqual([['name', 'TOKEN']]);
    expect(inspect(minted)).toBe('[REDACTED:TOKEN]');
});

test('secrets are the same by their expiry too', () => {
    const at = new Date('2026-12-14T13:00:00Z');
    const minted = Secret.named('TOKEN', VALUE).withExpires(at);
    expect(minted.sameAs(Secret.named('TOKEN', VALUE).withExpires(new Date(at)))).toBe(true);
    expect(minted.sameAs(Secret.named('TOKEN', VALUE))).toBe(false);
    expect(Secret.named('TOKEN', VALUE).sameAs(minted)).toBe(false);
    expect(
        minted.sameAs(Secret.named('TOKEN', VALUE).withExpires(new Date(at.getTime() + 1))),
    ).toBe(false);
});

test('an Invalid Date is no instant to expire at or to ask at', () => {
    const invalid = new Date(Number.NaN);
    const refused = new RangeError('an Invalid Date is no instant');
    expect(() => Secret.of(VALUE).withExpires(invalid)).toThrow(refused);
    expect(() => Secret.of(VALUE).expiredAt(invalid)).toThrow(refused);
});

test('the words a setting is withheld by, and what a login is read by, are the Rust crate’s', () => {
    const rust = tables('secret');
    expect([CREDENTIAL_WORDS, ACCOUNT_WORDS, WHOLE_WORDS, [...SECRET_HEADERS], KEY_LENGTH]).toEqual(
        [
            rust['CREDENTIAL_WORDS'],
            rust['ACCOUNT_WORDS'],
            rust['WHOLE_WORDS'],
            rust['SECRET_HEADERS'],
            rust['KEY_LENGTH'],
        ],
    );
});

test('the words that name a credential in a path are the Rust crate’s', () => {
    expect(SEGMENT_WORDS).toEqual(tables('secret')['SEGMENT_WORDS']);
    expect(KEY_PIECES).toEqual(tables('secret')['KEY_PIECES']);
    expect(
        Object.fromEntries(
            Object.entries(KEY_PREFIXES).map(([prefix, { joints, least }]) => [
                prefix,
                { joints, least },
            ]),
        ),
    ).toEqual(tables('secret')['KEY_PREFIXES']);
    expect(KEY_KINDED).toEqual(tables('secret')['KEY_KINDED']);
    expect(KEY_NAMES).toEqual(tables('secret')['KEY_NAMES']);
    expect(COMMIT_WORDS).toEqual(tables('secret')['COMMIT_WORDS']);
});

test('a text that is short, or of one kind of characters, is let go before it is read for a key', () => {
    expect([14, 15].map((length) => isLongEnough('a'.repeat(length)))).toEqual([false, true]);
    for (const [text, mixed] of [
        ['', false],
        ['docs-guide', false],
        ['DOCS', false],
        ['2026-12', false],
        ['Docs', true],
        ['docs2', true],
        ['DOCS2', true],
        ['Docs2', true],
    ] as const) {
        expect(isMixed(text), text).toBe(mixed);
    }
});

test('a value presented is the one held by every byte, and not repeated or cut short', () => {
    const bytes = (text: string) => new TextEncoder().encode(text);
    expect(same(bytes('hunter2'), bytes('hunter2'))).toBe(true);
    expect(same(bytes(''), bytes(''))).toBe(true);
    for (const [held, presented] of [
        ['xy', 'yx'],
        ['hunter2', 'hunter'],
        ['hunter', 'hunter2'],
        ['', 'h'],
        ['h', ''],
        // The held bytes are compared again from the first once they run out.
        ['ab', 'abab'],
        ['abab', 'ab'],
        ['a', 'aaaa'],
        ['', 'aaaa'],
        // An empty held value is read as one zero byte, which a zero presented is not.
        ['', '\0'],
        ['', '\0\0'],
    ] as const) {
        expect(same(bytes(held), bytes(presented))).toBe(false);
    }
});

test('a secret matches its value as UTF-8 whatever its name or expiry', () => {
    const token = Secret.named('TOKEN', 'hunter2é').withExpires(new Date(0));
    expect(token.matches(new TextEncoder().encode('hunter2é'))).toBe(true);
    for (const presented of ['hunter2', 'hunter2éé', 'Hunter2é', '']) {
        expect(token.matches(new TextEncoder().encode(presented))).toBe(false);
    }
    expect(Secret.of('').matches(new Uint8Array())).toBe(true);
});

test('secrets are the same by their name and their whole value', () => {
    const token = Secret.named('TOKEN', 'hunter2');
    expect(token.sameAs(Secret.named('TOKEN', 'hunter2'))).toBe(true);
    for (const other of [
        Secret.named('TOKEN', 'hunter3'),
        Secret.named('TOKEN', 'hunter'),
        Secret.named('TOKEN', 'hunter22'),
        Secret.named('TOKEN', 'hunter2\0'),
        Secret.named('OTHER', 'hunter2'),
        Secret.of('hunter2'),
    ]) {
        expect(token.sameAs(other)).toBe(false);
        expect(other.sameAs(token)).toBe(false);
    }
    expect(Secret.of('').sameAs(Secret.of(''))).toBe(true);
    expect(Secret.of('xy').sameAs(Secret.of('yx'))).toBe(false);
    expect(Secret.of('é').sameAs(Secret.of('é'))).toBe(false);
});

test('a text keeps its secrets apart from its plain pieces and redacts only those', () => {
    const secret = Secret.of(VALUE);
    const empty = SecretText.empty();
    const text = SecretText.of('redis://cache:').andSecret(secret).and('@cache');
    expect(empty.segments).toEqual([]);
    expect(text.segments).toEqual(['redis://cache:', secret, '@cache']);
    expect(Object.isFrozen(text.segments)).toBe(true);
    expect([text.redacted(), String(text), templated(text), JSON.stringify({ text })]).toEqual([
        'redis://cache:[REDACTED]@cache',
        'redis://cache:[REDACTED]@cache',
        '(redis://cache:[REDACTED]@cache)',
        '{"text":"redis://cache:[REDACTED]@cache"}',
    ]);
    expect(text.expose()).toBe(`redis://cache:${VALUE}@cache`);
    expect(SecretText.of(text)).toBe(text);
    expect(SecretText.of(secret).segments).toEqual([secret]);
    expect(SecretText.of('plain').segments).toEqual(['plain']);
    expect(new SecretText(['a', secret]).redacted()).toBe('a[REDACTED]');
    expect(SecretText.empty().expose()).toBe('');
    expect(
        SecretText.of('Bot ')
            .andSecret(Secret.named('A', 'x'))
            .andSecret(Secret.of('y'))
            .redacted(),
    ).toBe('Bot [REDACTED:A][REDACTED]');
});

test('a text writes what its caller asks for in place of each secret', () => {
    const [named, unnamed] = [Secret.named('A', VALUE), Secret.of('x')];
    const text = SecretText.of('Bot ').andSecret(named).and('!').andSecret(unnamed);
    expect(text.redactedWith(() => REDACTED)).toBe('Bot [REDACTED]![REDACTED]');
    expect(text.redactedWith(() => '')).toBe('Bot !');
    const asked: Secret[] = [];
    const written = text.redactedWith((secret) => {
        asked.push(secret);
        return secret.name ?? '?';
    });
    expect(written).toBe('Bot A!?');
    expect(asked).toHaveLength(2);
    expect([asked[0] === named, asked[1] === unnamed]).toEqual([true, true]);
    expect(SecretText.empty().redactedWith(() => 'x')).toBe('');
});

test('a text says whether it holds a secret, and which', () => {
    const empty = Secret.of('');
    const token = Secret.named('TOKEN', VALUE);
    expect(SecretText.empty().holdsSecret()).toBe(false);
    expect(SecretText.of('Bot ').and('!').holdsSecret()).toBe(false);
    expect(SecretText.of('Bot ').andSecret(token).holdsSecret()).toBe(true);
    expect(SecretText.of(empty).holdsSecret()).toBe(true);
    const text = SecretText.of(empty).and('/').andSecret(token);
    const secrets = text.secrets();
    expect([secrets.length, secrets[0] === empty, secrets[1] === token]).toEqual([2, true, true]);
    expect(SecretText.of('a').secrets()).toEqual([]);
});

test('a run of secrets is named by the longest, counted in bytes', () => {
    const [short, long] = [Secret.of('abc'), Secret.named('LONG', 'abcdef')];
    const said = 'abcdef and abc';
    expect(withoutSecrets(said, [short, long], () => REDACTED)).toBe('[REDACTED] and [REDACTED]');
    expect(withoutSecrets(said, [short, long], (secret) => secret.redacted())).toBe(
        '[REDACTED:LONG] and [REDACTED]',
    );
    // `é` is one unit of UTF-16 and two bytes, so `é1` names the run it shares with `1x` as it
    // does in Rust.
    const [accented, plain] = [Secret.named('ACCENTED', 'é1'), Secret.named('PLAIN', '1x')];
    const named = (secret: Secret): string => secret.redacted();
    expect(withoutSecrets('é1x!', [plain, accented], named)).toBe('[REDACTED:ACCENTED]!');
    const [one, other] = [Secret.named('ONE', 'ab'), Secret.named('OTHER', 'bc')];
    expect(withoutSecrets('abc', [one, other], named)).toBe('[REDACTED:ONE]');
    expect(withoutSecrets('abc', [other, one], named)).toBe('[REDACTED:OTHER]');
});

test('overlapping secrets are taken out as one run', () => {
    let asked = 0;
    const said = withoutSecrets('<abc>', [Secret.of('ab'), Secret.of('bc')], () => {
        asked += 1;
        return '#';
    });
    expect([said, asked]).toEqual(['<#>', 1]);
    expect(withoutSecrets('aaa', [Secret.of('aa')], () => '#')).toBe('#');
    const named = (secret: Secret): string => secret.redacted();
    const [first, middle, short] = [
        Secret.named('FIRST', 'abc'),
        Secret.named('MIDDLE', 'cde'),
        Secret.named('SHORT', 'ef'),
    ];
    expect(withoutSecrets('abcdefg', [short, middle, first], named)).toBe('[REDACTED:MIDDLE]g');
    const [held, long] = [Secret.named('HELD', 'cd'), Secret.named('LONG', 'abcdef')];
    expect(withoutSecrets('abcdef!', [held, long], named)).toBe('[REDACTED:LONG]!');
});

test('secrets that only touch are each taken out', () => {
    const [one, other] = [Secret.named('ONE', 'ab'), Secret.named('OTHER', 'cd')];
    expect(withoutSecrets('abcd', [one, other], (secret) => secret.redacted())).toBe(
        '[REDACTED:ONE][REDACTED:OTHER]',
    );
    expect(withoutSecrets('abab', [one], () => '#')).toBe('##');
});

test('a stand-in is never read again', () => {
    const [long, short] = [Secret.named('LONG', 'abcdef'), Secret.of('E')];
    expect(withoutSecrets('abcdef E', [long, short], (secret) => secret.redacted())).toBe(
        '[REDACTED:LONG] [REDACTED]',
    );
    expect(withoutSecrets('abx', [Secret.of('ab'), Secret.of('#x')], () => '#')).toBe('#x');
    // A code point outside the first plane is two units of UTF-16 and read as one.
    expect(withoutSecrets('😀ab😀', [Secret.of('ab')], () => '#')).toBe('😀#😀');
});

test('an empty secret is passed over, and what stands in is written as it is', () => {
    let asked = 0;
    const kept = withoutSecrets('abc', [Secret.of('')], () => {
        asked += 1;
        return '#';
    });
    expect([kept, asked]).toEqual(['abc', 0]);
    expect(withoutSecrets('abc', [], () => '#')).toBe('abc');
    expect(withoutSecrets('', [Secret.of(VALUE)], () => '#')).toBe('');
    expect(withoutSecrets('a b a', [Secret.of('a')], () => '$&$1')).toBe('$&$1 b $&$1');
    const text = SecretText.of('u:').andSecret(Secret.of(VALUE));
    expect(withoutSecrets(`${VALUE} ${VALUE}`, text.secrets(), () => '#')).toBe('# #');
});

test('adding to a text leaves the text it was made from', () => {
    const pieces = ['a'];
    const text = new SecretText(pieces);
    pieces.push(VALUE);
    text.and('plain');
    text.andSecret(Secret.of(VALUE));
    expect(text.segments).toEqual(['a']);
});

test('a text resolved as a promise is the text, and is not taken for a promise', async () => {
    const text = SecretText.of('Bot ').andSecret(Secret.of(VALUE));
    expect('then' in text).toBe(false);
    await expect(Promise.resolve(text)).resolves.toBe(text);
});

/** Every holder of a secret a program has, each showing the value nowhere. */
function holders(): unknown[] {
    const named = Secret.named('API_TOKEN', VALUE);
    const unnamed = Secret.of(VALUE);
    const text = SecretText.of('redis://cache:').andSecret(named).and('@cache');
    return [named, unnamed, text, { named, unnamed, text }, [named, text], new Map([[1, text]])];
}

test('no showing a program has shows the value', () => {
    for (const holder of holders()) {
        const shown = [
            JSON.stringify(holder),
            String(holder),
            inspect(holder),
            inspect(holder, { showHidden: true, depth: Infinity }),
            inspect(holder, { customInspect: false, depth: Infinity }),
            inspect(holder, {
                showHidden: true,
                customInspect: false,
                depth: Infinity,
                getters: true,
            }),
            format('%s %o %O %j', holder, holder, holder, holder),
            format(holder),
            JSON.stringify(structuredClone(holder)),
            inspect(structuredClone(holder), { showHidden: true, depth: Infinity }),
            JSON.stringify(holder instanceof Map ? [...holder] : Object.entries(holder as object)),
            JSON.stringify(Object.getOwnPropertyNames(holder)),
            JSON.stringify({ ...(holder as object) }),
        ];
        for (const one of shown) {
            expect(one).not.toContain(VALUE);
        }
        expect(shown.join('')).toContain('REDACTED');
    }
});

test('a secret is inspected as its redaction, and as its name where the class is passed over', () => {
    const named = Secret.named('A', VALUE);
    const text = SecretText.of('x').andSecret(named);
    expect([inspect(named), inspect(text), inspect({ named })]).toEqual([
        '[REDACTED:A]',
        'x[REDACTED:A]',
        '{ named: [REDACTED:A] }',
    ]);
    expect(inspect(named, { customInspect: false })).toBe("Secret { name: 'A' }");
    expect(Object.keys(named)).toEqual(['name']);
});

test('a template literal shows the redaction', () => {
    const named = Secret.named('A', VALUE);
    expect(templated(named)).toBe('([REDACTED:A])');
    expect(templated(SecretText.of(named))).toBe('([REDACTED:A])');
    expect(templated(Secret.of(VALUE))).toBe(`(${REDACTED})`);
});

test('what workerd is asked, this package answers', async () => {
    expect(await failures(cases(), answer, places)).toEqual([]);
});

test('a type of any package is inspected as its name and the view it gives of itself', () => {
    class Held {
        readonly #value = VALUE;
        readonly kind = 'held';

        toJSON(): { readonly kind: string; readonly value: string } {
            return { kind: this.kind, value: Secret.of(this.#value).redacted() };
        }
    }
    inspectedAs(Held, 'Held', (held) => held.toJSON());
    const shown = inspect(new Held(), { depth: 4 });
    expect(shown).toBe(`Held { kind: 'held', value: '${REDACTED}' }`);
    expect(inspect({ inner: new Held() })).toContain('Held {');
    expect(shown).not.toContain(VALUE);
});

test('a port of secrets is asked by name and answers the secret of the name', async () => {
    const secrets: Secrets = {
        get: (name) => Promise.resolve(Secret.named(name, 'hunter2')),
    };
    const token = await secrets.get('TOKEN');
    expect(token.name).toBe('TOKEN');
    expect(String(token)).toBe('[REDACTED:TOKEN]');
});

test('each vendor’s keys are written in the pattern of the Rust crate', () => {
    const vendors = [...new Set(Object.values(KEY_PREFIXES).map(({ vendor }) => vendor))];
    expect(Object.fromEntries(vendors.map((vendor) => [vendor, keyPattern(vendor)]))).toEqual(
        tables('secret')['KEY_PATTERNS'],
    );
    expect(keyPattern('nobody')).toBeUndefined();
    const prefixes = Object.keys(KEY_PREFIXES);
    expect(prefixes).toEqual([...prefixes].sort((one, other) => (one < other ? -1 : 1)));
});

test('prefixes are read as one pattern whatever they open with', () => {
    expect(either([])).toEqual(['', false]);
    expect(either(['a.b'])).toEqual([String.raw`a\.b`, false]);
    expect(either(['ab', 'ac'])).toEqual(['a(?:b|c)', false]);
    expect(either(['a', 'ab'])).toEqual(['a(?:|b)', false]);
    expect(either(['ab', 'b', 'c'])).toEqual(['ab|b|c', true]);
    expect(either(['ab', 'b'])).toEqual(['ab|b', true]);
    expect(literal(String.raw`\.+*?()|[]{}^$a-_`)).toBe(
        String.raw`\\\.\+\*\?\(\)\|\[\]\{\}\^\$a-_`,
    );
});
