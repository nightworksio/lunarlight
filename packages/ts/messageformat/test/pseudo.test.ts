// What the vectors do not hold a pseudo-localised message to in this package alone: its tables
// against the Rust crate's, each bound at it and past it, each refusal by its kind and its words,
// and each rule of the writer by a message that tells it from the rule next to it. A plain
// message of Laravel is held to what the Rust crate's own tests hold it to.
import { codes } from '@nightworksio/lunarlight-problem';
import { expect, test } from 'vitest';

import { tables } from '../../tools/files.ts';
import {
    Message,
    Pseudo,
    type PseudoPreset,
    PseudoRefused,
    type PseudoRefusedKind,
    type Syntax,
    Unreadable,
} from '../src/index.ts';

const ACCENTED = Pseudo.preset('accented');
const BRACKETED = Pseudo.preset('bracketed');
const EXPANDED = Pseudo.preset('expanded');

/** What each kind says, as the Rust crate says it. */
const SAID: Readonly<Record<PseudoRefusedKind, string>> = {
    share_out_of_bounds: 'the text is lengthened by 200 in 100 at most',
    bracket_too_long: 'a bracket is 16 bytes at most',
    bracket_character: "a bracket holds no control character and none of {}#'\\|.<>:",
    pseudo_too_long: 'the pseudo-localised message is longer than 65536 bytes',
    keep_out_of_place:
        'the ranges to keep are in order, within the text and between its characters',
};

const CODES = codes('https://acme.example/errors', {
    BAD_MESSAGE: { code: 'ACME-1', status: 422, title: 'A message is wrong', docs: 'Correct it.' },
});

/** The refusal `asked` throws, which nothing else may be. */
function refusal(asked: () => unknown): PseudoRefused {
    try {
        asked();
    } catch (error) {
        if (error instanceof PseudoRefused) {
            return error;
        }
        throw error;
    }
    throw new Error('nothing was refused');
}

/** The unreadable message `asked` throws, which nothing else may be. */
function unreadable(asked: () => unknown): Unreadable {
    try {
        asked();
    } catch (error) {
        if (error instanceof Unreadable) {
            return error;
        }
        throw error;
    }
    throw new Error('the message was read');
}

/** Holds what `asked` throws to a refusal of `kind`, in the crate's words. */
function refusedAs(asked: () => unknown, kind: PseudoRefusedKind): void {
    const refused = refusal(asked);
    expect([refused.kind, refused.message, refused.name]).toEqual([
        kind,
        SAID[kind],
        'PseudoRefused',
    ]);
    expect(refused).toBeInstanceOf(Error);
}

/** Text lengthened by `share` in 100, and nothing else done to it. */
function longer(share: number): Pseudo {
    return new Pseudo(false, share, '', '');
}

/** Brackets alone. */
function within(open: string, close: string): Pseudo {
    return new Pseudo(false, 0, open, close);
}

/** Holds each plain message of Laravel to what `pseudo` writes it as. */
function plainAll(pseudo: Pseudo, cases: readonly (readonly [string, string])[]): void {
    expect(cases.map(([text]) => pseudo.laravel(text))).toEqual(
        cases.map(([, written]) => written),
    );
}

test('the tables and the bounds are the Rust crate’s', () => {
    const crate = tables('messageformat');
    expect({
        PSEUDO_BRACKET_REFUSED: Pseudo.BRACKET_REFUSED,
        PSEUDO_FILLER: Pseudo.FILLER,
        PSEUDO_LOWER: Pseudo.LOWER,
        PSEUDO_UPPER: Pseudo.UPPER,
        PSEUDO_MOST_BRACKET_BYTES: Pseudo.MOST_BRACKET_BYTES,
        PSEUDO_MOST_SHARE: Pseudo.MOST_SHARE,
    }).toEqual({
        PSEUDO_BRACKET_REFUSED: crate['PSEUDO_BRACKET_REFUSED'],
        PSEUDO_FILLER: crate['PSEUDO_FILLER'],
        PSEUDO_LOWER: crate['PSEUDO_LOWER'],
        PSEUDO_UPPER: crate['PSEUDO_UPPER'],
        PSEUDO_MOST_BRACKET_BYTES: crate['PSEUDO_MOST_BRACKET_BYTES'],
        PSEUDO_MOST_SHARE: crate['PSEUDO_MOST_SHARE'],
    });
});

test('a preset is the options the Rust crate gives it', () => {
    const presets = Object.fromEntries(
        (['accented', 'bracketed', 'expanded'] satisfies PseudoPreset[]).map((name) => {
            const { accents, share, open, close } = Pseudo.preset(name);
            return [name, { accents, share, open, close }];
        }),
    );
    expect(presets).toEqual(tables('messageformat')['PSEUDO_PRESETS']);
});

test('a preset there is not is refused', () => {
    for (const name of ['loud', 'constructor', '']) {
        expect(() => Pseudo.preset(name as PseudoPreset)).toThrow(
            new RangeError(`${name} is no preset`),
        );
    }
});

