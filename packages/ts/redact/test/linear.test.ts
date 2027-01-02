// A line is untrusted input, so no line may be read once for every place in it where a rule could
// start. Bytes are counted and not seconds, which a busy machine makes longer.
import { expect, test, vi } from 'vitest';

import { quick } from '../../tools/quick.ts';
import type * as scanning from '../src/scan.ts';

const looked = vi.hoisted(() => ({ bytes: 0 }));

vi.mock(import('../src/scan.ts'), async (original): Promise<typeof scanning> => {
    const scan = await original();
    const count = (from: number, to: number) => {
        looked.bytes += to - from + 1;
    };
    return {
        ...scan,
        run: (text, like, from, to) => {
            const end = scan.run(text, like, from, to);
            count(from, end);
            return end;
        },
        back: (text, like, to, from) => {
            const start = scan.back(text, like, to, from);
            count(start, to);
            return start;
        },
        window: (text, from) => {
            const window = scan.window(text, from);
            count(0, window.length);
            return window;
        },
        closing: (text, from, quote) => {
            const range = scan.closing(text, from, quote);
            count(from, range?.[1] ?? text.length);
            return range;
        },
        quoted: (text, from, around) => {
            const range = scan.quoted(text, from, around);
            count(from, range?.[1] ?? from);
            return range;
        },
        balanced: (text, from, level) => {
            const found = scan.balanced(text, from, level);
            count(from, found[0]);
            return found;
        },
    };
});

const { Redactor, shapes } = await import('../src/index.ts');
const { Compiled } = await import('../src/shape.ts');
const { parts } = await import('./rust.ts');
const { chunks, known, together, utf8 } = await import('./texts.ts');

function looks(read: () => unknown): number {
    looked.bytes = 0;
    read();
    return looked.bytes;
}

const repeated = (part: string, length: number) => part.repeat(Math.ceil(length / part.length));

test('twice the text is twice the work', () => {
    const keys = new Redactor({ shapes: [] });
    const pairs = ['']
        .concat(quick(parts(), []))
        .flatMap((first) => parts().map((second) => first + second));
    for (const part of pairs) {
        const work = (length: number) => looks(() => keys.text(repeated(part, length)));
        const [once, twice] = [work(300), work(600)];
        expect(once, part).toBeGreaterThan(0);
        expect(twice, part).toBeLessThan((once * 5) / 2 + 400);
        expect(twice, part).toBeLessThan(600 * 200);
    }
});

test('a key before an operator is not read up to the blank for each in the line', () => {
    const keys = new Redactor({ shapes: [] });
    for (const part of ['token:>', 'token:{']) {
        const work = (length: number) => looks(() => keys.text(repeated(part, length)));
        expect(work(4_200), part).toBeLessThan((work(2_100) * 5) / 2);
    }
});

test('a word that a flag may begin in again and again is looked along for all of them at once', () => {
    const keys = new Redactor({ shapes: [] });
    for (const part of ['=(-u', '-u=(', '--user=(', ']-u,']) {
        const work = (length: number) => looks(() => keys.text(repeated(part, length)));
        const once = work(2_400);
        // Each byte is looked at once at the least, or nothing was counted.
        expect(once, part).toBeGreaterThanOrEqual(2_400);
        expect(work(4_800), part).toBeLessThan((once * 5) / 2);
    }
});

test('a word with a marker after each of its keys is told once, by both readings of its line', () => {
    const keys = new Redactor({ shapes: [] });
    const work = (text: string) => looks(() => keys.text(text));
    const many = (length: number) => work(repeated('token=[REDACTED]x;', length));
    expect(many(600)).toBeLessThan((many(300) * 5) / 2);
    // Six looks at each byte, of which one tells the word: the second reading has that of the first.
    const one = (length: number) => work(`token=[REDACTED]${'a'.repeat(length)}`);
    expect(one(200) - one(100)).toBe(600);
});

test('a line with no escape is looked along once for each reading, and not read', () => {
    const plain = 'a plain line '.repeat(8);
    const work = (...values: string[]) => {
        const redactor = new Redactor({ shapes: [], keys: {}, known: known(...values) });
        return looks(() => redactor.text(plain));
    };
    expect(work('secret') - work()).toBe(3 * (plain.length + 1));
});

test('a line in many pieces is not read again for each', () => {
    const redactor = new Redactor({ known: known('one\ntwo') });
    const work = (length: number) => {
        const stream = redactor.stream();
        const pieces = chunks(utf8('a word '.repeat(length)), 1);
        return looks(() => [...pieces.map((piece) => stream.push(piece)), stream.finish()]);
    };
    expect(work(400)).toBeLessThan((work(200) * 5) / 2);
});

test('the lines of a body are read back once for each line', () => {
    const redactor = new Redactor();
    const work = (length: number) => {
        const stream = redactor.stream();
        const text = `${'QUJD'.repeat(16)}\n`.repeat(2) + 'a '.repeat(length);
        const pieces = chunks(utf8(text), 1);
        return looks(() => [...pieces.map((piece) => stream.push(piece)), stream.finish()]);
    };
    expect(work(4_000)).toBeLessThan((work(2_000) * 5) / 2);
});

