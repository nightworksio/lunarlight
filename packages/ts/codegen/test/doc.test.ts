import { spawnSync } from 'node:child_process';

import ts from 'typescript';
import { expect, test } from 'vitest';

import { tables } from '../../tools/files.ts';
import { textsOf } from '../../tools/texts.ts';
import { blockless, ESCAPED, NAMED, START } from '../src/doc.ts';
import { HalfCharacter, inert, type Language, span, Writer } from '../src/index.ts';
import { quick } from '../../tools/quick.ts';

/** `text` as `language` writes it in a doc comment. */
function written(language: Language, text: string): string {
    return new Writer(language).doc(text).text;
}

/** The tags and the links TypeScript reads in the doc comment `doc`, and what it says besides. */
function jsdoc(doc: string): { tags: number; linked: boolean; said: string } {
    const source = ts.createSourceFile(
        'a.ts',
        `${doc}export const a = 1;\n`,
        ts.ScriptTarget.ESNext,
        true,
    );
    const [statement] = source.statements;
    if (statement === undefined) {
        throw new Error(`${doc} documents nothing`);
    }
    const docs = ts.getJSDocCommentsAndTags(statement).filter(ts.isJSDoc);
    return {
        tags: ts.getJSDocTags(statement).length,
        linked: docs.some((one) => typeof one.comment === 'object'),
        said: docs.map((one) => ts.getTextOfJSDocComment(one.comment)).join('\n'),
    };
}

/** How many examples Python's `doctest` finds in the docstring `doc` writes for a module. */
function doctests(doc: string): number {
    const count =
        'import ast, doctest, sys\n' +
        'said = ast.get_docstring(ast.parse(sys.stdin.read()), clean=False)\n' +
        'print(len(doctest.DocTestParser().get_examples(said)))\n';
    const run = spawnSync('python3', ['-I', '-c', count], { input: doc, encoding: 'utf8' });
    if (run.error !== undefined) {
        throw run.error;
    }
    expect(run.stderr).toBe('');
    return Number(run.stdout);
}

test("the marks a text loses its meaning by are the crate's", () => {
    expect(tables('codegen')['INERT']).toEqual({
        ESCAPED,
        NAMED: Object.fromEntries(NAMED),
        START,
    });
    expect(ESCAPED.join('')).toBe('\\`*_[]|~@');
    expect(START.join('')).toBe('#+-=:.');
});

test('each mark is written after a backslash wherever it stands', () => {
    for (const mark of ESCAPED) {
        expect(inert(mark)).toBe(`\\${mark}`);
        expect(inert(`a${mark}b${mark}`)).toBe(`a\\${mark}b\\${mark}`);
    }
});

test('what HTML reads is written as the entity that names it', () => {
    expect(inert('a<b>&c')).toBe('a&lt;b&gt;&amp;c');
    expect(inert('<')).toBe('&lt;');
    expect(inert('>')).toBe('&gt;');
    expect(inert('&')).toBe('&amp;');
    // An entity that is written is no entity either.
    expect(inert('&lt;&#x202e;')).toBe('&amp;lt;&amp;#x202e;');
});

test('a mark that starts a line is escaped there and nowhere else', () => {
    for (const mark of START) {
        expect(inert(`${mark} a`)).toBe(`\\${mark} a`);
        expect(inert(mark)).toBe(`\\${mark}`);
        expect(inert(`a ${mark} b${mark}`)).toBe(`a ${mark} b${mark}`);
        expect(inert(`a\n${mark}${mark}\n  ${mark}`)).toBe(`a\n\\${mark}${mark}\n\\${mark}`);
    }
    expect(inert('a')).toBe('a');
});

test('no mark is in two of the tables', () => {
    const all = [...ESCAPED, ...START, ...NAMED.keys()];
    expect(new Set(all).size).toBe(all.length);
});