test('options hold what they were made with', () => {
    const made = new Pseudo(true, 200, '((', '))');
    expect([made.accents, made.share, made.open, made.close]).toEqual([true, 200, '((', '))']);
    const plain = new Pseudo(false, 0, '', '');
    expect([plain.accents, plain.share, plain.open, plain.close]).toEqual([false, 0, '', '']);
});

test('a share is a whole number from 0 to the most', () => {
    for (const share of [201, -1, 1.5, Number.NaN, Number.POSITIVE_INFINITY, 65_536]) {
        refusedAs(() => longer(share), 'share_out_of_bounds');
    }
    expect(longer(200).write('ab', 'mf1')).toBe('ab~~~~');
    expect(longer(0).write('ab', 'mf1')).toBe('ab');
});

test('a bracket is held to its bytes of UTF-8', () => {
    const most = 'é'.repeat(8);
    expect(within(most, '1234567890123456').write('a', 'mf1')).toBe(`${most}a1234567890123456`);
    refusedAs(() => within(`${most}x`, ''), 'bracket_too_long');
    refusedAs(() => within('', `${most}x`), 'bracket_too_long');
    refusedAs(() => within('12345678901234567', ''), 'bracket_too_long');
});

test('a bracket holds no character a syntax gives a meaning, and no control character', () => {
    for (const character of [
        ...Array.from(Pseudo.BRACKET_REFUSED),
        '\0',
        '\u001F',
        '\u007F',
        '\u009F',
    ]) {
        refusedAs(() => within(`(${character}`, ''), 'bracket_character');
        refusedAs(() => within('', `${character})`), 'bracket_character');
    }
    expect(within(' "\u00A0', '~!\u007E').write('a', 'mf1')).toBe(' "\u00A0a~!~');
});

test('the options are held to their bounds in one order', () => {
    refusedAs(() => new Pseudo(true, 201, '{', '12345678901234567'), 'share_out_of_bounds');
    refusedAs(() => within('{12345678901234567', ''), 'bracket_too_long');
    refusedAs(() => within('{', '12345678901234567'), 'bracket_character');
    refusedAs(() => within('12345678901234567', '{'), 'bracket_too_long');
});

test('half a character of a bracket is U+FFFD', () => {
    const made = within('\uD800', '\uDC00');
    expect([made.open, made.close]).toEqual(['\uFFFD', '\uFFFD']);
    expect(within('\uD800'.repeat(5), '').open).toBe('\uFFFD'.repeat(5));
    refusedAs(() => within('\uD800'.repeat(6), ''), 'bracket_too_long');
});

test('every letter of ASCII is accented, and no other character is', () => {
    expect(ACCENTED.write('abcdefghijklmnopqrstuvwxyz', 'mf1')).toBe(Pseudo.LOWER);
    expect(ACCENTED.write('ABCDEFGHIJKLMNOPQRSTUVWXYZ', 'mf1')).toBe(Pseudo.UPPER);
    expect(ACCENTED.write('@[`~ 09 é Привет 日本語 \u{1F600}', 'mf1')).toBe(
        '@[`~ 09 é Привет 日本語 \u{1F600}',
    );
    expect(ACCENTED.write('a\\{z\\}\\\\', 'mf2')).toBe('á\\{ž\\}\\\\');
    expect(ACCENTED.write('Ĥéļļö', 'mf2')).toBe('Ĥéļļö');
    expect(BRACKETED.write('Hello', 'mf2')).toBe('[Hello]');
});

test('each text is lengthened by the share of its characters that are not blank, rounded up', () => {
    expect(longer(1).write('a', 'mf1')).toBe('a~');
    expect(longer(50).write('abc', 'mf1')).toBe('abc~~');
    expect(longer(50).write('abcd', 'mf1')).toBe('abcd~~');
    expect(longer(100).write('a b\tc\nd\re', 'mf1')).toBe('a b\tc\nd\re~~~~~');
    expect(longer(100).write('a\u00A0b', 'mf1')).toBe('a\u00A0b~~~');
    expect(longer(100).write('\u{1F600}', 'mf1')).toBe('\u{1F600}~');
    expect(longer(100).write('日本語', 'mf2')).toBe('日本語~~~');
});

test('the filler is written before the blanks a text ends in', () => {
    expect(longer(100).write('a b {x} \t', 'mf1')).toBe('a b~~ {x} \t');
    expect(longer(100).write('a \t\n\r', 'mf1')).toBe('a~ \t\n\r');
    expect(longer(100).write(' a', 'mf1')).toBe(' a~');
    expect(longer(200).write(' \t', 'mf1')).toBe(' \t');
    expect(longer(100).write('a\u3000', 'mf1')).toBe('a\u3000~~');
    expect(new Pseudo(true, 100, '', '').write('ab  ', 'mf2')).toBe('áƀ~~  ');
});

