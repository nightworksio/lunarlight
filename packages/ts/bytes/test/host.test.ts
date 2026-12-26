// A host name as DNS writes it in ASCII, held to the grammar the Rust crate `lunarlight-idna`
// holds one to in its `host` module, with the rules a caller adds. The vectors of
// `vectors/idna/host/`, which the `idna` package answers through `hostNameFault`, hold the two to
// the same names, faults and bytes; these hold the helpers beside them, such as `isNumberLabel`.
import { expect, test } from 'vitest';

import {
    hostNameFault,
    hostNameSays,
    isHostName,
    isNumberLabel,
    MOST_HOST_BYTES,
    MOST_HOST_LABEL_BYTES,
} from '../src/index.ts';

/** The fault `text` is refused for, read as a resolver reads a name, its root's dot taken. */
function refused(text: string): readonly [string, number] | undefined {
    return hostNameFault(text, { rooted: true });
}

test('a name of letters, digits and hyphens is one', () => {
    for (const text of [
        'localhost',
        'api.example',
        'API.Example',
        'a-1.b2',
        'xn--bcher-kva.example',
        '1.example',
        'a.1b',
        'api.0xg',
    ]) {
        expect(hostNameFault(text), text).toBeUndefined();
        expect(refused(text), text).toBeUndefined();
        expect(isHostName(text), text).toBe(true);
    }
});

test('what is not a name is refused with its kind and place', () => {
    for (const [text, fault, at] of [
        ['', 'empty', 0],
        ['.', 'empty', 0],
        ['.lead', 'empty_label', 0],
        ['a..b', 'empty_label', 2],
        ['trail..', 'empty_label', 6],
        ['-a', 'hyphen', 0],
        ['a-', 'hyphen', 1],
        ['ok.-a.b', 'hyphen', 3],
        ['ok.a-.b', 'hyphen', 4],
        ['-', 'hyphen', 0],
        ['*', 'character', 0],
        ['a.*.b', 'character', 2],
        ['**.a', 'character', 0],
        ['1.2.3.4:80', 'character', 7],
        ['door:80', 'character', 4],
        ['[::1]', 'character', 0],
        ['a_b.example', 'character', 1],
        ['bücher.example', 'character', 1],
        ['a b', 'character', 1],
        ['a\u0000b', 'character', 1],
        ['1.2.3.4', 'numeric', 6],
        ['10.1', 'numeric', 3],
        ['10.1.', 'numeric', 3],
        ['123', 'numeric', 0],
        ['api.0x7f', 'numeric', 4],
        ['api.0X7F', 'numeric', 4],
        ['api.0x', 'numeric', 4],
    ] as const) {
        expect(refused(text), JSON.stringify(text)).toEqual([fault, at]);
    }
});

test('the first fault from the left is named', () => {
    expect(refused('-a.b_c')).toEqual(['hyphen', 0]);
    expect(refused('a_.b-')).toEqual(['character', 1]);
    expect(refused('a-.b_')).toEqual(['hyphen', 1]);
    expect(refused('a..1')).toEqual(['empty_label', 2]);
    expect(refused('a.b_.1')).toEqual(['character', 3]);
});

test('a label is at most 63 bytes', () => {
    const longest = 'a'.repeat(MOST_HOST_LABEL_BYTES);
    expect(hostNameFault(longest)).toBeUndefined();
    const longer = `${longest}a`;
    expect(refused(longer)).toEqual(['label_too_long', 63]);
    expect(refused(`x.${longer}`)).toEqual(['label_too_long', 65]);
    expect(refused(`${longest}_`)).toEqual(['label_too_long', 63]);
    expect(refused(`${longest}-`)).toEqual(['label_too_long', 63]);
});