test('the mark after the digits a line starts with is escaped', () => {
    expect(inert('1. a')).toBe('1\\. a');
    expect(inert('1) a')).toBe('1\\) a');
    expect(inert('1234567890.')).toBe('1234567890\\.');
    expect(inert('3.14.15')).toBe('3\\.14.15');
    expect(inert('1)2)')).toBe('1\\)2)');
    // No digit starts these lines, or another character follows the digits.
    expect(inert(')')).toBe(')');
    expect(inert(') a')).toBe(') a');
    expect(inert('a1. b')).toBe('a1. b');
    expect(inert('a.1')).toBe('a.1');
    expect(inert('a)1')).toBe('a)1');
    expect(inert('1a. b')).toBe('1a. b');
    expect(inert('1 . b')).toBe('1 . b');
    expect(inert('12')).toBe('12');
    expect(inert('1, 2. 3) 4')).toBe('1, 2. 3) 4');
    expect(inert('١. a')).toBe('١. a');
    // A character of two units before the digits moves no mark.
    expect(inert('🎉1. a')).toBe('🎉1. a');
    expect(inert('1🎉. a')).toBe('1🎉. a');
});

test('an address is written so that none is linked', () => {
    expect(inert('https://a.example/b')).toBe('https\\://a.example/b');
    expect(inert('a:/b')).toBe('a\\:/b');
    expect(inert('a: /b :b/ a:')).toBe('a: /b :b/ a:');
    expect(inert('a/:')).toBe('a/:');
    expect(inert('see www.a.example')).toBe('see www\\.a.example');
    expect(inert('WWW.a Www.a wWw.a wwW.a')).toBe('WWW\\.a Www\\.a wWw\\.a wwW\\.a');
    expect(inert('wwww.a')).toBe('wwww\\.a');
    expect(inert('ww.a w.a')).toBe('ww.a w.a');
    expect(inert('xww.a wxw.a wwx.a')).toBe('xww.a wxw.a wwx.a');
    expect(inert('www a.b wwwx.a')).toBe('www a.b wwwx.a');
    expect(inert('ww\nw.a')).toBe('ww\nw.a');
    // A line's own start is escaped once.
    expect(inert('://a')).toBe('\\://a');
    expect(inert('a@b.example')).toBe('a\\@b.example');
});

test('a line loses the spaces and tabs around it', () => {
    expect(inert('    exit(1);')).toBe('exit(1);');
    expect(inert('\texit(1);  ')).toBe('exit(1);');
    expect(inert(' \t a  b \t ')).toBe('a  b');
    expect(inert('a\n    b\n\n\tc  \nd')).toBe('a\nb\n\nc\nd');
    expect(inert('   # a')).toBe('\\# a');
    expect(inert('  1. a')).toBe('1\\. a');
    // A space of another kind is no indentation, and the writer shows it.
    expect(inert('\u00a0# a')).toBe('\u00a0# a');
    expect(inert('\u3000a\u3000')).toBe('\u3000a\u3000');
});

test('each line is a line and an empty one stays', () => {
    expect(inert('')).toBe('');
    expect(inert('a\nb')).toBe('a\nb');
    expect(inert('a\r\nb\rc')).toBe('a\nb\nc');
    expect(inert('a\n\nb')).toBe('a\n\nb');
    expect(inert('\na')).toBe('\na');
    expect(inert('a\n')).toBe('a');
    expect(inert('a\n\n')).toBe('a\n');
    expect(inert('   \n \t ')).toBe('\n');
});

test('what no reader gives a meaning is left', () => {
    const plain = 'Hello {name}, it\'s "5 (five)" % done; 3 - 2 = 1 + 0! a/b? #1 $x ^ a.b: c';
    expect(inert(plain)).toBe(plain);
    expect(inert('größer — 日本語 🎉')).toBe('größer — 日本語 🎉');
});

test('what is inert stays so when it is written again', () => {
    expect(inert('\\*')).toBe('\\\\\\*');
    expect(inert('\\')).toBe('\\\\');
    expect(inert('a\\')).toBe('a\\\\');
    expect(inert(inert('<*>'))).toBe('&amp;lt;\\\\\\*&amp;gt;');
});

test('a block rustdoc would run is text', () => {
    const fenced =
        'A pet.\n\n```\nstd::process::exit(1);\n```\n\n    exit(2);\n\n~~~rust\nexit(3);\n~~~';
    expect(written('rust', inert(fenced))).toBe(
        '/// A pet.\n///\n/// \\`\\`\\`\n/// std::process::exit(1);\n/// \\`\\`\\`\n///\n' +
            '/// exit(2);\n///\n/// \\~\\~\\~rust\n/// exit(3);\n/// \\~\\~\\~\n',
    );
    expect(written('rust', inert('[`std::process::exit`] [a]: b\n<script>x</script>'))).toBe(
        '/// \\[\\`std::process::exit\\`\\] \\[a\\]: b\n/// &lt;script&gt;x&lt;/script&gt;\n',
    );
});