test('MF1 text is written between apostrophes where it would be syntax', () => {
    expect(longer(0).write("It's {a}'s '{' and #", 'mf1')).toBe("It''s {a}''s '{' and #");
    expect(longer(0).write("'{}' }", 'mf1')).toBe("'{}' '}'");
    expect(longer(0).write("'{'a'}'", 'mf1')).toBe("'{'a'}'");
    expect(longer(0).write("'{''}'", 'mf1')).toBe("'{''}'");
    expect(longer(100).write("a'{'", 'mf1')).toBe("a'{'~~");
});

test('a # is quoted where it is the number, and nowhere else', () => {
    const nested = "{g, select, male {He} other {They {n, plural, one {#} other {'#'#}}}}";
    expect(EXPANDED.write(nested, 'mf1')).toBe(
        "[{g, select, male {Ĥé~} other {Ţĥéý~~ {n, plural, one {#} other {'#'~#}}}}]",
    );
    expect(longer(0).write("{n, selectordinal, other {'#'}}", 'mf1')).toBe(
        "{n, selectordinal, other {'#'}}",
    );
    expect(longer(0).write("{n, plural, offset:1 other {'#'}}", 'mf1')).toBe(
        "{n, plural, offset:1 other {'#'}}",
    );
    const chosen = '{n, plural, other {{g, select, other {#}}}} #';
    expect(longer(0).write(chosen, 'mf1')).toBe(chosen);
    const quoted = "{g, select, other {''#''}}";
    expect(longer(0).write(quoted, 'mf1')).toBe(quoted);
});

test('MF2 text has a backslash before each backslash and brace', () => {
    expect(longer(0).write('a \\\\ \\| b \\{ \\}', 'mf2')).toBe('a \\\\ | b \\{ \\}');
    expect(longer(200).write('a\\{ ', 'mf2')).toBe('a\\{~~~~ ');
});

test('all an MF1 message says is in the brackets, whatever it chooses between', () => {
    expect(BRACKETED.write('', 'mf1')).toBe('[]');
    expect(BRACKETED.write('{a}', 'mf1')).toBe('[{a}]');
    expect(BRACKETED.write('{n, plural, one {a} other {}}', 'mf1')).toBe(
        '[{n, plural, one {a} other {}}]',
    );
    expect(BRACKETED.write("It's {n, plural, one {a} other {}} b", 'mf1')).toBe(
        "[It''s {n, plural, one {a} other {}} b]",
    );
    expect(BRACKETED.write('a }} ', 'mf1')).toBe("[a '}}' ]");
});

test('all an MF2 message says is in the brackets, within the braces of its pattern', () => {
    expect(BRACKETED.write('')).toBe('[]');
    expect(BRACKETED.write('  a  ')).toBe('[  a  ]');
    expect(BRACKETED.write('{$a}')).toBe('[{$a}]');
    expect(BRACKETED.write('{{a}}  ')).toBe('{{[a]}}  ');
    expect(BRACKETED.write('{{}}')).toBe('{{[]}}');
    expect(BRACKETED.write('{{}} \n')).toBe('{{[]}} \n');
    expect(BRACKETED.write('{{}}\u200E')).toBe('{{[]}}\u200E');
    expect(BRACKETED.write('{{}}\u3000\u200F ')).toBe('{{[]}}\u3000\u200F ');
    expect(BRACKETED.write('.local $x = {1} {{Total: {$x}}}')).toBe(
        '.local $x = {1} {{[Total: {$x}]}}',
    );
    expect(BRACKETED.write('.local $é = {1} {{}}')).toBe('.local $é = {1} {{[]}}');
});

test('each variant of an MF2 message is in the brackets', () => {
    const chosen = '.input {$n :number} .match $n 1 {{}} |{{| {{y}} * {{x}}';
    expect(BRACKETED.write(chosen)).toBe(
        '.input {$n :number} .match $n 1 {{[]}} |{{| {{[y]}} * {{[x]}}',
    );
    const files = '.input {$n :number} .match $n one {{{$n} file}} * {{{$n} files \\{sic\\}}}';
    expect(EXPANDED.write(files)).toBe(
        '.input {$n :number} .match $n one {{[{$n} ƒíļé~~]}} * {{[{$n} ƒíļéš \\{šíç\\}~~~~]}}',
    );
});

test('what is no text is written as its source writes it', () => {
    const marked = '{|a b| :string @note=|c d|} e {$f :string u:id=g}';
    expect(ACCENTED.write(marked)).toBe('{|a b| :string @note=|c d|} é {$f :string u:id=g}');
    expect(EXPANDED.write('{#b}Bold{/b} {|lit| :string}')).toBe('[{#b}Ɓöļð~~{/b} {|lit| :string}]');
    const formats = "{d, date, yyyy 'at' HH} at {n, number, #,##0}";
    expect(ACCENTED.write(formats, 'mf1')).toBe("{d, date, yyyy 'at' HH} áţ {n, number, #,##0}");
    expect(EXPANDED.write('{count, plural, one {# file} other {# files}}', 'mf1')).toBe(
        '[{count, plural, one {# ƒíļé~~} other {# ƒíļéš~~}}]',
    );
});