test('a name is at most 253 bytes without its root', () => {
    const label = 'a'.repeat(MOST_HOST_LABEL_BYTES);
    // Labels of 63, 63, 63 and 61 bytes and three dots make 253.
    const longest = `${label}.${label}.${label}.${'a'.repeat(61)}`;
    expect(longest).toHaveLength(MOST_HOST_BYTES);
    expect(hostNameFault(longest)).toBeUndefined();
    expect(hostNameFault(`${longest}.`, { rooted: true })).toBeUndefined();
    expect(refused(`${longest}a`)).toEqual(['too_long', 253]);
    expect(refused(`${longest}a.`)).toEqual(['too_long', 253]);
    expect(refused('_'.repeat(300))).toEqual(['too_long', 253]);
    expect(hostNameFault(`${longest}.`)).toEqual(['too_long', 253]);
    // A length is in bytes: a character beyond ASCII is two of them.
    expect(refused('é'.repeat(127))).toEqual(['too_long', 253]);
});

test('the root’s dot is taken where the rules take it, and only one', () => {
    expect(hostNameFault('api.example.', { rooted: true })).toBeUndefined();
    expect(hostNameFault('api.example.')).toEqual(['empty_label', 12]);
    expect(hostNameFault('api.example.', { rooted: false })).toEqual(['empty_label', 12]);
    expect(isHostName('api.example.')).toBe(false);
    expect(refused('api.example..')).toEqual(['empty_label', 12]);
    expect(hostNameFault('.')).toEqual(['empty_label', 0]);
});

test('a wildcard is the first label of a longer name where the rules take it', () => {
    for (const text of ['*.example', '*.a.b', '*.xn--bcher-kva.example']) {
        expect(hostNameFault(text, { wildcard: true }), text).toBeUndefined();
        expect(hostNameFault(text), text).toEqual(['character', 0]);
        expect(hostNameFault(text, { wildcard: false }), text).toEqual(['character', 0]);
    }
    for (const [text, fault, at] of [
        ['*', 'character', 0],
        ['*.', 'empty_label', 2],
        ['a.*', 'character', 2],
        ['a.*.b', 'character', 2],
        ['**.a', 'character', 0],
        ['*a.b', 'character', 0],
        ['*.*.b', 'character', 2],
        ['*.10', 'numeric', 2],
        ['*.-a', 'hyphen', 2],
    ] as const) {
        expect(hostNameFault(text, { wildcard: true }), text).toEqual([fault, at]);
    }
    expect(hostNameFault('*.example.', { rooted: true, wildcard: true })).toBeUndefined();
    expect(hostNameFault('*.', { rooted: true, wildcard: true })).toEqual(['character', 0]);
    const label = 'a'.repeat(MOST_HOST_LABEL_BYTES);
    const longest = `*.${label}.${label}.${label}.${'a'.repeat(59)}`;
    expect(longest).toHaveLength(MOST_HOST_BYTES);
    expect(hostNameFault(longest, { wildcard: true })).toBeUndefined();
    expect(hostNameFault(`${longest}a`, { wildcard: true })).toEqual(['too_long', 253]);
});

test('a number is digits, or 0x and hexadecimal digits', () => {
    for (const label of ['', '0', '123', '0x', '0X', '0x7f', '0XAbC']) {
        expect(isNumberLabel(label), label).toBe(true);
    }
    for (const label of ['a', '1a', '0xg', 'x7f', '00x1', '1-2', '0x7f ', ' 1']) {
        expect(isNumberLabel(label), label).toBe(false);
    }
});

test('each fault is said in a sentence of its own, of the host name', () => {
    expect(
        (
            [
                'empty',
                'too_long',
                'empty_label',
                'label_too_long',
                'character',
                'hyphen',
                'numeric',
            ] as const
        ).map(hostNameSays),
    ).toEqual([
        'the host name is empty',
        'the host name is longer than a name is',
        'the host name has an empty label',
        'the host name has a label longer than a label is',
        'the host name holds a character other than a letter, digit, hyphen or dot',
        'the host name has a label that begins or ends with a hyphen',
        'the host name ends in a number, which is read as an address',
    ]);
});