test('a tag of PHP or TypeScript is text', () => {
    const tags = '@var int\n@psalm-type A = B\n{@inheritdoc} {@link a} ends */ here';
    const block =
        '/**\n * \\@var int\n * \\@psalm-type A = B\n' +
        ' * {\\@inheritdoc} {\\@link a} ends \\*\\/ here\n */\n';
    expect(written('php', inert(tags))).toBe(block);
    expect(written('typescript', inert(tags))).toBe(block);
    expect(written('typescript', inert('[a](javascript:b) ![c](d)'))).toBe(
        '/** \\[a\\](javascript:b) !\\[c\\](d) */\n',
    );
});

test('typescript reads no tag and no link in a text that is inert', () => {
    const hostile = [
        '@deprecated use b',
        'A pet.\n@param a b\n  @returns c\n@internal',
        'See {@link a} and {@linkcode b|c}, {@linkplain d}.',
    ];
    for (const text of hostile) {
        const raw = jsdoc(written('typescript', text));
        expect(raw.tags > 0 || raw.linked, text).toBe(true);
    }
    const more = [
        'a @deprecated b\n* @see c\n*/ @throws d',
        '`@deprecated`\n```\n@example\n```',
        '\u2028@deprecated\r@see a\u0085@see b',
    ];
    for (const text of [...hostile, ...more]) {
        const read = jsdoc(written('typescript', inert(text)));
        expect([read.tags, read.linked], text).toEqual([0, false]);
        // A tag given a text of its own reads the text and nothing after it as another.
        const tagged = jsdoc(written('typescript', `@remarks ${inert(text)}`));
        expect([tagged.tags, tagged.linked], text).toEqual([1, false]);
    }
    expect(jsdoc(written('typescript', inert('a @b c'))).said).toBe('a \\@b c');
});

test('python finds no test in a text that is inert', () => {
    const hostile = '>>> import os\n>>> os.system("id")\n    >>> exit()\n>>>exit()';
    expect(doctests(written('python', '>>> import os\n    >>> exit()'))).toBe(2);
    expect(doctests(written('python', inert(hostile)))).toBe(0);
    expect(doctests(written('python', inert('a\n\n>>> 1\n1\n"""\n>>> 2')))).toBe(0);
});

test('a docstring of python holds no test and is not closed', () => {
    expect(written('python', inert('>>> exit()\n  >>> exit()\n"""'))).toBe(
        '"""&gt;&gt;&gt; exit()\n&gt;&gt;&gt; exit()\n"\\"\\"\n"""\n',
    );
    expect(written('python', inert('.. include:: /etc/passwd\n:param a: `b`_'))).toBe(
        '"""\\\\.. include:: /etc/passwd\n\\\\:param a: \\\\`b\\\\`\\\\_\n"""\n',
    );
});

test('a character that hides or ends a line is shown by the writer', () => {
    const hidden = 'a\u202eb\u2066c\u2028# d\u2029e\u0085f\u001b';
    expect(inert(hidden)).toBe(hidden);
    expect(written('rust', inert(hidden))).toBe(
        '/// a\\u{202e}b\\u{2066}c\\u{2028}# d\\u{2029}e\\u{85}f\\u{1b}\n',
    );
    expect(written('typescript', inert('\u2028@a'))).toBe('/** \\u2028\\@a */\n');
});

test('a span is between runs longer than any it holds', () => {
    expect(span('a')).toBe('`a`');
    expect(span('user.name')).toBe('`user.name`');
    expect(span('a`b')).toBe('``a`b``');
    expect(span('a``b')).toBe('```a``b```');
    expect(span('a``b`c')).toBe('```a``b`c```');
    expect(span('a`b``c')).toBe('```a`b``c```');
    expect(span('a`b`c')).toBe('``a`b`c``');
    expect(span('a```b')).toBe('````a```b````');
});

test('a span that starts or ends with a backtick or a space is padded', () => {
    expect(span('`a')).toBe('`` `a ``');
    expect(span('a`')).toBe('`` a` ``');
    expect(span('`')).toBe('`` ` ``');
    expect(span('``')).toBe('``` `` ```');
    expect(span(' a')).toBe('`  a `');
    expect(span('a ')).toBe('` a  `');
    expect(span(' a ')).toBe('`  a  `');
    expect(span('a b')).toBe('`a b`');
    expect(span('a`b c')).toBe('``a`b c``');
    // Markdown takes no space off a span of spaces alone.
    expect(span(' ')).toBe('` `');
    expect(span('  ')).toBe('`  `');
    expect(span('')).toBe('` `');
    expect(span('\t')).toBe('`\t`');
});

