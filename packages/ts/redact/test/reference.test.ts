// The names of secrets.
import { expect, test } from 'vitest';

import { reference } from '../src/index.ts';
import { utf8 } from './texts.ts';

const { MOST_BYTES, isReference } = reference;

test('a name is words of capitals or of digits joined by underscores', () => {
    for (const name of [
        'A',
        'TOKEN',
        'SERVER_TOKEN',
        'S3_KEY',
        'DISCORD_2_WEBHOOK',
        'OAUTH2',
        'ABCDEFGHIJKLMNO',
        'ABCDEFGHIJKLMN5',
        'V_1234567890',
        'ZONE_Z9',
    ]) {
        expect(isReference(utf8(name)), name).toBe(true);
    }
    for (const value of [
        '',
        'token',
        'Token',
        'SERVER_token',
        '2FA_KEY',
        '2_KEY',
        '_TOKEN',
        'TOKEN_',
        'SERVER__TOKEN',
        'SERVER-TOKEN',
        'SERVER.TOKEN',
        'S3K',
        'JBSWY3DPEHPK3PXP',
        'ABCDEFGHIJKLMNOP',
        'ABCDEFGHIJKLMNO5',
        'A_1234567890123456',
        'SERVER TOKEN',
        'S3/',
        'S3:',
        'S[',
    ]) {
        expect(isReference(utf8(value)), value).toBe(false);
    }
});

test('a name is at most sixty-four bytes', () => {
    const words = (count: number) => Array.from({ length: count }, () => 'ABCDEFG').join('_');
    const longest = `${words(8)}A`;
    expect(longest).toHaveLength(MOST_BYTES);
    expect(isReference(utf8(longest))).toBe(true);
    expect(isReference(utf8(`${words(8)}_A`))).toBe(false);
});

test('a name is read as text or as its UTF-8', () => {
    expect(isReference('SERVER_TOKEN')).toBe(true);
    expect(isReference(utf8('SERVER_TOKEN'))).toBe(true);
    expect(isReference('SERVER_token')).toBe(false);
    expect(isReference('\u00c9T\u00c9')).toBe(false);
});
