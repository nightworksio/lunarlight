import { inspect } from 'node:util';

import { Secret } from '@nightworksio/lunarlight-secret';
import { expect, test } from 'vitest';

import { Checked, Gate, Leak, MOST_LAYERS, Redactor } from '../src/index.ts';
import { Layers, Read, readings, unbroken } from '../src/layers.ts';

const SECRET = 'hunter2hunter2';
const gate = new Gate([new Secret(SECRET, 'PASSWORD'), new Secret(' \t')]);

test('a text is checked as it is and as bytes', () => {
    expect(gate.finds(`a ${SECRET} b`)).toBe(true);
    expect(gate.finds(new TextEncoder().encode(`a ${SECRET} b`))).toBe(true);
    expect(gate.finds('an ordinary line')).toBe(false);
    expect(new Gate([]).finds(SECRET)).toBe(false);
});

test('a checked text is the text, and only a gate makes one', () => {
    const checked = gate.check('an ordinary line');
    expect(checked.text).toBe('an ordinary line');
    expect(String(checked)).toBe('an ordinary line');
    expect(JSON.stringify({ checked })).toBe('{"checked":"an ordinary line"}');
    const forged = Checked as unknown as new (passed: symbol, text: string) => Checked;
    expect(() => new forged(Symbol('checked'), 'anything')).toThrow(
        new TypeError('only a gate makes a checked text'),
    );
});

test('a leak says neither which secret nor where, and a gate shows none', () => {
    let thrown: unknown;
    try {
        gate.check(`a ${SECRET} b`);
    } catch (error) {
        thrown = error;
    }
    expect(thrown).toBeInstanceOf(Leak);
    const leak = thrown as Leak;
    expect([leak.kind, leak.name, leak.message]).toEqual([
        'leak',
        'Leak',
        'the text holds a known secret',
    ]);
    expect(inspect(leak, { showHidden: true })).not.toContain(SECRET);
    expect(inspect(gate, { showHidden: true, depth: 9 })).not.toContain(SECRET);
    expect(JSON.stringify(gate)).not.toContain(SECRET);
    const layers = new Layers([SECRET, 'another']);
    expect([JSON.stringify(layers), inspect(layers)]).toEqual([
        '{"secrets":2}',
        'Layers { secrets: 2 }',
    ]);
});

test('the layers of no secret read no byte of a text', () => {
    // There is nothing to find, so nothing is decoded: a host that holds no secret still checks each
    // line it writes, and each would be read in every layer for nothing.
    const read: number[] = [];
    class Watched extends Uint8Array {
        override [Symbol.iterator](): ArrayIterator<number> {
            read.push(this.length);
            return super[Symbol.iterator]();
        }
    }
    const text = new TextEncoder().encode(`a ${SECRET} b`);
    expect(new Layers([]).finds(Watched.from(text))).toBe(false);
    expect(read).toEqual([]);
    expect(new Layers([SECRET]).finds(Watched.from(text))).toBe(true);
    expect(read).toEqual([text.length]);
});

test('what a redactor writes is checked', () => {
    const known = new Redactor({ known: [{ value: SECRET }] });
    expect(gate.redacted(known, `a ${SECRET} b`).text).toBe('a [REDACTED] b');
    expect(() => gate.redacted(new Redactor(), `a ${SECRET} b`)).toThrow(Leak);
});

test('each escape and each encoding of bytes is read', () => {
    const encoded = (text: string) => btoa(text);
    for (const text of [
        `"${SECRET.replace('h', '\\u0068')}"`,
        `%68${SECRET.slice(1)}`,
        `&#104;${SECRET.slice(1)}`,
        `&#x68;${SECRET.slice(1)}`,
        `&#+104;${SECRET.slice(1)}`,
        `&amp;${SECRET}`,
        encoded(SECRET),
        `/${encoded(`x${SECRET}`)}`,
        // A run that starts before the secret's own does is read from each of its first four
        // characters, and one of them is where the secret begins a byte: each run here is read
        // at all four, a character short where one alone is left over.
        ...['/path/', '/pat/', '/pa/', '/p/'].map(
            (before) => `${before}${encoded(SECRET).replaceAll('=', '')}`,
        ),
        Array.from(new TextEncoder().encode(SECRET), (byte) => byte.toString(16)).join(''),
        `0${Array.from(new TextEncoder().encode(SECRET), (byte) => byte.toString(16)).join('')}`,
    ]) {
        expect(gate.finds(text), text).toBe(true);
    }
});

