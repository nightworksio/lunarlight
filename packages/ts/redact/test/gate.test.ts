import { inspect } from 'node:util';

import { Secret } from '@nightworksio/lunarlight-secret';
import { expect, test, vi } from 'vitest';

import { Checked, Gate, Leak, MOST_LAYERS, Redactor } from '../src/index.ts';
import { Folded, Layers, Read, places, readings, sought } from '../src/layers.ts';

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
    const all = (text: string, shortest = 100) =>
        Array.from(readings(text, shortest), ([reading]) => reading);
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
    // What is read as a plain text is looked through for less than what bytes say.
    const both = new Read(1);
    both.keep('a', 1, true);
    expect([both.holds('a', 1, true), both.holds('a', 1)]).toEqual([true, false]);
    both.keep('a', 0);
    expect([both.holds('a', 1, true), both.holds('a', 0), both.holds('a', 1)]).toEqual([
        true,
        true,
        false,
    ]);
    both.keep('b', 1);
    expect([both.holds('b', 1, true), both.holds('b', 2, true)]).toEqual([true, false]);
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

test('a secret broken over lines is found', () => {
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
    // A run of each line is read from the same place of its own, as well as across the lines.
    const split = new Gate([new Secret('abcd')]);
    expect([split.finds('f6162\nf6364'), split.finds('6162\n6364')]).toEqual([true, true]);
});

test('twice the text is twice the work of a gate', () => {
    // What a gate reads is a stranger's. The bytes of each reading it makes are counted, whatever
    // the text is made of, and not seconds.
    const one = new Layers(['hunter2hunter2']);
    const made = vi.spyOn(Read.prototype, 'holds');
    const work = (text: string) => {
        made.mockClear();
        expect(one.finds(new TextEncoder().encode(text))).toBe(false);
        return made.mock.calls.reduce((sum, [reading]) => sum + reading.length, text.length);
    };
    const nested = (text: string) => btoa(text).replace(/.{1,38}/g, '  $&\n');
    for (const line of [
        ' an ordinary line of text\n',
        '  aHVudGVyMWh1bnRlcjFodW50ZXIxaHVudGVyMQ\n',
        '  6162636465666768\n',
        ' =41%41&#65;\\u0041+ab=\n',
        '=\n       ',
        '=       ',
    ]) {
        for (const written of [String, nested]) {
            const [once, twice] = [written(line.repeat(60)), written(line.repeat(120))];
            expect(work(twice), line).toBeLessThan((work(once) * 5) / 2);
        }
    }
    made.mockRestore();
});

test('a text of every encoding is read no more than so many times its length', () => {
    // Each way to read a text is one more for each reading of it, so a way too many is a cost for
    // whoever lets a stranger write the text. These are the costliest mixes of escapes and breaks
    // known, without UTF-16 and with it, at about 250 and 900 times their length.
    for (const [pieces, times, more, [least, most]] of [
        [
            '=41|%41|&#65;|\\u0041|+|=\n  |\n  |=\n|%4\n  1|\\|&|=|%| |aHVu|6162|\\u00\n 41|&amp;|\\n|%0A|=3D|%25|\\\\',
            340,
            642,
            [200, 270],
        ],
        [
            'a\0b\0c\0|%61%00|=61=00|\n|%4\n1|=\n|\\|=4\n1|\0|%00|&#0;|a|%25|=3D|+|\\u0000|aHVu',
            110,
            507,
            [800, 930],
        ],
    ] as const) {
        const signs = pieces.split('|');
        let [at, text] = [1, ''];
        for (let piece = 0; piece < 300; piece++) {
            at = (at * times + more) % 1009;
            text += signs[at % signs.length] ?? '';
        }
        const made = vi.spyOn(Read.prototype, 'holds');
        expect(new Layers(['hunter2hunter2']).finds(new TextEncoder().encode(text))).toBe(false);
        const bytes = made.mock.calls.reduce((sum, [reading]) => sum + reading.length, 0);
        made.mockRestore();
        // Less would say that the count misses some, and holds nothing.
        expect(bytes).toBeGreaterThan(text.length * least);
        expect(bytes).toBeLessThan(text.length * most);
    }
});

test('a gap with a break in it may be a fold, and any other is the secret’s own', () => {
    const holds = (text: string, secret: string) => new Folded(text).holds(sought(secret));
    for (const [text, secret] of [
        ['x pass  \n\t word', 'pass word'],
        ['pa\rss\n word y', 'pass word'],
        ['pass\nword', 'pass\tword'],
        ['a password b', 'pass\nword\n'],
        ['pass  word', '\npass \nword'],
        ['a\n pass \n', '  pass  '],
        ['a\t pass  b', ' pass '],
        // The first place its signs stand at is not the secret, and the next is.
        ['a b ab\n', 'ab'],
    ] as const) {
        expect(holds(text, secret), text).toBe(true);
    }
    for (const [text, secret] of [
        ['pass  word\n', 'pass word'],
        ['pa ss word\n', 'pass word'],
        ['pass wo\n', 'pass word'],
        ['a pass b\n', '  pass'],
        ['a pass b\n', 'pass  '],
        ['apass\n', ' pass'],
        ['passb\na', 'pass '],
    ] as const) {
        expect(holds(text, secret), text).toBe(false);
    }
});