test('a message written twice is accented once, and lengthened and bracketed twice', () => {
    const once = EXPANDED.write('Hi', 'mf1');
    expect(once).toBe('[Ĥí~]');
    expect(EXPANDED.write(once, 'mf1')).toBe('[[Ĥí~]~~]');
    expect(ACCENTED.write(ACCENTED.write('Hello {$name}'))).toBe('Ĥéļļö {$name}');
});

test('what is written reads back with the arguments of its source', () => {
    const sources: readonly (readonly [string, Syntax])[] = [
        ["It''s {a}''s '{' and {n, plural, one {# '#' b} other {{c}}}", 'mf1'],
        ['.input {$n :number} .match $n one {{{$a} \\{ b}} * {{{#i}c{/i}}}', 'mf2'],
    ];
    for (const [source, syntax] of sources) {
        const needed = (text: string): unknown[] =>
            Message.parse(text, syntax)
                .arguments()
                .map(({ name, kinds }) => [name, kinds]);
        expect(needed(EXPANDED.write(source, syntax))).toEqual(needed(source));
        expect(longer(0).write(source, syntax)).toBe(source);
    }
});

test('a message that cannot be read is refused as it is where it is parsed', () => {
    const texts: readonly (readonly [string, Syntax])[] = [
        ['{a {b} c} {} {d', 'mf1'],
        ['.match $a * {{}}', 'mf2'],
    ];
    for (const [text, syntax] of texts) {
        const parsed = unreadable(() => Message.parse(text, syntax));
        const refused = unreadable(() => EXPANDED.write(text, syntax));
        expect([refused.kind, refused.message, refused.errors]).toEqual([
            parsed.kind,
            parsed.message,
            parsed.errors,
        ]);
        expect(refused.errors.length).toBeGreaterThan(0);
    }
    expect(() => EXPANDED.write('{', 'mf1')).toThrow(Unreadable);
});

test('another syntax is refused, and MF2 is the one a message is in unless it is said', () => {
    expect(() => EXPANDED.write('Hello', 'mf3' as Syntax)).toThrow(
        new RangeError('mf3 is no syntax; it is mf1 or mf2'),
    );
    expect(() => BRACKETED.write('{$a}', 'mf1')).toThrow(Unreadable);
});

test('what would be written longer than a message that is read is refused', () => {
    // An accented letter is two bytes.
    const half = Message.MOST_BYTES / 2;
    const longest = ACCENTED.write('a'.repeat(half), 'mf1');
    expect(longest).toBe('á'.repeat(half));
    refusedAs(() => ACCENTED.write('a'.repeat(half + 1), 'mf1'), 'pseudo_too_long');
    refusedAs(() => BRACKETED.write('a'.repeat(Message.MOST_BYTES - 1)), 'pseudo_too_long');
    expect(within('[', '').write('a'.repeat(Message.MOST_BYTES - 1))).toHaveLength(
        Message.MOST_BYTES,
    );
});

test('a tag in a text is written as it is', () => {
    expect(ACCENTED.write('<b>Bold</b> text')).toBe('<b>Ɓöļð</b> ţéẋţ');
    expect(ACCENTED.write('a<br>b<br/>c<hr />d')).toBe('á<br>ƀ<br/>ç<hr />ð');
    expect(ACCENTED.write("<my-tag x='a > b'>c")).toBe("<my-tag x='a > ƀ'>ç");
    expect(ACCENTED.write('<a\thref=x>b')).toBe('<a\thref=x>ƀ');
    expect(ACCENTED.write('<A1>b</A1>')).toBe('<A1>ƀ</A1>');
    expect(ACCENTED.write('<a><b>c')).toBe('<a><b>ç');
    expect(ACCENTED.write('<a<b>c')).toBe('<á<b>ç');
    expect(ACCENTED.write('<x_y>b</x_y>')).toBe('<x_y>ƀ</x_y>');
    expect(ACCENTED.write('<svg:a x.b>c')).toBe('<svg:a x.b>ç');
    expect(ACCENTED.write('x<a>')).toBe('ẋ<a>');
    expect(ACCENTED.write('\u{1F600}a<b>c\u{1F600}<i>d')).toBe('\u{1F600}á<b>ç\u{1F600}<i>ð');
});

test('a tag is one from its < to its >, through the values within it', () => {
    expect(ACCENTED.write('Click <a href="{url}" title="{t}">here</a> now', 'mf1')).toBe(
        'Çļíçķ <a href="{url}" title="{t}">ĥéŕé</a> ñöŵ',
    );
    expect(ACCENTED.write('<a {b} c {d}> e', 'mf1')).toBe('<a {b} c {d}> é');
    expect(ACCENTED.write('<a{b}<i>{c}>d</a>', 'mf1')).toBe('<a{b}<i>{c}>ð</a>');
    expect(ACCENTED.write('a <b {c} d', 'mf1')).toBe('á <ƀ {c} ð');
});

