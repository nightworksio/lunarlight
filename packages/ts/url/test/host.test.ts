// A host as the crate's `Host::parse` and `Host::parse_opaque` read one: a domain lowered and its
// escapes read, a name that ends in a number read as an IPv4 address in any form a browser takes,
// an IPv6 address in every form and written in one, and an opaque host kept as written.
import { expect, test } from 'vitest';

import { endsInANumber, number } from '../src/host.ts';
import { KINDS, UrlError, parseHost, parseOpaqueHost } from '../src/index.ts';

/** The host `input` writes, as the URL writes it, or why it is none. */
function written(input: string, opaque = false): string {
    try {
        return (opaque ? parseOpaqueHost(input) : parseHost(input)).text;
    } catch (error) {
        expect(error).toBeInstanceOf(UrlError);
        return `(${(error as UrlError).kind})`;
    }
}

test("a refusal's kinds are the crate's", () => {
    expect(KINDS).toEqual([
        'no_base',
        'host_missing',
        'empty_host',
        'forbidden_code_point',
        'ipv4',
        'ipv6',
        'domain',
        'port',
        'too_long',
    ]);
    for (const kind of KINDS.filter((each) => each !== 'domain')) {
        const error = new UrlError(kind);
        expect([error.name, error.kind, error.said.id]).toEqual([
            'UrlError',
            kind,
            `url.kind.${kind}`,
        ]);
        expect(Object.hasOwn(error, 'cause'), kind).toBe(false);
    }
});

test('a domain is lowered and its escapes read', () => {
    expect(parseHost('EXAMPLE.com')).toEqual({ kind: 'domain', text: 'example.com' });
    expect(written('ex%41mple')).toBe('example');
    expect(written('B\u00fccher')).toBe('xn--bcher-kva');
    expect(written('B%C3%BCcher')).toBe('xn--bcher-kva');
    expect(written('xn--bcher-kva')).toBe('xn--bcher-kva');
    // An ASCII name is never refused for what UTS #46 would say of it.
    expect(written('xn--a')).toBe('xn--a');
    expect(written('a..b.')).toBe('a..b.');
    // A byte order mark is read as the character it is, which the mapping takes out.
    expect(written('%EF%BB%BFa')).toBe('a');
    // A byte that is no UTF-8 is read as U+FFFD, which no label holds.
    expect(written('%FF')).toBe('(domain)');
    expect(written('')).toBe('(empty_host)');
    expect(written('%C2%AD')).toBe('(empty_host)');
    for (const forbidden of ['a b', 'a%25b', 'a%00b', 'a\u007f', 'a%1Fb', 'a%23', 'a^', 'a|b']) {
        expect(written(forbidden), forbidden).toBe('(forbidden_code_point)');
    }
    // A character UTS #46 maps to one no domain holds is refused as that one.
    expect(written('a\uff03b')).toBe('(forbidden_code_point)');
    expect(written('\ufffd')).toBe('(domain)');
});

test('a name that ends in a number is an IPv4 address', () => {
    for (const [input, address] of [
        ['127.0.0.1', '127.0.0.1'],
        ['127.1', '127.0.0.1'],
        ['0x7f.1', '127.0.0.1'],
        ['0X7F.0.0.01', '127.0.0.1'],
        ['2130706433', '127.0.0.1'],
        ['017700000001', '127.0.0.1'],
        ['0x', '0.0.0.0'],
        ['0', '0.0.0.0'],
        ['1.2.3.4.', '1.2.3.4'],
        ['255.255.255.255', '255.255.255.255'],
        ['4294967295', '255.255.255.255'],
        ['1.16777215', '1.255.255.255'],
        ['1.2.65535', '1.2.255.255'],
        ['0xAbCdEf01', '171.205.239.1'],
        ['077.0', '63.0.0.0'],
    ]) {
        expect(parseHost(String(input)), input).toEqual({ kind: 'ipv4', text: address });
    }
    for (const refused of [
        '1.2.3.4.5',
        '256.0.0.1',
        '1.2.3.256',
        '1.2.65536',
        '1.16777216',
        '4294967296',
        '1..2',
        '0x1g.1',
        '09',
        '08.1',
        '99999999999999999999999',
        'a.0x',
        '1.2.3.4.5.',
    ]) {
        expect(written(refused), refused).toBe('(ipv4)');
    }
    // A second empty label is no root's, so the name is a domain.
    expect(written('1.2.3.4..')).toBe('1.2.3.4..');
    expect(written('1.a')).toBe('1.a');
    expect(written('a1')).toBe('a1');
    expect([endsInANumber(''), endsInANumber('.'), endsInANumber('a.')]).toEqual([
        false,
        false,
        false,
    ]);
    expect([endsInANumber('a.1.'), endsInANumber('a.0x9'), endsInANumber('1.a')]).toEqual([
        true,
        true,
        false,
    ]);
    expect([
        number(''),
        number('0'),
        number('08'),
        number('0x'),
        number('0Xf'),
        number('10'),
    ]).toEqual([undefined, 0, undefined, 0, 15, 10]);
    expect([number('07'), number('9'), number('a'), number('0xg'), number('1\u0661')]).toEqual([
        7,
        9,
        undefined,
        undefined,
        undefined,
    ]);
});

