// What the vectors do not hold a pseudo-localised message to in this package alone: its tables
// against the Rust crate's, each bound at it and past it, each refusal by its kind and its words,
// and each rule of the writer by a message that tells it from the rule next to it.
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
    bracket_character: "a bracket holds no control character and none of {}#'\\|.<>",
    pseudo_too_long: 'the pseudo-localised message is longer than 65536 bytes',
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
    expect(ACCENTED.write('<a<b>c')).toBe('<a<b>ç');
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
