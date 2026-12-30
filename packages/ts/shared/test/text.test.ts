// `trimmed` and `trimmedEnd`, which every package takes a run of some characters off a text with,
// the trims of white space as Rust's `str` has them, `cut`, a text's length in bytes of UTF-8, and
// its code points.
import { expect, test } from 'vitest';

import { runsOf, source } from '../../tools/files.ts';
import {
    byteLength,
    classOf,
    cut,
    isWhite,
    isWhole,
    points,
    stepIndex,
    trimmed,
    trimmedAscii,
    trimmedEnd,
    trimmedWhite,
    trimmedWhiteEnd,
    trimmedWhiteStart,
} from '../src/index.ts';

test('trimmedEnd takes off the characters named from the end alone, in time that grows with the text', () => {
    expect(trimmedEnd('a..', '.')).toBe('a');
    expect(trimmedEnd('...', '.')).toBe('');
    expect(trimmedEnd('a.b', '.')).toBe('a.b');
    expect(trimmedEnd('', '.')).toBe('');
    // Any of the characters named, in any order, and none that is not.
    expect(trimmedEnd('a\r\n\n\r', '\r\n')).toBe('a');
    expect(trimmedEnd('a\r\n.', '\r\n')).toBe('a\r\n.');
    expect(trimmedEnd('a..', '')).toBe('a..');
    const long = `${'.'.repeat(200_000)}x`;
    const started = performance.now();
    expect(trimmedEnd(long, '.')).toBe(long);
    expect(performance.now() - started).toBeLessThan(1_000);
});

test('trimmed takes off the characters named from both ends, in time that grows with the text', () => {
    expect(trimmed(' \t a b\t ', ' \t')).toBe('a b');
    expect(trimmed('//a/b//', '/')).toBe('a/b');
    expect(trimmed('  ', ' ')).toBe('');
    expect(trimmed('', ' ')).toBe('');
    expect(trimmed(' a ', '')).toBe(' a ');
    expect(trimmed('.a.', ' ')).toBe('.a.');
    const long = `${'.'.repeat(200_000)}x${'.'.repeat(200_000)}`;
    const started = performance.now();
    expect(trimmed(long, '.')).toBe('x');
    expect(trimmed(`x${long}`, ' ')).toBe(`x${long}`);
    expect(performance.now() - started).toBeLessThan(1_000);
});

test('trimmedAscii takes off ASCII white space at both ends and keeps a vertical tab and spaces past ASCII', () => {
    expect(trimmedAscii(' \t\n\f\ra b\r\n')).toBe('a b');
    expect(trimmedAscii('\va\v')).toBe('\va\v');
    expect(trimmedAscii('\u00a0a\u3000')).toBe('\u00a0a\u3000');
    expect(trimmedAscii('   ')).toBe('');
    expect(trimmedAscii('')).toBe('');
});

test("white space is Unicode's, as Rust's `char::is_whitespace` says", () => {
    const white = Array.from('\t\n\v\f\r \u0085\u00a0\u1680\u2028\u2029\u202f\u205f\u3000');
    for (let point = 0x2000; point <= 0x200a; point += 1) {
        white.push(String.fromCodePoint(point));
    }
    for (let point = 0; point < 0x10000; point += 1) {
        const character = String.fromCharCode(point);
        expect(isWhite(character), point.toString(16)).toBe(white.includes(character));
    }
    expect(isWhite('\ufeff')).toBe(false);
    expect(isWhite('')).toBe(false);
});

test("white space is the table's of the crate that holds Unicode's", () => {
    const runs = runsOf(source('crates/lunarlight-unicode/data/white-space.txt'));
    expect(runs).toHaveLength(10);
    for (let point = 0; point < 0x10000; point += 1) {
        const held = runs.some(([first, last]) => first <= point && point <= last);
        expect(isWhite(String.fromCharCode(point)), point.toString(16)).toBe(held);
    }
    // No white space stands beyond the first plane, where a character is two code units.
    expect(Number(runs.at(-1)?.[1])).toBeLessThan(0x10000);
});

test('a class made of a table holds each run and one code point alone', () => {
    expect(classOf('marks unicode 17.0.0\nmark 300-36f 9bc\n')).toBe(
        String.raw`\u{300}-\u{36f}\u{9bc}`,
    );
    expect(classOf('numeric unicode 17.0.0\nN 30-39\n')).toBe(String.raw`\u{30}-\u{39}`);
    expect(classOf('white-space unicode 17.0.0\nWhite_Space 20\nmore 41\n')).toBe(
        String.raw`\u{20}`,
    );
    // The second line is the set, whatever its name is, and the first is never read.
    expect(classOf('61-62 63\nx 41 43-44 1f600\n')).toBe(String.raw`\u{41}\u{43}-\u{44}\u{1f600}`);
});

