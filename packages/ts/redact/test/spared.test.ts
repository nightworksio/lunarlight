// The references and the values handed.
import { expect, test } from 'vitest';

import { type Entry, listed } from '../src/keys.ts';
import type { Range } from '../src/scan.ts';
import { GLUED, Places, Spared, alone, isNamed, isReference, withScheme } from '../src/spared.ts';
import { Redactor } from '../src/index.ts';
import { rust } from './rust.ts';
import { joined, known, utf8 } from './texts.ts';

const secret: Entry[] = listed({ named: ['secret'] });
const reading = (handed: readonly string[] = []) => new Spared(secret, handed);
const handing = (...handed: readonly string[]) => new Spared(undefined, handed);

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
    ]) {
        expect(isReference(utf8(value)), value).toBe(false);
    }
});

test('a name is at most sixty-four bytes', () => {
    const words = (count: number) => Array.from({ length: count }, () => 'ABCDEFG').join('_');
    const longest = `${words(8)}A`;
    expect(longest).toHaveLength(64);
    expect(isReference(utf8(longest))).toBe(true);
    expect(isReference(utf8(`${words(8)}_A`))).toBe(false);
});

test('a value stands alone where nothing that goes on one is beside it', () => {
    expect(alone(utf8(' T '), [1, 2])).toBe(true);
    expect(alone(utf8('T'), [0, 1])).toBe(true);
    for (const sign of [...Array.from(GLUED), 'a', '0', 'Z']) {
        expect(alone(utf8(`${sign}T`), [1, 2]), sign).toBe(false);
        expect(alone(utf8(`T${sign}`), [0, 1]), sign).toBe(false);
    }
    // `=` ends the key before a value, and pads Base64 after one.
    expect(alone(utf8('token=T'), [6, 7])).toBe(true);
    expect(alone(utf8('T='), [0, 1])).toBe(false);
    for (const sign of '"\'<>()[]{},;&!?# \t\n') {
        expect(alone(utf8(`${sign}T${sign}`), [1, 2]), sign).toBe(true);
    }
});

test('a scheme before a value is left with it', () => {
    const at = (text: string, value: string) => {
        const start = text.lastIndexOf(value);
        return withScheme(utf8(text), [start, start + value.length]);
    };
    expect(at('Authorization: Bearer T', 'T')).toBe(15);
    expect(at('Bearer T', 'T')).toBe(0);
    expect(at('authorization: bEaReR \t T', 'T')).toBe(15);
    expect(at('Authorization: Basic T', 'T')).toBe(15);
    expect(at('Authorization: DPoP T', 'T')).toBe(15);
    expect(at('Authorization: Token T', 'T')).toBe(21);
    expect(at('Authorization: BearerT', 'T')).toBe(21);
    expect(at('x9Bearer T', 'T')).toBe(9);
    expect(at('x-Bearer T', 'T')).toBe(2);
    expect(at('T', 'T')).toBe(0);
    expect(at(' T', 'T')).toBe(1);
});

test('a range is held only within one place', () => {
    const places = new Places([
        [10, 20],
        [0, 5],
        [12, 30],
        [40, 41],
    ]);
    const held: Range[] = [
        [0, 5],
        [1, 4],
        [10, 20],
        [12, 30],
        [15, 29],
        [40, 41],
    ];
    for (const range of held) {
        expect(places.hold(range), String(range)).toBe(true);
    }
    const loose: Range[] = [
        [0, 6],
        [5, 6],
        [9, 12],
        [10, 30],
        [20, 31],
        [30, 31],
        [39, 41],
        [40, 42],
        [50, 51],
    ];
    for (const range of loose) {
        expect(places.hold(range), String(range)).toBe(false);
    }
    expect(new Places([]).hold([0, 1])).toBe(false);
    // One place may hold a range that a later one, within it, does not.
    expect(
        new Places([
            [0, 50],
            [10, 20],
        ]).hold([15, 40]),
    ).toBe(true);
});

test('a name is spared only under a key of the references', () => {
    expect(isNamed(secret, 'secret', utf8('SERVER_TOKEN'))).toBe(true);
    expect(isNamed(secret, 'SECRET', utf8('SERVER_TOKEN'))).toBe(true);
    expect(isNamed(secret, 'client_secret', utf8('SERVER_TOKEN'))).toBe(false);
    expect(isNamed(secret, 'secret', utf8('server_token'))).toBe(false);
    expect(isNamed(undefined, 'secret', utf8('SERVER_TOKEN'))).toBe(false);
});

test('a document keeps a name, a marker or a value handed', () => {
    const spared = reading(['t0ken']);
    expect(spared.spares('secret', 'SERVER_TOKEN')).toBe(true);
    expect(spared.spares('token', 't0ken')).toBe(true);
    expect(spared.spares('token', 't0kens')).toBe(false);
    expect(spared.spares('token', ' t0ken')).toBe(false);
    expect(spared.spares('authorization', 'Bearer [REDACTED:SERVER_TOKEN]')).toBe(true);
    expect(spared.spares('token', '[REDACTED:SERVER_TOKEN]')).toBe(true);
    expect(spared.spares('token', 'x [REDACTED:SERVER_TOKEN]')).toBe(false);
    expect(spared.spares('token', '[REDACTED:SERVER_TOKEN] x')).toBe(false);
    expect(spared.spares('token', '[REDACTED:server]')).toBe(false);
    expect(spared.spares('token', '')).toBe(false);
    const unread = handing('t0ken');
    expect(unread.spares('secret', 'SERVER_TOKEN')).toBe(false);
    expect(unread.spares('token', '[REDACTED:SERVER_TOKEN]')).toBe(false);
});

