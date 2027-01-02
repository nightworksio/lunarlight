// Answers of the Rust crate that no vector holds: where its parser refuses a text, which this twin,
// a port of that parser, gives as the crate does, and texts whose answers turn on a single step of
// the reader or the editor. Each answer here is the crate's, asked of it as it is asked here.

import { expect, test } from 'vitest';

import type { Fields } from '../../tools/vectors.ts';
import { Mapping, read, YamlError } from '../src/index.ts';
import { answer } from './answer.ts';

/** An input, as a vector holds one, and its answer: the value, or the refusal and where it is. */
type Case = readonly [Fields, unknown];

/** What `input` is answered: its value, or the kind of its refusal and where it is. */
function asked(input: Fields): unknown {
    try {
        return { ok: answer(input) };
    } catch (error) {
        if (error instanceof YamlError) {
            return { error: error.kind, at: error.at, line: error.line };
        }
        throw error;
    }
}

const READ: readonly Case[] = [
    [{ kind: 'read', text: '---\n\r-' }, { ok: [null] }],
    [
        { kind: 'read', text: '!!!' },
        { error: 'syntax', at: 0, line: 1 },
    ],
    [
        { kind: 'read', text: 'r #\r\nw' },
        { error: 'syntax', at: 2, line: 1 },
    ],
    [{ kind: 'read', text: '\u00e9--' }, { ok: '\u00e9--' }],
    [{ kind: 'read', text: '--' }, { ok: '--' }],
    [
        { kind: 'read', text: '&{' },
        { error: 'syntax', at: 0, line: 1 },
    ],
    [
        { kind: 'read', text: '1 #\nw' },
        { error: 'syntax', at: 2, line: 1 },
    ],
    [
        { kind: 'read', text: ': #\nb: [*a\n]' },
        { error: 'syntax', at: 11, line: 3 },
    ],
    [
        { kind: 'read', text: ': \nb' },
        { error: 'syntax', at: 4, line: 2 },
    ],
    [
        { kind: 'read', text: '[}]' },
        { error: 'syntax', at: 2, line: 1 },
    ],
    [
        { kind: 'read', text: '[-' },
        { error: 'syntax', at: 1, line: 1 },
    ],
    [
        { kind: 'read', text: '- \n\t-' },
        { error: 'syntax', at: 4, line: 2 },
    ],
    [
        { kind: 'read', text: 'a\n:\t-' },
        { error: 'syntax', at: 4, line: 2 },
    ],
    [
        { kind: 'read', text: ': 1\n&x,' },
        { error: 'syntax', at: 6, line: 2 },
    ],
    [
        { kind: 'read', text: ': \n&x,' },
        { error: 'syntax', at: 5, line: 2 },
    ],
    [
        { kind: 'read', text: 'b #\n,' },
        { error: 'syntax', at: 2, line: 1 },
    ],
    [
        { kind: 'read', text: '? ?\u0000' },
        { error: 'syntax', at: 3, line: 1 },
    ],
    [
        { kind: 'read', text: '%\u00e9\n[-' },
        { error: 'syntax', at: 4, line: 2 },
    ],
    [
        { kind: 'read', text: '{]1:' },
        { error: 'key', at: 0, line: 1 },
    ],
    [
        { kind: 'read', text: ':\t:' },
        { error: 'syntax', at: 2, line: 1 },
    ],
    [
        { kind: 'read', text: '[: ,: ' },
        { error: 'syntax', at: 6, line: 1 },
    ],
    [{ kind: 'read', text: '["":[]]' }, { ok: [{ '': [] }] }],
    [
        { kind: 'read', text: '[{: {}},: ' },
        { error: 'syntax', at: 10, line: 1 },
    ],
    [
        { kind: 'read', text: '  - \n  >' },
        { error: 'syntax', at: 8, line: 2 },
    ],
    [
        { kind: 'read', text: ':\n\t-' },
        { error: 'syntax', at: 3, line: 2 },
    ],
    [
        { kind: 'read', text: ': - \ni' },
        { error: 'syntax', at: 6, line: 2 },
    ],
    [
        { kind: 'read', text: 'k #\n\nv' },
        { error: 'syntax', at: 5, line: 3 },
    ],
    [{ kind: 'read', text: '?\r' }, { ok: { '': null } }],
    [{ kind: 'read', text: '?' }, { ok: { '': null } }],
    [
        { kind: 'read', text: '[: }' },
        { error: 'syntax', at: 4, line: 1 },
    ],
    [
        { kind: 'read', text: '[:{' },
        { error: 'syntax', at: 1, line: 1 },
    ],
    [
        { kind: 'read', text: 'a: : \ufeff' },
        { error: 'syntax', at: 3, line: 1 },
    ],
    [
        { kind: 'read', text: 'o: :' },
        { error: 'syntax', at: 3, line: 1 },
    ],
    [
        { kind: 'read', text: ':\n{l:\n{' },
        { error: 'syntax', at: 7, line: 3 },
    ],
    [
        { kind: 'read', text: '- &a []\n- [*a]', limits: { depth: 2 } },
        { error: 'too_deep', at: 11, line: 2 },
    ],
    [
        { kind: 'read', text: '%TAG !a_b! tag:x,2000:\n--- !a_b!c d', tags: true },
        { ok: { $tagged: ['!a_b!c', 'd'] } },
    ],
    [
        { kind: 'read', text: '%TAG !z! tag:e.com,2000:\n--- !z!x a', tags: true },
        { ok: { $tagged: ['!z!x', 'a'] } },
    ],
    [{ kind: 'read', text: '!<Z> a', tags: true }, { ok: { $tagged: ['!<Z>', 'a'] } }],
    [
        { kind: 'read', text: 'k: a #c\n\n  b' },
        { error: 'syntax', at: 11, line: 3 },
    ],
    [
        { kind: 'read', text: '- &a []\n- [&b [*a]]\n- [[[*b]]]', limits: { depth: 5 } },
        { error: 'too_deep', at: 25, line: 3 },
    ],
    [
        { kind: 'read', text: '- [[&b [[[]]]]]\n- [[[*b]]]', limits: { depth: 6 } },
        { error: 'too_deep', at: 21, line: 2 },
    ],
    [
        { kind: 'read', text: '%YAML 1.2 \ufeff\n---\na' },
        { error: 'syntax', at: 10, line: 1 },
    ],
    [{ kind: 'read', text: '"a\\\r\n  b"' }, { ok: 'ab' }],
    [
        { kind: 'read', text: '[a{b}]' },
        { error: 'syntax', at: 2, line: 1 },
    ],
    [{ kind: 'read', text: 'a-- ' }, { ok: 'a--' }],
    [{ kind: 'read', text: '--a' }, { ok: '--a' }],
    [
        { kind: 'read', text: '!!a!b x', tags: true },
        { error: 'syntax', at: 0, line: 1 },
    ],
    [{ kind: 'read', text: 'a: "1"\n\rb: 2' }, { ok: { a: '1', b: 2 } }],
    [{ kind: 'read', text: '"a\\\n\n b"' }, { ok: 'a\nb' }],
    [{ kind: 'read', text: '[!t,b]', tags: true }, { ok: [{ $tagged: ['!t', ''] }, 'b'] }],
    [{ kind: 'read', text: '[!t]', tags: true }, { ok: [{ $tagged: ['!t', ''] }] }],
    [{ kind: 'read', text: '{a: !t}', tags: true }, { ok: { a: { $tagged: ['!t', ''] } } }],
    [
        { kind: 'read', text: 'a: 1\nb: 2', limits: { values: 3 } },
        { error: 'too_many', at: 5, line: 2 },
    ],
    [{ kind: 'read', text: '- [1]\n\r- 2' }, { ok: [[1], 2] }],
    [{ kind: 'read', text: '[[[? a : b]]]' }, { ok: [[[{ a: 'b' }]]] }],
    [
        { kind: 'read', text: '%YAML 1.2' },
        { error: 'syntax', at: 9, line: 1 },
    ],
    [
        { kind: 'read', text: '&a !e!x y', tags: true },
        { error: 'syntax', at: 0, line: 1 },
    ],
    [
        { kind: 'read', text: 'a\n\ufeffb' },
        { error: 'syntax', at: 2, line: 2 },
    ],
    [
        { kind: 'read', text: '[ a: },: ,??, :' },
        { error: 'syntax', at: 7, line: 1 },
    ],
    [
        { kind: 'read', text: '!<tag:x%41> a', tags: true },
        { ok: { $tagged: ['!<tag:x%41>', 'a'] } },
    ],
    [
        { kind: 'read', text: '!<%80> a', tags: true },
        { error: 'syntax', at: 0, line: 1 },
    ],
    [{ kind: 'read', text: '!<%C0%80> a', tags: true }, { ok: { $tagged: ['!<%C0%80>', 'a'] } }],
    [{ kind: 'read', text: '!<%C2%80> a', tags: true }, { ok: { $tagged: ['!<%C2%80>', 'a'] } }],
    [
        { kind: 'read', text: '!<%C2%C0> a', tags: true },
        { error: 'syntax', at: 0, line: 1 },
    ],
    [{ kind: 'read', text: '!<%D7%BF> a', tags: true }, { ok: { $tagged: ['!<%D7%BF>', 'a'] } }],
    [
        { kind: 'read', text: '!<%D8%80> a', tags: true },
        { error: 'syntax', at: 0, line: 1 },
    ],
    [
        { kind: 'read', text: '!<%DF%BF> a', tags: true },
        { error: 'syntax', at: 0, line: 1 },
    ],
    [
        { kind: 'read', text: '!<%E2%82%AC> a', tags: true },
        { error: 'syntax', at: 0, line: 1 },
    ],
    [
        { kind: 'read', text: '!<%F0%9F%98%80> a', tags: true },
        { error: 'syntax', at: 0, line: 1 },
    ],
    [
        { kind: 'read', text: '!<%G1> a', tags: true },
        { error: 'syntax', at: 0, line: 1 },
    ],
    [
        { kind: 'read', text: '!<%4> a', tags: true },
        { error: 'syntax', at: 0, line: 1 },
    ],
    [
        { kind: 'read', text: '!<%C3A99> a', tags: true },
        { error: 'syntax', at: 0, line: 1 },
    ],
    [{ kind: 'read', text: '!e%41 a', tags: true }, { ok: { $tagged: ['!e%41', 'a'] } }],
    [
        { kind: 'read', text: '!! a', tags: true },
        { error: 'syntax', at: 0, line: 1 },
    ],
    [{ kind: 'read', text: '! a', tags: true }, { ok: { $tagged: ['!', 'a'] } }],
    [{ kind: 'read', text: '!abc x', tags: true }, { ok: { $tagged: ['!abc', 'x'] } }],
    [
        { kind: 'read', text: '!e! a', tags: true },
        { error: 'syntax', at: 0, line: 1 },
    ],
    [
        { kind: 'read', text: '%TAG !e! tag:x%41\n--- !e!a b', tags: true },
        { ok: { $tagged: ['!e!a', 'b'] } },
    ],
    [
        { kind: 'read', text: '%TAG !e! !x\n--- !e!a b', tags: true },
        { ok: { $tagged: ['!e!a', 'b'] } },
    ],
    [
        { kind: 'read', text: '%TAG !e! %C2%80y\n--- !e!a b', tags: true },
        { ok: { $tagged: ['!e!a', 'b'] } },
    ],
    [
        { kind: 'read', text: '%TAG !e! %80\n--- !e!a b', tags: true },
        { error: 'syntax', at: 0, line: 1 },
    ],
    [{ kind: 'read', text: '%YAML 1.123456789\n---\na', tags: true }, { ok: 'a' }],
    [{ kind: 'read', text: '%YAML 123456789.1\n---\na', tags: true }, { ok: 'a' }],
    [
        { kind: 'read', text: '%YAML 1.2 x', tags: true },
        { error: 'syntax', at: 0, line: 1 },
    ],
    [{ kind: 'read', text: '%FOO  bar  \n---\na', tags: true }, { ok: 'a' }],
    [
        { kind: 'read', text: '%TAG !! tag:x,1:\n--- !!a b', tags: true },
        { ok: { $tagged: ['!!a', 'b'] } },
    ],
    [
        { kind: 'read', text: '%YAML 1.1234567890\n---\na' },
        { error: 'syntax', at: 0, line: 1 },
    ],
    [
        { kind: 'read', text: '2\n\ufeffx' },
        { error: 'syntax', at: 2, line: 2 },
    ],
    [
        { kind: 'read', text: '[? :' },
        { error: 'syntax', at: 4, line: 1 },
    ],
    [
        { kind: 'read', text: '[ a: },- x' },
        { error: 'syntax', at: 7, line: 1 },
    ],
];