/** What is between the signs of a text, which counts how often a gap is asked for. */
class Watched extends Folded {
    asked = 0;

    override get gaps(): readonly string[] {
        this.asked++;
        return new Proxy(super.gaps, {
            get: (gaps, name) => {
                this.asked += Number(/^\d+$/.test(String(name)));
                return Reflect.get(gaps, name) as unknown;
            },
        });
    }
}

test('a secret that repeats itself is looked for once at each sign', () => {
    // The signs of such a secret are at nearly every place of a text that repeats them, and a stranger
    // may write both. The gaps that are asked for are counted, and not seconds: as many more as the text
    // is longer, and no more for a longer secret, wherever it is that the two are not the same.
    for (const [name, secretOf, textOf] of [
        ['in the text', (n: number) => 'a'.repeat(n + 1), (n: number) => `${'a'.repeat(n)} `],
        [
            'in a text of blanks',
            (n: number) => 'a '.repeat(n).trim(),
            (n: number) => `${'a '.repeat(n - 1)} `,
        ],
        [
            'in the secret',
            (n: number) => `${'a '.repeat(n / 2)}a${'a '.repeat(n / 2)}a`,
            () => 'a ',
        ],
        ['at its start', (n: number) => ` ${'a'.repeat(n)}`, () => 'a'],
        ['at its end', (n: number) => `${'a'.repeat(n)} `, () => 'a'],
    ] as const) {
        const work = (long: number, signs: number) => {
            const secret = sought(secretOf(long));
            const text = new Watched(textOf(long).repeat(signs).slice(0, signs));
            expect(text.holds(secret), name).toBe(false);
            return text.asked;
        };
        const once = work(200, 4000);
        expect(once, name).toBeGreaterThan(1500);
        expect(work(200, 8000), name).toBeLessThan((once * 5) / 2);
        expect(work(400, 4000), name).toBeLessThan((once * 5) / 4);
    }
});

test('a text without the signs of the secret is not asked for its gaps', () => {
    const text = new Watched('an ordinary line of text');
    expect([text.holds(sought('password')), text.asked]).toEqual([false, 0]);
    expect([text.holds(sought('ordinary line')), text.asked > 0]).toEqual([true, true]);
});

test('each place of a secret is found, in every short text of two letters', () => {
    const texts = (longest: number): string[] =>
        longest === 0 ? [''] : texts(longest - 1).flatMap((text) => [text, `${text}a`, `${text}b`]);
    for (const secret of new Set(texts(5))) {
        for (const text of new Set(texts(8))) {
            const plain = Array.from(text, (_, at) => at).filter((at) =>
                text.startsWith(secret, at),
            );
            if (secret !== '') {
                expect([...places(text, secret)], `${secret} in ${text}`).toEqual(plain);
            }
        }
    }
});

test('a reading is looked through again only where it is read deeper', () => {
    // Two orders of the same escapes come to one text.
    const kept = vi.spyOn(Read.prototype, 'keep');
    const text = new TextEncoder().encode('%41&#65;\\u0041+=41');
    expect(new Layers(['hunter2hunter2']).finds(text)).toBe(false);
    const depths = new Map<string, number>();
    // The second pass begins anew.
    const first = kept.mock.calls.slice(0, kept.mock.calls.length / 2);
    for (const [reading, depth] of first) {
        expect(depth, reading).toBeGreaterThan(depths.get(reading) ?? -1);
        depths.set(reading, depth);
    }
    kept.mockRestore();
    expect(Math.max(...depths.values())).toBe(MOST_LAYERS - 1);
    expect(Math.min(...depths.values())).toBe(0);
});

test('a short secret is broken at its own blanks, or with each break read alike', () => {
    const found = (secret: string, text: string) =>
        new Layers([secret]).finds(new TextEncoder().encode(text));
    for (const [secret, text] of [
        ['to be', 'to \n\nbe'],
        ['to be', 'to\n  be'],
        ['日本 語日', 'a\n日本\n語日\nb'],
        ['theme', 'close the\n  menu'],
        ['to be', 'to%20\nbe'],
        ['to be', btoa('to\nb\ne')],
        ['to be', '1+1 to\n  be'],
        ['theme', '1+1 the\n  me'],
        // A reading that held nothing as a plain text is read again as what bytes say.
        ['to be', `to\nb\ne+ ${btoa('to\nb\ne ')}`],
        ['12345\n', 'a 12345 b'],
        ['to befo', 'to\nbefo'],
        ['日本 語日本語', '日本\n語日本語'],
    ] as const) {
        expect(found(secret, text), text).toBe(true);
    }
    for (const [secret, text] of [
        ['to be', 'to\nb\ne'],
        ['to be', 'to \n  b\n e'],
        ['日本 語日', '日本\n語\n日'],
        ['to be', '1+1 to\nb\ne'],
        ['to be', '%2B&amp;\\/ to\n b\n e'],
    ] as const) {
        expect(found(secret, text), text).toBe(false);
    }
});
