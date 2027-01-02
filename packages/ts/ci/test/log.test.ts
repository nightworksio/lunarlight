// What the vectors do not show of what a job writes to its log, its outputs and its summary: how a
// step's output is refused, said and explained, and the examples the package's docs give.
import { codes } from '@nightworksio/lunarlight-problem';
import { Secret } from '@nightworksio/lunarlight-secret';
import { expect, test } from 'vitest';

import {
    LogLine,
    OUTPUT_KINDS,
    OutputError,
    annotation,
    continuing,
    escapeProperty,
    inert,
    inline,
    masks,
    output,
    summary,
} from '../src/index.ts';
import { carried } from '../src/log.ts';

test('each refused output is said and explained as the crate says it', () => {
    const { NO_OUTPUT: code } = codes('https://acme.example/errors', {
        NO_OUTPUT: { code: 'ACME-2', status: 500, title: 'No output', docs: 'Name it again.' },
    });
    const drawn = "Draw a new delimiter at random, one line long, as the runner's toolkit does.";
    const cases = [
        [
            'name',
            'the name is empty, or holds a line break, `=` or `<`',
            'Name the output with no line break, `=` or `<` in it.',
        ],
        ['delimiter', 'the delimiter is empty, holds a line break, or is in the name', drawn],
        ['delimiter_in_value', 'the delimiter is in the value', drawn],
    ] as const;
    expect(cases.map(([kind]) => kind)).toEqual(OUTPUT_KINDS);
    for (const [kind, says, todo] of cases) {
        const error = new OutputError(kind);
        expect([error.kind, error.name, error.message]).toEqual([kind, 'OutputError', says]);
        expect(JSON.stringify(error.said)).toBe(`{"id":"ci.output.${kind}","arguments":{}}`);
        const problem = error.explain(code);
        expect(problem.code).toBe(code);
        expect(problem.what).toBe("A step's output could not be written.");
        expect(problem.means).toBe('Nothing was written, so no later step reads it.');
        expect(problem.todo).toBe(todo);
        expect(problem.detail).toBe(says);
    }
});

test('an output is refused by the first thing wrong with it', () => {
    expect(output('built', 'yes', 'ghadelimiter_1')).toBe(
        'built<<ghadelimiter_1\nyes\nghadelimiter_1\n',
    );
    for (const [name, value, delimiter, kind] of [
        ['a=b', 'x', 'EOF', 'name'],
        ['a<b', 'x', 'EOF', 'name'],
        ['a\rb', 'x', '', 'name'],
        ['a', 'x', 'E\rOF', 'delimiter'],
        ['EOF1', 'x', 'EOF', 'delimiter'],
        ['a', 'xEOFx', 'EOF', 'delimiter_in_value'],
    ] as const) {
        expect(() => output(name, value, delimiter)).toThrow(expect.objectContaining({ kind }));
    }
});

test('what the docs say is what is written', () => {
    expect(annotation('error', 'it broke', { file: 'a.rs', line: 3 })).toBe(
        '::error file=a.rs,line=3::it broke',
    );
    expect(annotation('notice', 'said')).toBe('::notice::said');
    expect(annotation('warning', 'a\u001b[2J\tb\u202ec', { title: 't\u001b\u200b' })).toBe(
        '::warning title=t::a[2J\tbc',
    );
    expect(escapeProperty('a,b::c%0A\r\nd')).toBe('a%2Cb%3A%3Ac%250A%0D%0Ad');
    expect(inert('ok\n  ::error::forged')).toBe('ok\n  \\::error::forged');
    expect(inert('x ##VsO[task.complete] ##TeamCity[a] ##[b] ##x[')).toBe(
        'x ##VsO [task.complete] ##TeamCity [a] ## [b] ##x[',
    );
    expect(inert('\u001b[1;31m ::x\n\u001b[1x::y\n\u001b[::z')).toBe(
        '\u001b[1;31m \\::x\n\u001b[1x::y\n\u001b[::z',
    );
    expect(inert('\ufeff::a\n\u0085::b\n\u00a0é::c')).toBe('\\::a\n\\::b\n\u00a0é::c');
    expect(continuing(':', ':error::forged')).toBe('\n:error::forged');
    expect(continuing('built ', 'in 3s')).toBe('in 3s');
    const line = new LogLine();
    expect(line.written(':', false)).toBe(':');
    expect(line.written(':error::forged', true)).toBe('\n:error::forged');
    expect(line.written('::x', true)).toBe('\\::x');
    expect(line.written('a\r', false)).toBe('a\r');
    expect(line.written('::y', false)).toBe('\\::y');
    expect(inline('[link](https://evil.example)\n# heading')).toBe(
        '&#91;link&#93;(https&#58;//evil.example)<br>&#35; heading',
    );
    const sections = ['\n### one\n\n- the first\n', '\n### two\n\n- the second\n'];
    const cut = ({ left, total }: { left: number; total: number }): string =>
        `\n${left} of ${total} left out.\n`;
    expect(summary('## checks\n', sections, cut, 50)).toBe(
        '## checks\n\n### one\n\n- the first\n\n1 of 2 left out.\n',
    );
    expect(summary('## checks\n', sections, cut, 5)).toBe('');
    expect(summary('## checks\n', sections, cut)).toHaveLength(55);
});