test('what is no tag is text like any other', () => {
    expect(ACCENTED.write('a <b c')).toBe('á <ƀ ç');
    expect(ACCENTED.write('a < b > c')).toBe('á < ƀ > ç');
    expect(ACCENTED.write('<a.b@c>d')).toBe('<á.ƀ@ç>ð');
    expect(ACCENTED.write('</a@b')).toBe('</á@ƀ');
    // An `@` past the name of a tag is no part of it.
    expect(ACCENTED.write('<a b=c@d>e')).toBe('<a b=c@d>é');
    expect(ACCENTED.write('<a\tb@c>d')).toBe('<a\tb@c>ð');
    expect(ACCENTED.write('<b>c@d')).toBe('<b>ç@ð');
    expect(ACCENTED.write('<b/>c@d')).toBe('<b/>ç@ð');
    expect(ACCENTED.write('<1a>b')).toBe('<1á>ƀ');
    expect(ACCENTED.write('<-a>b')).toBe('<-á>ƀ');
    expect(ACCENTED.write('</>a<>b< a>')).toBe('</>á<>ƀ< á>');
    expect(ACCENTED.write('a>b<')).toBe('á>ƀ<');
    expect(ACCENTED.write('<é>a')).toBe('<é>á');
});

test('a tag ends in the pattern it starts in, and a variant has its own', () => {
    expect(ACCENTED.write('<b{n, plural, other {x>y<i>z}}>w', 'mf1')).toBe(
        '<b{n, plural, other {ẋ>ý<i>ž}}>ŵ',
    );
    expect(ACCENTED.write('{n, plural, one {<b} other {c>d}}', 'mf1')).toBe(
        '{n, plural, one {<ƀ} other {ç>ð}}',
    );
    expect(ACCENTED.write('.input {$n :number} .match $n one {{<b}} * {{c>d}}')).toBe(
        '.input {$n :number} .match $n one {{<ƀ}} * {{ç>ð}}',
    );
});

test('a tag is not lengthened, and the filler is outside it', () => {
    expect(longer(100).write('Bold</b>')).toBe('Bold~~~~</b>');
    expect(longer(100).write('<b>Bold')).toBe('<b>Bold~~~~');
    expect(longer(100).write('<br>')).toBe('<br>');
    expect(longer(100).write('a<br> <br> ')).toBe('a~<br> <br> ');
    expect(longer(100).write('<b> a </b> ')).toBe('<b> a~ </b> ');
    expect(longer(100).write('a <b')).toBe('a <b~~~');
    expect(longer(50).write('Go <a href="{url}">on</a>', 'mf1')).toBe(
        'Go~ <a href="{url}">on~</a>',
    );
    expect(longer(50).write('<a {b}>', 'mf1')).toBe('<a {b}>');
    expect(longer(50).write('<a {b} c', 'mf1')).toBe('<a~ {b} c~');
    expect(EXPANDED.write('Click <a href="{url}">here</a> now', 'mf1')).toBe(
        '[Çļíçķ~~ <a href="{url}">ĥéŕé</a> ñöŵ~~~]',
    );
    expect(EXPANDED.write('<b>Hi</b>', 'mf1')).toBe('[<b>Ĥí~</b>]');
    expect(EXPANDED.write('[<b>Ĥí~</b>]', 'mf1')).toBe('[[<b>Ĥí~</b>]~~]');
});

test('what is written has the markup of its source, and a bracket writes no tag', () => {
    const sources: readonly (readonly [string, Syntax])[] = [
        ["Click <a href='{'{url}'}'>here</a>, <{n, plural, other {<u>#</u>}}> <i", 'mf1'],
        ['Click <a href=|{$url}|>here</a>, {#i}<u>{/i}</u> 1 < 2 > 0 <i', 'mf2'],
    ];
    for (const [text, syntax] of sources) {
        const source = Message.parse(text, syntax);
        const once = EXPANDED.write(text, syntax);
        for (const written of [once, EXPANDED.write(once, syntax)]) {
            const read = Message.parse(written, syntax);
            expect([read.compare(source), source.compare(read)]).toEqual([[], []]);
        }
    }
    for (const [open, close] of [
        ['<', ''],
        ['', '>'],
        ['a<', ''],
        ['', 'b>'],
    ] as const) {
        refusedAs(() => within(open, close), 'bracket_character');
    }
    expect(within('', 'b').write('a <')).toBe('a <b');
});