test('a body of many lines is looked through once however it arrives', () => {
    // One line to each piece, and about as often as the whole text is: each line held is looked
    // through for an end and for the line above it once, and not again for each line that arrives
    // after it, which would be over a hundred lines for each one.
    const redactor = new Redactor();
    const text = `${'QUJD'.repeat(16)}\n`.repeat(10_000);
    const lines = text.split(/(?<=\n)/u).map(utf8);
    let whole = '';
    const once = looks(() => {
        whole = redactor.text(text);
    });
    let pieces: Uint8Array[] = [];
    const work = looks(() => {
        const stream = redactor.stream();
        pieces = [...lines.map((line) => stream.push(line)), stream.finish()];
    });
    expect(together(pieces)).toBe(whole);
    expect(work).toBeLessThan(12 * once);
});

test('a line too long to be read is forgotten as it arrives, and not searched again for each piece', async () => {
    const { Pattern } = await import('../src/pattern.ts');
    const searched = vi.spyOn(Pattern.prototype, 'search');
    const redactor = new Redactor({ known: known('one\ntwo') });
    const work = (length: number) => {
        searched.mockClear();
        const stream = redactor.stream({ longestLine: 100 });
        for (const piece of chunks(utf8('a word '.repeat(length)), 1)) {
            stream.push(piece);
        }
        stream.finish();
        return searched.mock.calls.reduce(
            (sum, [text, from]) => sum + text.length - (from ?? 0),
            0,
        );
    };
    expect(work(2000)).toBeLessThan((work(1000) * 5) / 2);
    searched.mockRestore();
});

test('no shape that ships looks much further than it removes', () => {
    const compiled = shapes.map((shape) => new Compiled(shape));
    for (const part of parts()) {
        const work = (length: number) => {
            let read = 0;
            const text = new Proxy(utf8(repeated(part, length)), {
                get: (bytes, name) => {
                    read++;
                    const held: unknown = Reflect.get(bytes, name, bytes);
                    return typeof held === 'function' ? (held.bind(bytes) as unknown) : held;
                },
            });
            compiled.forEach((shape) => Array.from(shape.found(text)));
            return read;
        };
        const once = work(120);
        expect(once, part).toBeGreaterThan(120);
        expect(work(240), part).toBeLessThan((once * 5) / 2 + 400);
    }
});

/**
 * Lines on which a backtracking engine takes time that grows with the square of their length:
 * each place where a match could start is tried to the end of the line. Here each is read a few
 * times at most, at any length.
 */
test('a line written to slow a backtracking engine down is read a few times', () => {
    const hostile: [string, string][] = [
        ['jwt', 'eyJ'],
        ['jwt', `eyJ${'a'.repeat(10)}.`],
        ['query', 'code='],
        ['query', 'sig=a'],
        ['aws', 'AKIA'],
        ['aws', 'A'],
        ['anthropic', 'sk-ant-ab01-'],
        ['openai', ' sk-proj-'],
        ['openai', ' sk-'],
        ['sendgrid', `SG.${'a'.repeat(20)}.`],
        ['cloudflare', 'cfoat_'],
        ['slack', 'xapp-1-'],
        ['digitalocean', 'dop_v1_'],
        ['huggingface', 'hf_'],
        ['pypi', 'pypi-AgEI'],
        ['iban', 'NL91 ABNA '],
        ['iban', ' NL91ABNA'],
        ['bsn', ' 1.'],
        ['bsn', '%201'],
    ];
    for (const [name, part] of hostile) {
        const chosen = shapes.filter((shape) => shape.name === name);
        const compiled = chosen.map((shape) => new Compiled(shape));
        const length = quick(20_000, 2_000);
        let read = 0;
        const text = new Proxy(utf8(repeated(part, length)), {
            get: (bytes, key) => {
                read++;
                const held: unknown = Reflect.get(bytes, key, bytes);
                return typeof held === 'function' ? (held.bind(bytes) as unknown) : held;
            },
        });
        compiled.forEach((shape) => Array.from(shape.found(text)));
        // Each place is looked at once at the least, or nothing was counted.
        expect(read / length, `${name} on ${part}`).toBeGreaterThanOrEqual(1);
        expect(read / length, `${name} on ${part}`).toBeLessThan(40);
    }
});

test('what nothing is found in is read again once in a stream', () => {
    // A stream's first reading writes what is read again, where a private key can be found, only as
    // far as a reading finds something or holds something. So a text with nothing in it is read again
    // once, and not as often as a text can be: a stream looks along it a few times more than a whole
    // text is read, and each reading again would be one time more.
    const redactor = new Redactor();
    const text = 'a plain line\n'.repeat(200);
    const whole = looks(() => redactor.text(text));
    const streamed = looks(() => {
        const stream = redactor.stream();
        for (const piece of chunks(utf8(text), 13)) {
            stream.push(piece);
        }
        stream.finish();
    });
    expect(streamed).toBeLessThan(6 * whole);
});

test('with known values alone, no line is read for a key or a shape', () => {
    // Each line, the empty one after the last break among them, is looked along once to its end for
    // each of the three escapes a known value may be written in, and for nothing else.
    const only = new Redactor({ shapes: [], keys: {}, known: known('abcd') });
    const text = 'a b: c = d\nx y\n';
    expect(looks(() => only.text(text))).toBe(3 * (text.length + 1));
});

test('an empty line is not read for a key', () => {
    const keys = new Redactor({ shapes: [] });
    const lines = (count: number) => looks(() => keys.text('\n'.repeat(count)));
    // What is after the last of them is looked at, however many there are.
    expect(lines(1000)).toBe(lines(1));
    expect(lines(1)).toBeGreaterThan(0);
    expect(lines(1)).toBeLessThan(5);
});
