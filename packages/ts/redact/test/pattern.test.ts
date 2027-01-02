import { utf8 } from '@nightworksio/lunarlight-shared';

import { expect, test } from 'vitest';

import { Pattern } from '../src/pattern.ts';
import { numbers } from './numbers.ts';

test('a pattern is found where a backtracking engine finds it', () => {
    const below = numbers(0x2545_f491);
    for (const source of [
        'a',
        'ab|a',
        'a|ab',
        '(a|ab)(c|bcd)?',
        'a*b',
        'a*?b',
        'a+?',
        '(?:ab)+c',
        'a{2}',
        'a{2,}b',
        'a{0,2}b',
        'a{1,2}?b?',
        'a??b',
        'a?b',
        'a?a?b',
        'b*',
        'x*c',
        '(a|)',
        '^a|b$',
        '^$',
        '(?:a|b(c))+',
        '[ab]c[^ab]',
        '(b*)a',
        'x(?:a|)c',
        '.b.',
        '(a+)(b+)',
        'c.*c',
        '(?:(a)b|ac)',
    ]) {
        const pattern = new Pattern(source);
        for (let turn = 0; turn < 60; turn++) {
            const text = Array.from({ length: below(9) }, () => 'abcx\n'.charAt(below(5))).join('');
            const from = below(text.length + 1);
            const native = new RegExp(source, 'dg');
            native.lastIndex = from;
            const expected = native.exec(text);
            const [start, end] = expected?.indices?.[0] ?? [];
            const found = pattern.search(utf8(text), from);
            expect([found?.start, found?.end, found?.group], `${source} in ${text}`).toEqual([
                start,
                end,
                expected?.indices?.[1],
            ]);
            expect(pattern.test(utf8(text))).toBe(new RegExp(source).test(text));
        }
    }
});

test('a pattern of the start of a text alone is not looked for along it', () => {
    const reads = (source: string): number => {
        let count = 0;
        const text = new Proxy(utf8('b'.repeat(1000)), {
            get: (bytes, key): unknown => {
                count += Number(key !== 'length');
                return Reflect.get(bytes, key, bytes);
            },
        });
        expect(new Pattern(source).search(text)).toBeUndefined();
        return count;
    };
    // Each byte, and the place after the last.
    expect(reads('a')).toBe(1001);
    // The first alone, by each step that could read it.
    expect(['^a', '^(?:a|cd)', '(?:^a|^c)'].map(reads)).toEqual([1, 2, 2]);
    expect(new Pattern('^b').search(utf8('bb'), 1)).toBeUndefined();
    expect(new Pattern('^b|$').search(utf8('ab'))).toMatchObject({ start: 2, end: 2 });
});

test('a class holds the same bytes as that of a backtracking engine', () => {
    const all = Array.from({ length: 128 }, (_, code) => String.fromCharCode(code));
    for (const source of [
        '[a-f]',
        '[^a-f]',
        '[-a]',
        '[a-]',
        '[a-c-]',
        '[a-a]',
        '[+0-9-]',
        String.raw`[\]\\"' \t]`,
        String.raw`[^\x00-\x20"'\\]`,
        String.raw`[\d_]`,
        String.raw`[\w.]`,
        String.raw`[\s\x7F]`,
        String.raw`\d`,
        String.raw`\w`,
        String.raw`\s`,
        String.raw`\n`,
        String.raw`\r`,
        String.raw`\t`,
        String.raw`\v`,
        String.raw`\f`,
        String.raw`\x5a`,
        String.raw`\.`,
        String.raw`\/`,
        String.raw`\-`,
        String.raw`\~`,
        ']',
        '}',
        '-',
        '[.]',
        '[a^]',
        '[$-&]',
        '.',
    ]) {
        const pattern = new Pattern(source);
        const native = new RegExp(`^(?:${source})$`);
        const found = all.filter((character) => pattern.test(utf8(character)));
        // JavaScript's dot leaves out a carriage return, and no line has one.
        const expected = all.filter(
            (character) => native.test(character) || (source === '.' && character === '\r'),
        );
        expect(found, source).toEqual(expected);
    }
});