const STREAM: readonly Case[] = [
    [
        { kind: 'stream', text: '-\n  :\n  r:\n  g:', limits: { depth: 2, values: 6 } },
        { error: 'too_many', at: 13, line: 4 },
    ],
    [
        { kind: 'stream', text: '%TAG !e! tag:x,2000:\n--- !e!a b\n...\n--- !e!c d', tags: true },
        { error: 'syntax', at: 40, line: 4 },
    ],
];

const EDIT: readonly Case[] = [
    [
        { kind: 'edit', how: 'put', text: ' : :', path: ['new', 'deeper'], value: 'v w' },
        { ok: ' : :\n new:\n   deeper: v w\n' },
    ],
    [{ kind: 'edit', how: 'set', text: '--- #', path: [], value: 'x' }, { ok: '--- x #' }],
    [{ kind: 'edit', how: 'set', text: '-\t|', path: ['0'], value: 'x' }, { ok: '-\t|-\n  x' }],
    [
        { kind: 'edit', how: 'put', text: ': &DEFAULT\n2: *DEFAULT', path: ['new'], value: 'v' },
        { ok: ': &DEFAULT\n2: *DEFAULT\nnew: v\n' },
    ],
    [
        { kind: 'edit', how: 'put', text: '?\r...', path: ['new'], value: 'v' },
        { ok: '?\rnew: v\r...' },
    ],
    [{ kind: 'edit', how: 'put', text: '\r:', path: ['new'], value: 'v' }, { ok: '\r:\rnew: v\r' }],
    [
        { kind: 'edit', how: 'put', text: ': []', path: ['new', 'deeper'], value: 'v w' },
        { ok: ': []\nnew:\n  deeper: v w\n' },
    ],
    [
        {
            kind: 'edit',
            how: 'put',
            text: '"implicit block key": [\n :]',
            path: ['implicit block key', '0', 'new'],
            value: 'v',
        },
        { error: 'flow', at: 25, line: 2 },
    ],
    [
        { kind: 'edit', how: 'put', text: ': :  :', path: ['new', 'deeper'], value: 'v w' },
        { ok: ': :  :\nnew:\n  deeper: v w\n' },
    ],
    [
        { kind: 'edit', how: 'set', text: "quoted: '\\'\n", path: ['quoted'], value: 'x' },
        { ok: "quoted: 'x'\n" },
    ],
    [{ kind: 'edit', how: 'put', text: '\n\r', path: ['new'], value: 'v' }, { ok: '\n\rnew: v\n' }],
    [
        { kind: 'edit', how: 'put', text: 'a:\n :\r:', path: ['a', 'new'], value: 'v' },
        { ok: 'a:\n :\r new: v\n:' },
    ],
    [{ kind: 'edit', how: 'set', text: '- |', path: ['0'], value: null }, { ok: '- null' }],
    [
        { kind: 'edit', how: 'set', text: '---\r', path: [], value: 'x' },
        { error: 'no_path', at: 4, line: 2 },
    ],
    [
        { kind: 'edit', how: 'set', text: '{? foo:,}', path: ['foo'], value: 'x' },
        { ok: '{? foo: x,}' },
    ],
    [{ kind: 'edit', how: 'set', text: ':\r', path: [''], value: 'x' }, { ok: ': x\r' }],
    [
        { kind: 'edit', how: 'set', text: '[: [:]]', path: ['0', '', '0', ''], value: 'x' },
        { ok: '[: [: x]]' },
    ],
    [
        { kind: 'edit', how: 'set', text: '\u00e9::\t', path: ['\u00e9:'], value: 'x' },
        { ok: '\u00e9:: x\t' },
    ],
    [{ kind: 'edit', how: 'set', text: '-\t', path: ['0'], value: 'x' }, { ok: '-\tx' }],
    [
        { kind: 'edit', how: 'set', text: '{x:?}', path: ['x:?'], value: '' },
        { error: 'no_path', at: 4, line: 1 },
    ],
    [{ kind: 'edit', how: 'put', text: '\r', path: ['new'], value: 'v' }, { ok: '\rnew: v\r' }],
    [{ kind: 'edit', how: 'put', text: ':', path: ['new'], value: 'v' }, { ok: ':\nnew: v\n' }],
    [
        { kind: 'edit', how: 'put', text: '-  :', path: ['0', 'new', 'deeper'], value: 'v w' },
        { ok: '-  :\n   new:\n     deeper: v w\n' },
    ],
    [{ kind: 'edit', how: 'set', text: '- #-', path: ['0'], value: 'x' }, { ok: '- x #-' }],
    [
        { kind: 'edit', how: 'put', text: ': \n\r', path: ['new'], value: 'v' },
        { ok: ': \nnew: v\n\r' },
    ],
    [
        { kind: 'edit', how: 'put', text: 'a:\n : \r:', path: ['a', 'new'], value: 'v' },
        { ok: 'a:\n : \r new: v\n:' },
    ],
    [
        { kind: 'edit', how: 'put', text: '? \r...', path: ['new'], value: 'v' },
        { ok: '? \rnew: v\r...' },
    ],
    [
        { kind: 'edit', how: 'set', text: 'k: a\n  b\n', path: ['k'], value: 'a b' },
        { ok: 'k: a\n  b\n' },
    ],
    [
        { kind: 'edit', how: 'put', text: '# c', path: [], value: 'v' },
        { error: 'empty', at: 3, line: 1 },
    ],
    [{ kind: 'edit', how: 'set', text: 'x', path: [], value: 'a,b' }, { ok: 'a,b' }],
    [
        { kind: 'edit', how: 'put', text: 'a: 1\n', path: ['b'], value: 'c,d' },
        { ok: 'a: 1\nb: c,d\n' },
    ],
    [
        { kind: 'edit', how: 'set', text: 'a: |', path: ['a'], value: 'x\n\n' },
        { ok: 'a: |+\n  x\n\n' },
    ],
    [
        { kind: 'edit', how: 'set', text: 'a: |\r  x\rb: 1\r', path: ['a'], value: 'y' },
        { ok: 'a: |-\r  y\rb: 1\r' },
    ],
    [
        { kind: 'edit', how: 'set', text: 'a: |\n  x\n\nb: 1\n', path: ['a'], value: '' },
        { ok: 'a: |-\n\nb: 1\n' },
    ],
    [
        { kind: 'edit', how: 'put', text: 'a: 1\n', path: ['b,c'], value: 'x' },
        { ok: 'a: 1\nb,c: x\n' },
    ],
    [{ kind: 'edit', how: 'set', text: 'a: b\n', path: ['a'], value: 'x...' }, { ok: 'a: x...\n' }],
];