test('a refusal explains itself as a problem', () => {
    const options = [
        'No message is written with these options.',
        'Give a share and brackets within their bounds, and brackets without a character a message gives a meaning.',
    ];
    const refusals: readonly (readonly [PseudoRefused, readonly string[]])[] = [
        [refusal(() => longer(201)), options],
        [refusal(() => within('12345678901234567', '')), options],
        [refusal(() => within('{', '')), options],
        [
            refusal(() => BRACKETED.write('a'.repeat(Message.MOST_BYTES))),
            [
                'What would be written is longer than a message that is read.',
                'Lengthen it by a smaller share, or make several messages of it.',
            ],
        ],
        [
            refusal(() => BRACKETED.keeping('a', [[2, 1]])),
            [
                'Nothing is written of it.',
                'Give the ranges in order, as bytes of the text, each around whole characters.',
            ],
        ],
    ];
    expect(refusals.map(([refused]) => refused.kind)).toEqual(Object.keys(SAID));
    for (const [refused, said] of refusals) {
        const problem = refused.explain(CODES.BAD_MESSAGE);
        expect([problem.what, problem.detail, problem.means, problem.todo]).toEqual([
            'A message could not be written as a pseudo-localised one.',
            SAID[refused.kind],
            ...said,
        ]);
        expect(problem.code).toBe(CODES.BAD_MESSAGE);
    }
    const unread = unreadable(() => EXPANDED.write('{', 'mf1'));
    expect(unread.explain(CODES.BAD_MESSAGE).what).toBe('Something is wrong with the message.');
});

test('a plain message of Laravel keeps each name, in whatever case', () => {
    plainAll(ACCENTED, [
        ['Dear :Name, :NAME and :user_name2 :_x', 'Ðéáŕ :Name, :NAME áñð :user_name2 :_x'],
        // A colon after a letter, a digit, `_` or a colon, and one no letter or `_` follows,
        // begins no placeholder.
        ['at 10:30 or a: b :1x ::y', 'áţ 10:30 öŕ á: ƀ :1ẋ ::ý'],
        ['Note:done x:y', 'Ñöţé:ðöñé ẋ:ý'],
        // A colon right after a name begins none.
        [':a:b :a_1::c', ':a:ƀ :a_1::ç'],
        [':имяabc d :nмx é:a', ':имяabc ð :nмx é:á'],
        ['a:é b:', 'á:é ƀ:'],
        [':a', ':a'],
        // A name goes on through letters and digits of every script.
        [':a\u{1F600}b c', ':a\u{1F600}ƀ ç'],
        [':a١ b 1:a _:a', ':a١ ƀ 1:á _:á'],
        [':a-b :a.b :a b', ':a-ƀ :a.ƀ :a ƀ'],
    ]);
    plainAll(EXPANDED, [
        ['Hello :name!', '[Ĥéļļö :name!~~~]'],
        ['Hi :name', '[Ĥí~ :name]'],
        ['[Ĥí~ :name]', '[[Ĥí~ :name]~~]'],
        ['Click <a href=":url">here</a>', '[Çļíçķ <a href=":url">ĥéŕé~~~~</a>]'],
    ]);
});

test('a name is not lengthened for, and the filler is outside it', () => {
    plainAll(longer(100), [
        [':count items', ':count items~~~~~'],
        [':a', ':a'],
        ['x :a', 'x~ :a'],
        ['x:a', 'x:a~~~'],
        ['価格:五元 a', '価格:五元 a~~~~~~'],
        [':a b :c', ':a b~ :c'],
    ]);
});

test('a choice keeps its segments and their conditions', () => {
    plainAll(EXPANDED, [
        ['{0} None|{1} One :n|[2,*] Many :n', '{0} [Ñöñé~~]|{1} [Öñé~~ :n]|[2,*] [Ṁáñý~~ :n]'],
    ]);
    plainAll(ACCENTED, [
        // A `{` that begins no condition is text.
        [' [1,3] few|{ 2 } two|{x} y', ' [1,3] ƒéŵ|{ 2 } ţŵö|{ẋ} ý'],
        ['a|b', 'á|ƀ'],
        ['|', '|'],
        ['a {0} b', 'á {0} ƀ'],
        ['{0 a|{0', '{0 á|{0'],
    ]);
    // What ends before its `}` is no condition.
    plainAll(BRACKETED, [
        ['{0', '[{0]'],
        ['{', '[{]'],
        ['{0 ', '[{0] '],
        ['a]', '[a]]'],
        // Either bracket ends a condition, so `[1}` would be one.
        ['1}x', '1}x'],
    ]);
    plainAll(BRACKETED, [
        ['{0}x|[1]x|{1,2]x|[-1.5,*}x|{?}x|{}x', '{0}[x]|[1][x]|{1,2][x]|[-1.5,*}[x]|{?}[x]|{}[x]'],
        [' \t{ \t1 \t} x| \u000B[ \f*,5 \r\n]x', ' \t{ \t1 \t} [x]| \u000B[ \f*,5 \r\n][x]'],
        // White space that is none of PHP's begins no condition.
        ['\u00A0{0} x', '[\u00A0{0} x]'],
        ['{\u00A00} x', '[{\u00A00} x]'],
        ['{0\u00A0} x', '[{0\u00A0} x]'],
        ['{1 2} x|{a} x|{٣} x', '[{1 2} x]|[{a} x]|[{٣} x]'],
    ]);
});