test('a character of several bytes is all of them, and a byte is one', () => {
    const text = utf8('é');
    expect(new Pattern('é').search(text)).toMatchObject({ start: 0, end: 2 });
    expect(new Pattern('é{2}').test(text)).toBe(false);
    expect(new Pattern('(?:é){2}').search(utf8('xéé'))).toMatchObject({ start: 1, end: 5 });
    expect(new Pattern('é{2}').search(utf8('xéé'))).toMatchObject({ start: 1, end: 5 });
    expect(new Pattern(String.raw`\xC3`).search(text)).toMatchObject({ start: 0, end: 1 });
    expect(new Pattern('[^a]').search(text)).toMatchObject({ start: 0, end: 1 });
    expect(new Pattern('\u{1f600}').test(utf8('\u{1f600}'))).toBe(true);
});

test.each([
    ['(', 'unclosed group at 1'],
    ['(a|b', 'unclosed group at 4'],
    [')', 'unopened group at 0'],
    ['a)', 'unopened group at 1'],
    ['*a', 'nothing to repeat at 1'],
    ['a**', 'nothing to repeat at 3'],
    ['(+)', 'nothing to repeat at 2'],
    ['a|?', 'nothing to repeat at 3'],
    ['{1}', 'nothing to repeat at 1'],
    ['a{', 'nothing to repeat at 2'],
    ['^*', 'nothing to repeat at 2'],
    ['a$+', 'nothing to repeat at 3'],
    ['^{2}', 'nothing to repeat at 2'],
    ['a{2,1}', 'fewer than the least at 6'],
    ['[', 'a class that is'],
    ['[a', 'a class that is'],
    ['[]', 'a class that is'],
    ['[]a]', 'a class that is'],
    ['[a[b]]', 'a class that is'],
    ['[a&&b]', 'a class that is'],
    ['[a--b]', 'a range that goes nowhere'],
    ['[a-c--b]', 'a class that is'],
    ['[a~~b]', 'a class that is'],
    ['[b-a]', 'a range that goes nowhere'],
    [String.raw`[a-\d]`, 'a range that goes nowhere'],
    ['[é]', 'not ASCII'],
    [String.raw`\b`, 'an escape that is not known'],
    [String.raw`\1`, 'an escape that is not known'],
    [String.raw`\x1`, 'an escape that is not known'],
    [String.raw`\é`, 'an escape that is not known'],
    ['\\', 'an escape that is not known'],
    ['(?=a)', 'nothing to repeat'],
    ['(?i)a', 'nothing to repeat'],
    ['a{1799}{2}', 'nothing to repeat'],
    ['(?:a{900}){3}', 'too long'],
    ['(?:){1801}', 'too long'],
    ['(?:(?:){0,1799}){0,1799}', 'too long'],
    ['(?:a{0}){1800}', 'too long'],
    ['(?:|){900}', 'too long'],
    ['('.repeat(101) + ')'.repeat(101), 'too deep'],
    ['a{0,600}', 'too long'],
    ['a{900}', 'too long'],
    ['a'.repeat(1_800), 'too long'],
    ['|'.repeat(1_799), 'too long'],
    // A count too long for a double.
    [`a{0,${'9'.repeat(400)}}`, 'too long'],
    [`a{${'9'.repeat(400)},}`, 'too long'],
])('%s is refused', (source, reason) => {
    expect(() => new Pattern(source)).toThrow(SyntaxError);
    expect(() => new Pattern(source)).toThrow(reason);
});

test('a group may be as deep and a pattern as long as that', () => {
    expect(new Pattern('('.repeat(100) + 'a' + ')'.repeat(100)).test(utf8('a'))).toBe(true);
    expect(new Pattern('a{899}').test(utf8('a'))).toBe(false);
    expect(new Pattern('a{0,599}').test(utf8('a'))).toBe(true);
    expect(new Pattern('a'.repeat(1_798)).test(utf8('a'))).toBe(false);
    expect(new Pattern('|'.repeat(1_798)).test(utf8('a'))).toBe(true);
    expect(new Pattern('(a)'.repeat(101)).test(utf8('a'.repeat(101)))).toBe(true);
});

