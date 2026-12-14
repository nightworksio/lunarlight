import { Secret } from '@nightworksio/lunarlight-secret';
import { expect, test } from 'vitest';

import { SPELLINGS, spelled, spellings } from '../src/index.ts';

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
});

test('each spelling carries the name of the secret', () => {
    expect(spellings(new Secret('a b', 'TOKEN')).map((one) => one.redacted())).toEqual([
        '[REDACTED:TOKEN]',
        '[REDACTED:TOKEN]',
        '[REDACTED:TOKEN]',
        '[REDACTED:TOKEN]',
    ]);
});