test('the brackets of a segment are within the space around it', () => {
    plainAll(BRACKETED, [
        ['a', '[a]'],
        [' a\t\n', ' [a]\t\n'],
        ['  a b  ', '  [a b]  '],
        ['a b', '[a b]'],
        ['apple | apples ', '[apple] | [apples] '],
        ['a|', '[a]|'],
        ['{0} None|[1,3]|{4}\u000Bx\f', '{0} [None]|[1,3][]|{4}\u000B[x]\f'],
        // White space that is none of PHP's is said.
        ['\u00A0a\u3000', '[\u00A0a\u3000]'],
    ]);
    expect(longer(100).laravel('  a b  ')).toBe('  a b~~  ');
});

test('a segment without a condition is given none by its brackets', () => {
    plainAll(BRACKETED, [
        ['5', '5'],
        ['...', '...'],
        // A segment that says nothing would be a condition of nothing.
        ['', ''],
        ['  ', '  '],
        [' 1,2 |x', ' 1,2 |[x]'],
        ['5 a', '[5 a]'],
        ['[5', '[[5]'],
        // A segment that has a condition begins with it whatever follows.
        ['{0} 5|{1}x', '{0} [5]|{1}[x]'],
    ]);
    plainAll(within('', ']'), [
        ['[5', '[5'],
        ['[a', '[a]'],
        ['5', '5]'],
    ]);
    expect(within('(', ')').laravel('5')).toBe('(5)');
    expect(EXPANDED.laravel('5')).toBe('[5~]');
});

test('a bracket is left out where it would make another placeholder', () => {
    plainAll(new Pseudo(false, 0, 'a', 'b'), [
        [':n', ':n'],
        [':n x', ':n xb'],
        ['x :n', 'ax :n'],
        ['x', 'axb'],
        ['x :n y', 'ax :n yb'],
        // A colon alone is no placeholder, and would begin one.
        ['x :', 'ax :'],
        [': x', 'a: xb'],
        ['{0}:n|:m x', '{0}:n|:m xb'],
    ]);
    // What a bracket ends and begins with tells, and nothing else of it.
    expect(within('a[', ']b').laravel(':n')).toBe('a[:n]b');
    expect(BRACKETED.laravel(':n')).toBe('[:n]');
    expect(within('«', '»').laravel(':n')).toBe('«:n»');
    for (const joined of ['1', '_', 'é', '١']) {
        expect(within(joined, joined).laravel(':n')).toBe(':n');
        expect(within(joined, ']').laravel(':n')).toBe(':n]');
        expect(within('[', joined).laravel(':n')).toBe('[:n');
    }
    expect(new Pseudo(true, 40, 'a', 'b').laravel(':n x :m')).toBe(':n ẋ~ :m');
});

test('a long run of what a condition may hold is read once', () => {
    const many = 30_000;
    for (const run of [' ', '\t', '1', ',']) {
        const long = run.repeat(many);
        const tail = run === ' ' || run === '\t' ? long : '';
        const said = long.slice(tail.length);
        // No `}` or `]` ends it, so it is no condition, and the segment says all of it.
        expect(BRACKETED.laravel(`{${long}`)).toBe(`[{${said}]${tail}`);
        expect(BRACKETED.laravel(`{${long}x`)).toBe(`[{${long}x]`);
        expect(BRACKETED.laravel(`{1${long}x`)).toBe(`[{1${long}x]`);
        expect(BRACKETED.laravel(`{${long}}x`)).toBe(`{${long}}[x]`);
    }
    const spaces = ' '.repeat(many);
    expect(BRACKETED.laravel(`${spaces}x${spaces}`)).toBe(`${spaces}[x]${spaces}`);
    expect(BRACKETED.laravel(`a${spaces}b`)).toBe(`[a${spaces}b]`);
    expect(ACCENTED.laravel(':'.repeat(many))).toBe(':'.repeat(many));
    expect(ACCENTED.laravel(`:${'n'.repeat(many)}`)).toBe(`:${'n'.repeat(many)}`);
});

test('a plain message of Laravel is written within the longest that is read', () => {
    const most = Message.MOST_BYTES;
    expect(ACCENTED.laravel('a'.repeat(most / 2))).toBe('á'.repeat(most / 2));
    refusedAs(() => ACCENTED.laravel('a'.repeat(most / 2 + 1)), 'pseudo_too_long');
    expect(longer(0).laravel('a'.repeat(most))).toBe('a'.repeat(most));
    refusedAs(() => longer(0).laravel('a'.repeat(most + 1)), 'pseudo_too_long');
    refusedAs(() => BRACKETED.laravel('a'.repeat(most)), 'pseudo_too_long');
    // Half a character is U+FFFD, which is three bytes.
    expect(longer(0).laravel('a\uD800|\uDC00')).toBe('a\uFFFD|\uFFFD');
    refusedAs(() => longer(0).laravel('\uD800'.repeat(Math.ceil(most / 3))), 'pseudo_too_long');
});