test('a line written in pieces is written as if all of it were held', () => {
    /** What is written of `texts`, each continuing the whole of the line the ones before leave. */
    const whole = (texts: readonly string[]): string[] => {
        let open = '';
        return texts.map((text) => {
            const written = continuing(open, text);
            const line = written === inert(text) ? open + text : text;
            open = String(line.split(/[\r\n]/).at(-1));
            return written;
        });
    };
    const lines = [
        ['  ', ':', ':x'],
        ['a', '::x'],
        ['a:', ':x'],
        [' \u001b', '[1m::x'],
        ['\u001b[', '1m::x'],
        [' \u001b[1;2', 'm::x'],
        ['\u001b[1K', '::x'],
        ['\u001b[31m ', '::x'],
        ['#', '#[x'],
        ['#', '[x'],
        ['a##', '#', '[x'],
        ['##V\u200bS', 'o[x'],
        ['##teamcity', '[x'],
        ['##vsoa', '[x'],
        ['##v\u017f', 'o[x'],
        ['a:\n', '::x'],
        ['b\r:', ':x\n', '::x'],
    ];
    for (const texts of lines) {
        for (const pieces of [texts, Array.from(texts.join(''))]) {
            const line = new LogLine();
            expect(pieces.map((text) => line.written(text, false))).toEqual(whole(pieces));
        }
    }
});

test('what is held of a line is what its end may become', () => {
    const cases = [
        ['', ''],
        [' \t\u001b[1;31m ', ''],
        [' :', ':'],
        ['::', 'x'],
        [' \u001b', '\u001b'],
        ['\u001b[', '\u001b['],
        [' \u001b[1;2', '\u001b['],
        ['\u001b[1K', 'x'],
        ['\u001b[K1', 'x'],
        ['a', 'x'],
        ['a:', 'x'],
        ['#', 'x#'],
        ['a\u200b###', 'x##'],
        ['##V\u200bS', 'x##VS'],
        ['##vso', 'x##vso'],
        ['##vsoa', 'x'],
        ['##vs #', 'x#'],
        ['\u00e9##teamcit', 'x##teamcit'],
        ['##\u00e9', 'x'],
    ] as const;
    for (const [line, held] of cases) {
        expect(carried(line), JSON.stringify(line)).toBe(held);
    }
});

test('a secret is masked whole and line by line, and white space alone is no mask', () => {
    const shown = (value: string): string[] =>
        masks(new Secret(value)).map((mask) => mask.expose());
    expect(shown('one\r\ntwo\n \nthree\n')).toEqual([
        '::add-mask::one%0D%0Atwo%0A %0Athree%0A',
        '::add-mask::one',
        '::add-mask::two',
        '::add-mask::three',
    ]);
    expect(shown('a%b')).toEqual(['::add-mask::a%25b']);
    expect(shown('\u3000\u0085')).toEqual([]);
    expect(shown('\ufeff')).toEqual(['::add-mask::\ufeff']);
    expect(masks(new Secret('key', 'NAME'))[0]?.name).toBe('NAME');
});

test('www is found in any case and only before a dot', () => {
    expect(inline('WwW.a www.b awww.c')).toBe('WwW&#46;a www&#46;b awww&#46;c');
    expect(inline('www ww.a w.w.w. www')).toBe('www ww.a w.w.w. www');
    expect(inline('éww.')).toBe('éww.');
    expect(inline('a\r\nb\n')).toBe('a<br>b<br>');
});

test('each character Markdown or HTML reads as syntax is written as its reference', () => {
    expect(inline('&<>!#$*:@[\\]_`|~a')).toBe(
        '&amp;&lt;&gt;&#33;&#35;&#36;&#42;&#58;&#64;&#91;&#92;&#92;&#93;&#95;&#96;&#124;&#126;a',
    );
});
