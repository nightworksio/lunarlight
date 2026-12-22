import { Secret } from '@nightworksio/lunarlight-secret';
import { expect, test } from 'vitest';

import { SPELLINGS, spelled, spellings, spellingsInEitherCase } from '../src/index.ts';

test('every spelling has a name, in the order they are answered in', () => {
    expect(SPELLINGS.map((spelling) => spelled('a b~*', spelling))).toEqual([
        'a b~*',
        'a%20b~%2A',
        'a+b%7E*',
        'a%20b%7E*',
        'a b~*',
        'YSBifio=',
        'YSBifio',
        'YSBifio=',
        'YSBifio',
    ]);
    expect(spelled('\u001f\b\f"\u{1F600}/\n\r\t\\', 'json')).toBe(
        '\\u001f\\b\\f\\"\u{1F600}/\\n\\r\\t\\\\',
    );
    expect(spelled('\u{FFFF}\u{FFFF}>', 'base64url')).toBe('77-_77-_Pg==');
    expect(spelled('\u{FFFF}\u{FFFF}>', 'base64url_unpadded')).toBe('77-_77-_Pg');
    expect(spelled('\u{FFFF}\u{FFFF}>', 'base64')).toBe('77+/77+/Pg==');
    expect(spelled('\u{FFFF}\u{FFFF}>', 'base64_unpadded')).toBe('77+/77+/Pg');
});

test('each spelling carries the name of the secret', () => {
    expect(spellings(new Secret('a b', 'TOKEN')).map((one) => one.redacted())).toEqual([
        '[REDACTED:TOKEN]',
        '[REDACTED:TOKEN]',
        '[REDACTED:TOKEN]',
        '[REDACTED:TOKEN]',
    ]);
});

test('each spelling is bound to the hosts the secret is bound to', () => {
    const bound = new Secret('a b', 'TOKEN').onlyTo(['api.example']);
    const spelt = [...spellings(bound), ...spellingsInEitherCase(bound)];
    expect(spelt.length).toBeGreaterThan(4);
    for (const one of spelt) {
        expect(one.bound?.hosts().map(String)).toEqual(['api.example']);
    }
    expect(spellings(new Secret('a b', 'TOKEN')).map((one) => one.bound)).toEqual(
        Array.from({ length: 4 }, () => undefined),
    );
});