test('a text is written around what it keeps, by its bytes', () => {
    expect(EXPANDED.keeping('Hello {{name}}!', [[6, 14]])).toBe('[Ĥéļļö {{name}}!~~~]');
    expect(EXPANDED.keeping('é%s', [[2, 4]])).toBe('[é~%s]');
    expect(EXPANDED.keeping('a', [])).toBe('[á~]');
    // A tag after a range is where it is in the whole text.
    expect(ACCENTED.keeping('😀{{a}}<b>c', [[4, 9]])).toBe('😀{{a}}<b>ç');
    // Half a character is U+FFFD, which is three bytes.
    expect(BRACKETED.keeping('a\uD800b', [[1, 4]])).toBe('[a\uFFFDb]');
});

test('a range out of its place is refused', () => {
    const misplaced: readonly (readonly [number, number])[][] = [
        [[2, 1]],
        [[0, 3]],
        [[3, 3]],
        [[-1, 1]],
        [[0, 0.5]],
        [[Number.NaN, 1]],
        [
            [0, 1],
            [0, 1],
        ],
        [
            [2, 2],
            [1, 2],
        ],
    ];
    for (const keep of misplaced) {
        refusedAs(() => EXPANDED.keeping('ab', keep), 'keep_out_of_place');
    }
    refusedAs(() => EXPANDED.keeping('é', [[1, 2]]), 'keep_out_of_place');
});

test('a message is written around what it keeps in its texts', () => {
    expect(EXPANDED.writeKeeping('Hi &amp; {name}', [[3, 8]], 'mf1')).toBe('[Ĥí~ &amp; {name}]');
    expect(EXPANDED.writeKeeping('Hi &amp; {$name}', [[3, 8]])).toBe('[Ĥí~ &amp; {$name}]');
    // What is kept is written with the escapes of its syntax.
    expect(EXPANDED.writeKeeping("a '{b}' c", [[2, 7]], 'mf1')).toBe("[á '{'b'}' ç~]");
    expect(EXPANDED.writeKeeping(String.raw`a \{x\} b`, [[2, 7]])).toBe(String.raw`[á \{x\} ƀ~]`);
    // A range may reach over an argument, and a character is placed by its bytes.
    expect(EXPANDED.writeKeeping('a {n} b', [[0, 7]], 'mf1')).toBe('[a {n} b]');
    expect(ACCENTED.writeKeeping('😀a {n} b', [[4, 5]], 'mf1')).toBe('😀a {n} ƀ');
    expect(EXPANDED.writeKeeping('a', [])).toBe(EXPANDED.write('a'));
    const each = '.input {$n :number} .match $n one {{a &x; b}} * {{&x; c}}';
    expect(
        EXPANDED.writeKeeping(each, [
            [38, 41],
            [50, 53],
        ]),
    ).toBe('.input {$n :number} .match $n one {{[á &x; ƀ~]}} * {{[&x; ç~]}}');
    // Ranges side by side keep each its own, and what is after the last is written.
    expect(
        EXPANDED.writeKeeping('abcd', [
            [0, 1],
            [1, 2],
        ]),
    ).toBe('[abçð~]');
    refusedAs(() => EXPANDED.writeKeeping('ab', [[2, 1]]), 'keep_out_of_place');
    refusedAs(() => EXPANDED.writeKeeping('é', [[1, 2]]), 'keep_out_of_place');
    // A message is read before its ranges are looked at.
    expect(() => EXPANDED.writeKeeping('{', [[-1, 1]], 'mf1')).toThrow(Unreadable);
});

test('a plain message of Laravel is written around what it keeps', () => {
    expect(EXPANDED.laravelKeeping('Hi %s, :name', [[3, 5]])).toBe('[Ĥí %s,~~ :name]');
    expect(EXPANDED.laravelKeeping('{0} None|[1,*] %d items', [[15, 17]])).toBe(
        '{0} [Ñöñé~~]|[1,*] [%d íţéɱš~~]',
    );
    // A range may reach over a `|` and a condition.
    expect(EXPANDED.laravelKeeping('{0} None|[1,*] Some', [[7, 10]])).toBe(
        '{0} [Ñöñ~~e]|[1,*] [Šöɱé~~]',
    );
    expect(EXPANDED.laravelKeeping(' a ', [[0, 3]])).toBe(' [a] ');
    expect(EXPANDED.laravelKeeping('é|%s', [[3, 5]])).toBe('[é~]|[%s]');
    expect(EXPANDED.laravelKeeping('a', [])).toBe(EXPANDED.laravel('a'));
    refusedAs(() => EXPANDED.laravelKeeping('ab', [[-1, 1]]), 'keep_out_of_place');
    const past = 'a'.repeat(Message.MOST_BYTES + 1);
    refusedAs(() => EXPANDED.laravelKeeping(past, [[2, 1]]), 'pseudo_too_long');
});

test('a text with what it keeps is within the longest that is read', () => {
    const most = Message.MOST_BYTES;
    const whole = 'a'.repeat(most);
    expect(ACCENTED.keeping(whole, [[0, most]])).toBe(whole);
    refusedAs(() => ACCENTED.keeping(whole, [[1, most]]), 'pseudo_too_long');
    // Its length is looked at before the ranges.
    refusedAs(() => longer(0).keeping(`${whole}a`, [[2, 1]]), 'pseudo_too_long');
});