test('a pattern of a class takes each end of every run of a table of the crate and nothing beside one', () => {
    for (const name of ['alphabetic', 'lowercase', 'numeric', 'white-space', 'marks']) {
        const table = source(`crates/lunarlight-unicode/data/${name}.txt`);
        const runs = runsOf(table);
        const pattern = new RegExp(`^[${classOf(table)}]$`, 'u');
        const held = (code: number): boolean =>
            runs.some(([first, last]) => first <= code && code <= last);
        for (const [first, last] of runs) {
            for (const code of [first - 1, first, last, last + 1]) {
                const character = String.fromCodePoint(code);
                expect(pattern.test(character), `${name} ${code.toString(16)}`).toBe(held(code));
            }
        }
        // A character of two code units is one, and one of the class twice is not.
        expect(pattern.test('')).toBe(false);
        const [first] = runs.at(-1) ?? [0, 0];
        expect(pattern.test(String.fromCodePoint(first).repeat(2))).toBe(false);
    }
});

test('the white space at either end is taken off a character at a time', () => {
    const around = '\u0085\t a \u3000b\v\u2028';
    expect(trimmedWhite(around)).toBe('a \u3000b');
    expect(trimmedWhiteEnd(around)).toBe('\u0085\t a \u3000b');
    expect(trimmedWhiteStart(around)).toBe('a \u3000b\v\u2028');
    expect(trimmedWhite('\ufeffa\ufeff')).toBe('\ufeffa\ufeff');
    for (const empty of ['', ' \u3000\n']) {
        expect([trimmedWhite(empty), trimmedWhiteEnd(empty), trimmedWhiteStart(empty)]).toEqual([
            '',
            '',
            '',
        ]);
    }
    // A run that does not end the text, which a pattern anchored at the end reads again from each
    // of its characters.
    const long = `${' '.repeat(200_000)}x`;
    const started = performance.now();
    expect([trimmedWhite(long), trimmedWhiteEnd(long), trimmedWhiteStart(long)]).toEqual([
        'x',
        long,
        'x',
    ]);
    expect(performance.now() - started).toBeLessThan(1_000);
});

test('a length is in bytes of UTF-8, half a character as the three of U+FFFD', () => {
    const at = (point: number): string => String.fromCodePoint(point);
    expect(['', 'a', 'é', '€', at(0x1f600)].map(byteLength)).toEqual([0, 1, 2, 3, 4]);
    expect(byteLength(at(0x7f) + at(0x80) + at(0x7ff) + at(0x800) + at(0xffff))).toBe(
        1 + 2 + 2 + 3 + 3,
    );
    expect(byteLength('aé€\u{10000}')).toBe(10);
    expect(byteLength('a\udc00')).toBe(4);
});

test('a text is cut at its first separator, wherever that is', () => {
    expect([cut('a=b=c', '='), cut('=a', '='), cut('a', '='), cut('a://b', '://')]).toEqual([
        ['a', 'b=c'],
        ['', 'a'],
        undefined,
        ['a', 'b'],
    ]);
});

test("the code points of a text are each character's, half a character its own unit", () => {
    expect(points('aé\u{1f600}')).toEqual([0x61, 0xe9, 0x1f600]);
    expect(points('a\udc00')).toEqual([0x61, 0xdc00]);
    expect(points('')).toEqual([]);
});

test('a whole number is ASCII digits alone, with no zero before them', () => {
    for (const whole of ['0', '7', '10', '18446744073709551616']) {
        expect(isWhole(whole), whole).toBe(true);
    }
    for (const none of ['', '00', '01', '-1', '+1', ' 1', '1 ', '1\n', '1.0', '1e3', '\u0661']) {
        expect(isWhole(none), none).toBe(false);
    }
});

test('a step names an index by its digits alone, with no zero before them', () => {
    expect(['0', '7', '10', '9007199254740991'].map(stepIndex)).toEqual([
        0, 7, 10, 9_007_199_254_740_991,
    ]);
    for (const none of ['', '00', '01', '-1', '+1', ' 1', '1 ', '1x', 'x1', '1.0', '1e3']) {
        expect(stepIndex(none), none).toBeUndefined();
    }
    // One past every index a list can have.
    for (const past of ['9007199254740992', '18446744073709551616', '9'.repeat(400)]) {
        expect(stepIndex(past), past).toBe(9_007_199_254_740_991);
    }
});