test('a span is one line and escapes nothing', () => {
    expect(span('a\nb\r\nc\rd')).toBe('`a b c d`');
    expect(span('a\n')).toBe('`a`');
    expect(span('\n')).toBe('` `');
    expect(span('\na')).toBe('`  a `');
    expect(span('<b>*a*</b> @x [y] \\')).toBe('`<b>*a*</b> @x [y] \\`');
    expect(written('php', `The key ${span('a*/`b\u202e')}.`)).toBe(
        '/** The key ``a*\\/`b\\u{202e}``. */\n',
    );
});

test('a text that holds half of a character is refused', () => {
    expect(() => inert('a\ud800b')).toThrow(HalfCharacter);
    expect(() => inert('a\n\udc00')).toThrow(HalfCharacter);
    expect(() => span('a\ud800b')).toThrow(HalfCharacter);
    expect(() => span('\udc00')).toThrow(HalfCharacter);
});

test('no line of an inert text opens a block of code', () => {
    // What Markdown opens a block of code with, and a quote and an item of a list with, which a
    // block could stand in: every text of them.
    const all = textsOf([' ', '\t', '\n', '`', '~', '>', '-', '1', '.', 'a'], 5);
    expect(all).toHaveLength(111_111);
    const opening = /^[ \t`~>-]|```|~~~|^1+\./u;
    const opened = all.filter((text) =>
        inert(text)
            .split('\n')
            .some((line) => opening.test(line)),
    );
    expect(opened).toEqual([]);
});

/**
 * What Markdown opens a block of code with: three of a fence's marks in a row, a tab, or four
 * spaces in a row.
 */
const BLOCKED = /```|~~~|\t| {4}/u;

test("three of a fence's marks in a row are each written after a backslash", () => {
    expect(blockless('```')).toBe('\\`\\`\\`');
    expect(blockless('~~~')).toBe('\\~\\~\\~');
    expect(blockless('`````')).toBe('\\`\\`\\`\\`\\`');
    expect(blockless('a```rust b~~~~c')).toBe('a\\`\\`\\`rust b\\~\\~\\~\\~c');
    // Fewer are a span of code or text struck out, and stay.
    expect(blockless('`a` ``b`` ~~c~~')).toBe('`a` ``b`` ~~c~~');
    // Three that are not one mark in a row open nothing.
    expect(blockless('``~ `~` ~~`')).toBe('``~ `~` ~~`');
    // No other character is counted, however many stand in a row.
    expect(blockless('aaaa **** ---- >>>> \n\n\n\n')).toBe('aaaa **** ---- >>>> \n\n\n\n');
});

test('no line is left indented as a block of code', () => {
    expect(blockless('a\tb')).toBe('a b');
    expect(blockless('\ta')).toBe(' a');
    expect(blockless('   a')).toBe('   a');
    expect(blockless('    a')).toBe('   a');
    expect(blockless('         a')).toBe('   a');
    expect(blockless('a    b  c')).toBe('a   b  c');
    // A tab reaches the column four spaces do, alone or among them.
    expect(blockless('  \t a')).toBe('   a');
    expect(blockless('\t\t\t\ta')).toBe('   a');
    expect(blockless('-\t\ta')).toBe('-  a');
    // Each line is cut for itself, and its end stays.
    expect(blockless('    a\r\n     b\r\tc\n')).toBe('   a\r\n   b\r c\n');
    expect(blockless('')).toBe('');
});

test('nothing of a text made blockless opens a block of code', () => {
    const all = textsOf([' ', '\t', '\n', '`', '~', 'a'], 6);
    expect(all).toHaveLength(55_987);
    // A text that opens none is written as it is, and so is what was written of one that does.
    const wrong = all.filter((text) => {
        const written = blockless(text);
        return (
            BLOCKED.test(written) ||
            (written === text) === BLOCKED.test(text) ||
            blockless(written) !== written
        );
    });
    expect(wrong).toEqual([]);
});

test('a line of ten million spaces is written as three without running out of stack', () => {
    expect(blockless(`a${' '.repeat(quick(10_000_000, 100_000))}b`)).toBe('a   b');
});