test.each([
    ['', 0],
    ['a', 1],
    ['é', 2],
    ['^$', 2],
    ['(a)', 4],
    ['(?:a)', 2],
    ['(?:a|b)', 4],
    ['(?:||)', 3],
    ['(?:a)(b)(c)', 8],
    ['a*', 2],
    ['a+', 4],
    ['a?', 3],
    ['a{3}', 6],
    ['a{3,}', 8],
    ['a{3,5}', 12],
    ['a{0}', 1],
    ['(?:ab){0}', 3],
    ['(?:ab){2,3}', 13],
    ['(a){2}', 10],
] as const)('%s makes %i steps', (source, steps) => {
    // The match and the choice at the top are two, and each `x` of the count after is two.
    const rest = 1_800 - 2 - steps;
    const filled = (more: number) => `${source}x{${Math.floor(more / 2)}}${'x'.repeat(more % 2)}`;
    expect(() => new Pattern(filled(rest))).not.toThrow();
    expect(() => new Pattern(filled(rest + 1))).toThrow('too long');
});

test('a match reaches from the start of a text, and one that starts later reaches nowhere', () => {
    const pattern = new Pattern('b+');
    expect([
        pattern.reach(utf8('bbc')),
        pattern.reach(utf8('abb')),
        pattern.reach(utf8('ccc')),
        new Pattern('b*').reach(utf8('')),
    ]).toEqual([2, 0, 0, 0]);
});

test('a match that is found is kept, however a search that starts later goes on', () => {
    // A backtracking engine answers the first start that matches, and then the first way from it.
    expect(new Pattern('ab*c|a').search(utf8('abbac'))).toMatchObject({ start: 0, end: 1 });
    expect(/ab*c|a/.exec('abbac')?.index).toBe(0);
});

test('`?` is once at most, as `{0,1}` is', () => {
    for (const source of ['ab?', 'ab{0,1}']) {
        expect(new Pattern(source).search(utf8('abbc')), source).toMatchObject({
            start: 0,
            end: 2,
        });
        expect(/ab?/.exec('abbc')?.[0]).toBe('ab');
    }
    expect(new Pattern('ab?c').search(utf8('abbc'))).toBeUndefined();
    expect(new Pattern('ab??').search(utf8('abbc'))).toMatchObject({ start: 0, end: 1 });
});

test('a count of what may be nothing ends, and each way is followed once at each byte', () => {
    expect(new Pattern('(?:a*)*b').search(utf8('aaac'))).toBeUndefined();
    expect(new Pattern('(?:a|)+b').search(utf8('aab'))).toMatchObject({ start: 0, end: 3 });
    expect(new Pattern('x(?:a?){0,30}a{30}y').search(utf8(`x${'a'.repeat(30)}y`))).toMatchObject({
        start: 0,
        end: 32,
    });
});

test('a search begins only where a match can, and asks no byte before it', () => {
    for (const source of ['ab', '(?:ab|ac)']) {
        const pattern = new Pattern(source);
        // The steps that read the first byte of a match: those the steps that read none lead to.
        const reached = new Set([pattern.first]);
        for (const step of reached) {
            if (step.is !== 'byte') {
                step.next.forEach((next) => reached.add(next));
            }
        }
        const reads = Array.from(reached).filter((step) => step.is === 'byte');
        let asked = 0;
        for (const step of reads) {
            const { like } = step;
            Object.assign(step, {
                like: (byte: number | undefined) => {
                    asked++;
                    return like(byte);
                },
            });
        }
        expect(pattern.search(utf8('xyzxyzab')), source).toMatchObject({ start: 6, end: 8 });
        // Each way that begins with an `a` asks of the `a` that begins the match, and of the `b`
        // after it, where another match could begin while none is found; of no byte before them.
        expect(asked, source).toBe(2 * reads.length);
    }
});