test('what reads as no escape is the text as it is', () => {
    const one = new Gate([new Secret('a\\b')]);
    for (const text of ['a\\b', 'x\\', 'a\\ud800b', 'a\\uzzzzb']) {
        expect(one.finds(text), text).toBe(text.includes('a\\b'));
    }
    for (const [secret, text] of [
        ['&#xD800;x', '&#xD800;x'],
        ['&#x110000;x', '&#x110000;x'],
        ['&zz;x', '&zz;x'],
        ['&#zz;x', '&#zz;x'],
        ['&#x;x', '&#x;x'],
        ['%zzx', '%zzx'],
        ['%2', '%2'],
        ['&nothing at all', '&nothing at all'],
    ] as const) {
        expect(new Gate([new Secret(secret)]).finds(text), text).toBe(true);
    }
    expect(new Gate([new Secret('\u0000x')]).finds('&#x;x')).toBe(true);
});

test('a reading is another text than the one read, and never empty', () => {
    const all = (text: string, shortest = 100) => [...readings(text, shortest)];
    expect(all('xyz')).toEqual([]);
    expect(all('a=b%zz&no;\n')).toEqual([]);
    expect(all('a\\/b')).toEqual(['a/b']);
    expect(all('a&amp;b\\/c')).toEqual(['a&amp;b/c', 'a&b\\/c']);
    // Four places of Base64 and two of hexadecimal, for a run long enough.
    expect(all('61626364', 8)).toHaveLength(6);
    expect(all('61626364', 9)).toEqual([]);
});

test(`a text is read ${MOST_LAYERS} layers deep and no deeper`, () => {
    let text = SECRET;
    for (let layer = 0; layer < MOST_LAYERS; layer++) {
        text = btoa(text);
    }
    expect(gate.finds(text)).toBe(true);
    expect(gate.finds(btoa(text))).toBe(false);
});

test('a long text is read whole', () => {
    const long = 'x'.repeat(100_000);
    expect(gate.finds(`${long}${SECRET}`)).toBe(true);
});

test('a reading that held nothing is read again only deeper, and is kept where there is room', () => {
    const read = new Read(1);
    expect(read.holds('a', 0)).toBe(false);
    read.keep('a', 1);
    expect([0, 1, 2].map((depth) => read.holds('a', depth))).toEqual([true, true, false]);
    read.keep('a', 2);
    expect([read.holds('a', 2), read.holds('b', 0)]).toEqual([true, false]);
    // One byte is kept, and then the rest of the room and no more.
    read.keep('b'.repeat(Read.MOST), 1);
    expect(read.holds('b'.repeat(Read.MOST), 1)).toBe(false);
    read.keep('b'.repeat(Read.MOST - 1), 1);
    expect(read.holds('b'.repeat(Read.MOST - 1), 1)).toBe(true);
    read.keep('c', 1);
    expect(read.holds('c', 1)).toBe(false);
});

test('a secret in UTF-16 is found in either order and from either byte', () => {
    for (const secret of [SECRET, '日本hunter2']) {
        const one = new Gate([new Secret(secret)]);
        for (const order of [0, 1]) {
            const written = Array.from(secret, (sign) => sign.charCodeAt(0)).flatMap((unit) => {
                const bytes = [unit % 0x1_00, Math.floor(unit / 0x1_00)];
                return order === 0 ? bytes : bytes.toReversed();
            });
            for (const before of [[], [0x78], [0x78, 0x79]]) {
                const text = Uint8Array.from([...before, ...written, 0x7a]);
                expect(one.finds(text), String(text)).toBe(true);
                expect(one.finds(btoa(String.fromCharCode(...text))), String(text)).toBe(true);
            }
        }
    }
    // Two characters of Latin in a row are in any bytes, and say nothing.
    const short = new Gate([new Secret('ab')]);
    expect(['a\0b\0', 'a\0b\0c\0', '\0a\0b\0c'].map((text) => short.finds(text))).toEqual([
        false,
        true,
        true,
    ]);
    expect([...readings('a\0b\0cd\0e\0', 100)]).toEqual([]);
});

test('a secret broken over lines is found, and a text of one line is joined to nothing', () => {
    const one = new Gate([new Secret('hunter2 hunter3')]);
    for (const text of [
        'hunter2 hun\nter3',
        'hunter2 \r\nhunter3',
        '  hunter2 hunt  \r\n \t er3\t',
        'hun=\r\nter2=20hunter3',
        'hun= \t\nter2=20hunter3',
        'hun=\rter2=20hunter3',
    ]) {
        expect(one.finds(text), text).toBe(true);
    }
    expect(one.finds('hunter2 hun ter3')).toBe(false);
    expect(one.finds('hun= ter2=20hunter3')).toBe(false);
    expect(unbroken('of one line ')).toEqual([]);
    expect(unbroken(' a \n \n\tb')).toEqual([' a  \tb', 'ab']);
    // A run of each line is read from the same place of its own, as well as across the lines.
    const split = new Gate([new Secret('abcd')]);
    expect([split.finds('f6162\nf6364'), split.finds('6162\n6364')]).toEqual([true, true]);
});