test('an IPv6 address is read in every form and written in one', () => {
    for (const [input, address] of [
        ['[::]', '[::]'],
        ['[::1]', '[::1]'],
        ['[1::]', '[1::]'],
        ['[0:0:0:0:0:0:0:1]', '[::1]'],
        ['[1:0:0:2:0:0:0:3]', '[1:0:0:2::3]'],
        ['[1:0:0:2:0:0:3:4]', '[1::2:0:0:3:4]'],
        ['[1:2:3:4:5:6:7:8]', '[1:2:3:4:5:6:7:8]'],
        ['[1:0:3:4:5:6:7:8]', '[1:0:3:4:5:6:7:8]'],
        ['[1:2:3:4:5:6:7:0]', '[1:2:3:4:5:6:7:0]'],
        ['[1:2:3:4:5:6:0:0]', '[1:2:3:4:5:6::]'],
        ['[ABCD::EF]', '[abcd::ef]'],
        ['[::ffff:192.0.2.1]', '[::ffff:c000:201]'],
        ['[::127.0.0.1]', '[::7f00:1]'],
        ['[1:2:3:4:5:6:1.2.3.4]', '[1:2:3:4:5:6:102:304]'],
        ['[0001:2::]', '[1:2::]'],
        ['[::1.2.3.255]', '[::102:3ff]'],
        ['[1::2:3]', '[1::2:3]'],
        ['[fFfF::]', '[ffff::]'],
    ]) {
        expect(parseHost(String(input)), input).toEqual({ kind: 'ipv6', text: address });
        expect(written(String(input), true), input).toBe(address);
    }
    for (const refused of [
        '[',
        '[]',
        '[:]',
        '[:1]',
        '[1:]',
        '[1:::]',
        '[1::2::3]',
        '[1:2:3:4:5:6:7:8:9]',
        '[1:2:3:4:5:6:7]',
        '[12345::]',
        // Four digits are a group's most, even where a fifth adds nothing.
        '[00001::]',
        '[g::]',
        '[::1.2.3]',
        '[::1.2.3.4.5]',
        '[::01.2.3.4]',
        '[::256.0.0.1]',
        '[::1.2.3.256]',
        '[::1.2:3.4]',
        '[1:2:3:4:5:6:7:1.2.3.4]',
        '[::.1.2.3]',
        '[::1.2..3]',
        '[::1.2.3.4x]',
        '[::1:2:3:4:5:6:7:8]',
        '[::1',
        '[::\u0661.2.3.4]',
    ]) {
        expect(written(refused), refused).toBe('(ipv6)');
    }
});

test('an opaque host is kept as written', () => {
    expect(parseOpaqueHost('EX%41')).toEqual({ kind: 'opaque', text: 'EX%41' });
    expect(parseOpaqueHost('\u00e9')).toEqual({ kind: 'opaque', text: '%C3%A9' });
    expect(parseOpaqueHost('a%')).toEqual({ kind: 'opaque', text: 'a%' });
    expect(parseOpaqueHost('a\u007fb')).toEqual({ kind: 'opaque', text: 'a%7Fb' });
    expect(parseOpaqueHost('')).toEqual({ kind: 'empty', text: '' });
    for (const refused of ['a b', 'a<b', 'a^', 'a|b', 'a@b', 'a/b', 'a\\b', 'a\u0000b', 'a\tb']) {
        expect(written(refused, true), refused).toBe('(forbidden_code_point)');
    }
});