const NODE: readonly Case[] = [
    [
        { kind: 'node', text: 'a: &x\t!t ""', path: ['a'], tags: true },
        { ok: { at: 3, text_at: 9, style: 'double', tag: '!t' } },
    ],
    [
        { kind: 'node', text: 'a: &x #c\r  "v"\rb: 1', path: ['a'] },
        { ok: { at: 3, text_at: 11, style: 'double', tag: null } },
    ],
    [
        { kind: 'node', text: 'a: &<x !t\nb: 1', path: ['a'], tags: true },
        { ok: { at: 3, text_at: 9, style: 'plain', tag: '!t' } },
    ],
    [
        { kind: 'node', text: 'a: &x\n\n  #c\n  ""', path: ['a'] },
        { ok: { at: 3, text_at: 14, style: 'double', tag: null } },
    ],
];

test.each([
    ['text', READ],
    ['stream', STREAM],
    ['edit', EDIT],
    ['value placed', NODE],
] as const)('answers each %s as the crate does', (_, cases) => {
    expect(cases.map(([input]) => [input, asked(input)])).toStrictEqual(cases);
});

test('places a key past a character of two bytes, or of three, as the crate does', () => {
    for (const [text, at, length] of [
        ['\u0080: 1\nb: 2', 6, 3],
        ['߿: 1\nb: 2', 6, 3],
        ['ࠀ: 1\nb: 2', 7, 3],
    ] as const) {
        const document = read(text);
        const held = document.root().value();
        expect(held).toBeInstanceOf(Mapping);
        const keys = (held as Mapping).members().map(([key]) => key.at);
        expect([keys, document.length]).toStrictEqual([[0, at], length]);
    }
});