test('a marker names a secret where it stands alone with a name in it', () => {
    const found = (text: string) => reading().names(utf8(text));
    expect(found('Authorization: Bearer [REDACTED:A_B]')).toEqual([[15, 36]]);
    expect(found('x: [REDACTED:A] [REDACTED:B]')).toEqual([
        [3, 15],
        [16, 28],
    ]);
    for (const none of [
        'x: [REDACTED:A]b',
        'x: b[REDACTED:A]',
        'x: [REDACTED:a]',
        joined('x: [REDACTED:AKIA<>IOSFODNN7EXAMPLE]'),
        'x: [REDACTED]',
        'x: [REDACTED:]',
        'x: [REDACTED:A',
        'x: [REDACTXD:A]',
        'x: [redacted:A]',
        `[REDACTED:${'A'.repeat(65)}]`,
    ]) {
        expect(found(none), none).toEqual([]);
    }
    expect(handing().names(utf8('x: [REDACTED:A]'))).toEqual([]);
});

test('a marker is found where the Rust crate pattern finds one', () => {
    const pattern = new RegExp(rust['NAMED_MARKER'] as string, 'g');
    for (const text of [
        '[REDACTED:A] [REDACTED:B_2] [REDACTED:]',
        `[REDACTED:${'A_'.repeat(31)}AB] [REDACTED:${'A'.repeat(64)}]`,
        '[[REDACTED:[REDACTED:A]] [REDACTED:A]]',
        '[REDACTED:A_B][REDACTED:C]',
    ]) {
        const markers = Array.from(text.matchAll(pattern), (match): Range => {
            const start = match.index;
            return [start, start + match[0].length];
        }).filter(
            (range) =>
                alone(utf8(text), range) &&
                isReference(utf8(text.slice(range[0] + 10, range[1] - 1))),
        );
        expect(reading().names(utf8(text)), text).toEqual(markers);
    }
});

test('a value handed is found where it stands alone, overlapping others', () => {
    const spared = handing('abab', 'ba');
    expect(spared.hands).toBe(true);
    expect(spared.handedIn(utf8('abab'))).toEqual([[0, 4]]);
    expect(spared.handedIn(utf8('x ba ababab'))).toEqual([[2, 4]]);
    expect(spared.handedIn(utf8('Authorization: Bearer abab'))).toEqual([[15, 26]]);
    expect(handing().handedIn(utf8('abab'))).toEqual([]);
});

test('a blank value or one of several lines is not handed', () => {
    const spared = handing('', ' \t', 'a\nb', 'a\rb');
    expect(spared.hands).toBe(false);
    expect(spared.handedIn(utf8('a\nb'))).toEqual([]);
    expect(handing('', 'a\nb', 'c').handedIn(utf8('a\nb c'))).toEqual([[4, 5]]);
});

test('a redactor handing values keeps its rules and hands only these', () => {
    const redactor = new Redactor({ known: known('t0ken5ecret5') });
    const handed = redactor.handing(['t0ken5ecret5']);
    const text = 't0ken5ecret5, xt0ken5ecret5, t0ken5ecret5=';
    expect(handed.text(text)).toBe('t0ken5ecret5, x[REDACTED], [REDACTED]=');
    expect(redactor.text(text)).toBe('[REDACTED], x[REDACTED], [REDACTED]=');
    expect(handed.handing(['other']).text('t0ken5ecret5')).toBe('[REDACTED]');
    expect(handed.value({ token: 't0ken5ecret5', api_key: 'xt0ken5ecret5' })).toEqual({
        token: 't0ken5ecret5',
        api_key: '[REDACTED]',
    });
});

test('a private key goes whole whatever is handed', () => {
    const end = joined('-----END RSA PRIV<>ATE KEY-----');
    const key = `${joined('read:\n-----BEGIN RSA PRIV<>ATE KEY-----\nbm90IGEgcmVh<>bCBrZXkgYnV0<>IG1hZGUgdXA=\nQUI=\n')}${end}\nnext`;
    expect(new Redactor().handing([end]).text(key)).toBe('read:\n[REDACTED]\nnext');
});

test('a known value within a marker that names a secret goes', () => {
    const redactor = new Redactor({ references: {}, known: known('SWORDFISH') });
    expect(redactor.text('X-Api-Key: [REDACTED:SWORDFISH]')).not.toContain('SWORDFISH');
});

test('a name after a flag, in an element and in a setting is left', () => {
    const advice =
        'token = { secret = "SERVER_TOKEN" }\n<secret>S3_KEY</secret> --secret A_2 --verbose';
    expect(new Redactor().text(advice)).toBe(
        advice
            .replace('SERVER_TOKEN', '[REDACTED]')
            .replace('S3_KEY', '[REDACTED]')
            .replace('A_2', '[REDACTED]'),
    );
    const references = new Redactor({ references: { named: ['secret'] } });
    expect(references.text(advice)).toBe(advice);
    expect(references.value({ secret: 'SERVER_TOKEN', password: 'SERVER_TOKEN' })).toEqual({
        secret: 'SERVER_TOKEN',
        password: '[REDACTED]',
    });
});
