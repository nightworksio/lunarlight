import { describe, expect, test } from 'vitest';

import {
    insertAt,
    Limits,
    Options,
    push,
    read,
    type Reason,
    removeAt,
    YamlError,
} from '../src/index.ts';

const steps = (path: string): string[] => (path === '' ? [] : path.split('.'));

/** The refusal `edit` ends in. */
function refused(edit: () => unknown): YamlError {
    try {
        edit();
    } catch (error) {
        if (error instanceof YamlError) {
            return error;
        }
        throw error;
    }
    throw new Error('the edit was made');
}

// The rows are the cases of `vectors/yaml/edit/`, by their names.

describe('an item pushed is written after the last', () => {
    test.each([
        [
            'block/after-the-last',
            'hosts:\n  # First.\n  - a # one\n  # Second.\n  - b\n\n  # Third.\n  - c\nport: 80\n',
            'hosts',
            'new',
            'hosts:\n  # First.\n  - a # one\n  # Second.\n  - b\n\n  # Third.\n  - c\n  - new\nport: 80\n',
        ],
        [
            'indentless/last',
            'a:\n- x\n  # more of x\n- y\nb: 1\n',
            'a',
            'n',
            'a:\n- x\n  # more of x\n- y\n- n\nb: 1\n',
        ],
        ['block/a-text-with-no-line-end', 'a:\n  - x', 'a', 'y', 'a:\n  - x\n  - y\n'],
        ['block/a-comment-with-no-line-end', '- a\n  # c', '', 'y', '- a\n  # c\n- y\n'],
        [
            'block/before-a-less-indented-comment',
            'a:\n  - x\n# c\nb: 1\n',
            'a',
            'y',
            'a:\n  - x\n  - y\n# c\nb: 1\n',
        ],
        ['nested/last', '- - a\n  - b\n- c\n', '0', 'n', '- - a\n  - b\n  - n\n- c\n'],
        ['block-scalar/after-one-that-keeps', '- |+\n  x\n\n', '', 'y', '- |+\n  x\n\n- y\n'],
        [
            'line-ends/crlf-last',
            'a:\r\n  - x\r\n  - y\r\nb: 1\r\n',
            'a',
            'n',
            'a:\r\n  - x\r\n  - y\r\n  - n\r\nb: 1\r\n',
        ],
        [
            'line-ends/crlf-in-brackets',
            'a: [\r\n  x\r\n]\r\n',
            'a',
            'n',
            'a: [\r\n  x,\r\n  n\r\n]\r\n',
        ],
        ['flow/last', 'a: [x, y, z]\n', 'a', 'n', 'a: [x, y, z, n]\n'],
        ['flow/empty', 'a: []\n', 'a', 'n', 'a: [n]\n'],
        ['flow/empty-with-white-space', 'a: [\n  ]\n', 'a', 'n', 'a: [n]\n'],
        ['flow/empty-with-a-comment', 'a: [ # c\n  ]\n', 'a', 'n', 'a: [ # c\n  n]\n'],
        ['flow/before-white-space', 'a: [ x ]\n', 'a', 'n', 'a: [ x, n ]\n'],
        ['flow/after-a-comma', 'a: [x, ]\n', 'a', 'n', 'a: [x, n, ]\n'],
        [
            'flow-lines/last-with-a-comment',
            'a: [\n  x, # one\n  # two\n  y,\n  z # three\n]\nb: 1\n',
            'a',
            'n',
            'a: [\n  x, # one\n  # two\n  y,\n  z, # three\n  n\n]\nb: 1\n',
        ],
        [
            'flow-lines/after-a-comma',
            'a: [\n  x,\n  y, # last\n  # end\n]\n',
            'a',
            'n',
            'a: [\n  x,\n  y, # last\n  n,\n  # end\n]\n',
        ],
        [
            'flow-lines/before-the-bracket-on-its-line',
            'a: [\n  x,\n  y]\n',
            'a',
            'n',
            'a: [\n  x,\n  y, n]\n',
        ],
        [
            'flow-lines/not-alone-on-its-line',
            'a: [x, y # c\n  ]\n',
            'a',
            'n',
            'a: [x, y, n # c\n  ]\n',
        ],
        [
            'flow/after-an-alias',
            'z: &z 1\na: [{k: v}, [1, 2], p: q, \'r\', "s"  , *z]\n',
            'a',
            'n',
            'z: &z 1\na: [{k: v}, [1, 2], p: q, \'r\', "s"  , *z, n]\n',
        ],
        ['indentless/after-brackets', 'a:\n- [x]\n', 'a', 'n', 'a:\n- [x]\n- n\n'],
        ['flow/in-an-indentless-item', 'a:\n- [x]\n', 'a.0', 'n', 'a:\n- [x, n]\n'],
        ['block/before-the-document-ends', '---\n- a\n...\n', '', 'n', '---\n- a\n- n\n...\n'],
        [
            'block/after-quotes-and-a-comment',
            '- \'a\' # c\n- "b" # d\n',
            '',
            'n',
            '- \'a\' # c\n- "b" # d\n- n\n',
        ],
        [
            'block/not-ascii',
            '\u540d:\n  - \u00e9 # \u00e9\n\u524d: 1\n',
            '\u540d',
            '\u540d',
            '\u540d:\n  - \u00e9 # \u00e9\n  - \u540d\n\u524d: 1\n',
        ],
        ['block/of-a-key-a-value-says-too', 'a: b\nb: [1]\n', 'b', 2n, 'a: b\nb: [1, 2]\n'],
        ['value/a-colon', '- a\n', '', 'a: b', "- a\n- 'a: b'\n"],
        ['value/a-colon-in-brackets', '[a]\n', '', 'a: b', "[a, 'a: b']\n"],
        ['value/a-dash', '- a\n', '', '- x', "- a\n- '- x'\n"],
        ['value/a-dash-in-brackets', '[a]\n', '', '- x', "[a, '- x']\n"],
        ['value/empty', '- a\n', '', '', "- a\n- ''\n"],
        ['value/empty-in-brackets', '[a]\n', '', '', "[a, '']\n"],
        ['value/a-number', '- a\n', '', '1', "- a\n- '1'\n"],
        ['value/a-number-in-brackets', '[a]\n', '', '1', "[a, '1']\n"],
        ['value/a-comment', '- a\n', '', 'x # y', "- a\n- 'x # y'\n"],
        ['value/a-comment-in-brackets', '[a]\n', '', 'x # y', "[a, 'x # y']\n"],
        ['value/lines', '- a\n', '', 'l1\nl2', '- a\n- "l1\\nl2"\n'],
        ['value/lines-in-brackets', '[a]\n', '', 'l1\nl2', '[a, "l1\\nl2"]\n'],
        ['value/a-quote', '- a\n', '', "'q'", "- a\n- '''q'''\n"],
        ['value/a-quote-in-brackets', '[a]\n', '', "'q'", "[a, '''q''']\n"],
        ['value/a-comma', '- a\n', '', 'a, b', '- a\n- a, b\n'],
        ['value/a-comma-in-brackets', '[a]\n', '', 'a, b', "[a, 'a, b']\n"],
        ['value/brackets', '- a\n', '', '[a]', "- a\n- '[a]'\n"],
        ['value/brackets-in-brackets', '[a]\n', '', '[a]', "[a, '[a]']\n"],
        ['value/null', '- a\n', '', null, '- a\n- null\n'],
        ['value/null-in-brackets', '[a]\n', '', null, '[a, null]\n'],
        ['value/a-boolean', '- a\n', '', true, '- a\n- true\n'],
        ['value/a-boolean-in-brackets', '[a]\n', '', true, '[a, true]\n'],
        ['value/an-integer', '- a\n', '', 7n, '- a\n- 7\n'],
        ['value/an-integer-in-brackets', '[a]\n', '', 7n, '[a, 7]\n'],
        [
            'flow-lines/tabs',
            'a: [\n  x,\t# c\n  \ty\t\n]\n',
            'a',
            'n',
            'a: [\n  x,\t# c\n  \ty,\t\n  \tn\n]\n',
        ],
    ] as const)('%s', (_, text, path, value, written) => {
        expect(push(text, steps(path), value)).toBe(written);
    });
});

describe('an item inserted is written before the one at its index', () => {
    test.each([
        [
            'block/first',
            'hosts:\n  # First.\n  - a # one\n  # Second.\n  - b\n\n  # Third.\n  - c\nport: 80\n',
            'hosts',
            0,
            'new',
            'hosts:\n  - new\n  # First.\n  - a # one\n  # Second.\n  - b\n\n  # Third.\n  - c\nport: 80\n',
        ],
        [
            'block/between',
            'hosts:\n  # First.\n  - a # one\n  # Second.\n  - b\n\n  # Third.\n  - c\nport: 80\n',
            'hosts',
            1,
            'new',
            'hosts:\n  # First.\n  - a # one\n  - new\n  # Second.\n  - b\n\n  # Third.\n  - c\nport: 80\n',
        ],
        [
            'block/before-a-blank-line',
            'hosts:\n  # First.\n  - a # one\n  # Second.\n  - b\n\n  # Third.\n  - c\nport: 80\n',
            'hosts',
            2,
            'new',
            'hosts:\n  # First.\n  - a # one\n  # Second.\n  - b\n  - new\n\n  # Third.\n  - c\nport: 80\n',
        ],
        [
            'block/at-the-end',
            'hosts:\n  # First.\n  - a # one\n  # Second.\n  - b\n\n  # Third.\n  - c\nport: 80\n',
            'hosts',
            3,
            'new',
            'hosts:\n  # First.\n  - a # one\n  # Second.\n  - b\n\n  # Third.\n  - c\n  - new\nport: 80\n',
        ],
        [
            'indentless/first',
            'a:\n- x\n  # more of x\n- y\nb: 1\n',
            'a',
            0,
            'n',
            'a:\n- n\n- x\n  # more of x\n- y\nb: 1\n',
        ],
        [
            'indentless/after-the-comment-of-the-one-before',
            'a:\n- x\n  # more of x\n- y\nb: 1\n',
            'a',
            1,
            'n',
            'a:\n- x\n  # more of x\n- n\n- y\nb: 1\n',
        ],
        ['nested/first', '- - a\n  - b\n- c\n', '0', 0, 'n', '- - n\n  - a\n  - b\n- c\n'],
        ['nested/after-one', '- - a\n  - b\n- c\n', '', 1, 'n', '- - a\n  - b\n- n\n- c\n'],
        [
            'block-scalar/before-one',
            '- |\n  one\n\n  two\n\n- >-\n  f\n- |+\n  k\n\n- end\n',
            '',
            0,
            'n',
            '- n\n- |\n  one\n\n  two\n\n- >-\n  f\n- |+\n  k\n\n- end\n',
        ],
        [
            'block-scalar/after-a-literal',
            '- |\n  one\n\n  two\n\n- >-\n  f\n- |+\n  k\n\n- end\n',
            '',
            1,
            'n',
            '- |\n  one\n\n  two\n\n- n\n- >-\n  f\n- |+\n  k\n\n- end\n',
        ],
        [
            'block-scalar/after-a-folded',
            '- |\n  one\n\n  two\n\n- >-\n  f\n- |+\n  k\n\n- end\n',
            '',
            2,
            'n',
            '- |\n  one\n\n  two\n\n- >-\n  f\n- n\n- |+\n  k\n\n- end\n',
        ],
        [
            'block-scalar/after-one-that-keeps',
            '- |\n  one\n\n  two\n\n- >-\n  f\n- |+\n  k\n\n- end\n',
            '',
            3,
            'n',
            '- |\n  one\n\n  two\n\n- >-\n  f\n- |+\n  k\n\n- n\n- end\n',
        ],
        [
            'line-ends/crlf-first',
            'a:\r\n  - x\r\n  - y\r\nb: 1\r\n',
            'a',
            0,
            'n',
            'a:\r\n  - n\r\n  - x\r\n  - y\r\nb: 1\r\n',
        ],
        [
            'line-ends/crlf-between',
            'a:\r\n  - x\r\n  - y\r\nb: 1\r\n',
            'a',
            1,
            'n',
            'a:\r\n  - x\r\n  - n\r\n  - y\r\nb: 1\r\n',
        ],
        [
            'line-ends/return-alone',
            'a:\r  - x\r    # c\r  - y\r',
            'a',
            1,
            'n',
            'a:\r  - x\r    # c\r  - n\r  - y\r',
        ],
        [
            'nothing/before-one',
            '-\n- a:\n- \n-   # c\n- z\n',
            '',
            0,
            'n',
            '- n\n-\n- a:\n- \n-   # c\n- z\n',
        ],
        [
            'nothing/after-one',
            '-\n- a:\n- \n-   # c\n- z\n',
            '',
            1,
            'n',
            '-\n- n\n- a:\n- \n-   # c\n- z\n',
        ],
        [
            'nothing/after-a-key-of-nothing',
            '-\n- a:\n- \n-   # c\n- z\n',
            '',
            2,
            'n',
            '-\n- a:\n- n\n- \n-   # c\n- z\n',
        ],
        [
            'nothing/after-one-with-a-comment',
            '-\n- a:\n- \n-   # c\n- z\n',
            '',
            4,
            'n',
            '-\n- a:\n- \n-   # c\n- n\n- z\n',
        ],
        [
            'mapping/after-one',
            '- a:\n  b: 2\n-\n  # in\n  c\n',
            '',
            1,
            'n',
            '- a:\n  b: 2\n- n\n-\n  # in\n  c\n',
        ],
        ['flow/first', 'a: [x, y, z]\n', 'a', 0, 'n', 'a: [n, x, y, z]\n'],
        ['flow/between', 'a: [x, y, z]\n', 'a', 1, 'n', 'a: [x, n, y, z]\n'],
        [
            'flow-lines/first',
            'a: [\n  x, # one\n  # two\n  y,\n  z # three\n]\nb: 1\n',
            'a',
            0,
            'n',
            'a: [\n  n,\n  x, # one\n  # two\n  y,\n  z # three\n]\nb: 1\n',
        ],
        [
            'flow-lines/below-a-comment',
            'a: [\n  x, # one\n  # two\n  y,\n  z # three\n]\nb: 1\n',
            'a',
            1,
            'n',
            'a: [\n  x, # one\n  # two\n  n,\n  y,\n  z # three\n]\nb: 1\n',
        ],
        [
            'flow/before-a-pair',
            'z: &z 1\na: [{k: v}, [1, 2], p: q, \'r\', "s"  , *z]\n',
            'a',
            2,
            'n',
            'z: &z 1\na: [{k: v}, [1, 2], n, p: q, \'r\', "s"  , *z]\n',
        ],
        [
            'flow/before-an-alias',
            'z: &z 1\na: [{k: v}, [1, 2], p: q, \'r\', "s"  , *z]\n',
            'a',
            5,
            'n',
            'z: &z 1\na: [{k: v}, [1, 2], p: q, \'r\', "s"  , n, *z]\n',
        ],
        [
            'flow/of-a-flow',
            'z: &z 1\na: [{k: v}, [1, 2], p: q, \'r\', "s"  , *z]\n',
            'a.1',
            1,
            3n,
            'z: &z 1\na: [{k: v}, [1, 3, 2], p: q, \'r\', "s"  , *z]\n',
        ],
        [
            'flow/before-an-anchor',
            'a: &s\n  - x\nb: *s\nc: [&k x, y]\nd:\n  - {e: &f 1}\n',
            'c',
            0,
            'n',
            'a: &s\n  - x\nb: *s\nc: [n, &k x, y]\nd:\n  - {e: &f 1}\n',
        ],
        ['explicit/first', '? k\n: - x\n  - y\n', 'k', 0, 'n', '? k\n: - n\n  - x\n  - y\n'],
        ['block/after-a-byte-order-mark', '\ufeff- a\n', '', 0, 'n', '\ufeff- n\n- a\n'],
        [
            'block/above-its-comment-and-below-another',
            '\ufeff# h\n\n# a\n- a\n',
            '',
            0,
            'n',
            '\ufeff# h\n\n- n\n# a\n- a\n',
        ],
        [
            'block/above-a-comment-after-a-mark',
            '\ufeff# h\n- a\n',
            '',
            0,
            'n',
            '\ufeff- n\n# h\n- a\n',
        ],
        ['block/after-the-document-starts', '---\n- a\n...\n', '', 0, 'n', '---\n- n\n- a\n...\n'],
        [
            'block-scalar/after-a-folded-and-a-blank-line',
            '- >-\n  f\n\n- b\n',
            '',
            1,
            'n',
            '- >-\n  f\n\n- n\n- b\n',
        ],
        [
            'explicit/after-a-colon-on-its-line',
            '- ? a\n  :\n- b\n',
            '',
            1,
            'n',
            '- ? a\n  :\n- n\n- b\n',
        ],
        [
            'line-ends/crlf-above-a-comment',
            'a:\r\n  # c\r\n  - x\r\n',
            'a',
            0,
            'n',
            'a:\r\n  - n\r\n  # c\r\n  - x\r\n',
        ],
        [
            'line-ends/return-alone-above-a-comment',
            'a:\r  # c\r  - x\r',
            'a',
            0,
            'n',
            'a:\r  - n\r  # c\r  - x\r',
        ],
        [
            'block/first-below-a-key-with-a-comment',
            'a: # why\n  - x\n',
            'a',
            0,
            'n',
            'a: # why\n  - n\n  - x\n',
        ],
        [
            'block/first-below-the-mark-of-the-document',
            '# c\n---\n- a\n',
            '',
            0,
            'n',
            '# c\n---\n- n\n- a\n',
        ],
        [
            'flow-lines/tabs',
            'a: [\n  x,\t# c\n  \ty\t\n]\n',
            'a',
            1,
            'n',
            'a: [\n  x,\t# c\n  \tn,\n  \ty\t\n]\n',
        ],
    ] as const)('%s', (_, text, path, index, value, written) => {
        expect(insertAt(text, steps(path), index, value)).toBe(written);
    });
});

describe('an item removed takes its own lines and no other', () => {
    test.each([
        [
            'block/first',
            'hosts:\n  # First.\n  - a # one\n  # Second.\n  - b\n\n  # Third.\n  - c\nport: 80\n',
            'hosts',
            0,
            'hosts:\n  # First.\n  # Second.\n  - b\n\n  # Third.\n  - c\nport: 80\n',
        ],
        [
            'block/between',
            'hosts:\n  # First.\n  - a # one\n  # Second.\n  - b\n\n  # Third.\n  - c\nport: 80\n',
            'hosts',
            1,
            'hosts:\n  # First.\n  - a # one\n  # Second.\n\n  # Third.\n  - c\nport: 80\n',
        ],
        [
            'block/last',
            'hosts:\n  # First.\n  - a # one\n  # Second.\n  - b\n\n  # Third.\n  - c\nport: 80\n',
            'hosts',
            2,
            'hosts:\n  # First.\n  - a # one\n  # Second.\n  - b\n\n  # Third.\nport: 80\n',
        ],
        [
            'indentless/first',
            'a:\n- x\n  # more of x\n- y\nb: 1\n',
            'a',
            0,
            'a:\n  # more of x\n- y\nb: 1\n',
        ],
        [
            'indentless/last',
            'a:\n- x\n  # more of x\n- y\nb: 1\n',
            'a',
            1,
            'a:\n- x\n  # more of x\nb: 1\n',
        ],
        ['only/indentless', 'a:\n- x\nb: 1\n', 'a', 0, 'a: []\nb: 1\n'],
        [
            'only/with-comments-around',
            'a: # why\n  # x\n  - x # own\n  # after\nb: 1\n',
            'a',
            0,
            'a: [] # why\n  # x\n  # after\nb: 1\n',
        ],
        ['only/of-the-document', '# h\n- x # own\n', '', 0, '# h\n[]\n'],
        ['only/of-an-item', '- - a\n', '0', 0, '- []\n'],
        ['only/at-the-end-of-a-text-with-no-line-end', 'a:\n  - x', 'a', 0, 'a: []\n'],
        ['only/on-a-line-below-its-item', '-\n  - x\n- y\n', '0', 0, '-\n  []\n- y\n'],
        ['nested/first', '- - a\n  - b\n- c\n', '0', 0, '- - b\n- c\n'],
        ['nested/last', '- - a\n  - b\n- c\n', '0', 1, '- - a\n- c\n'],
        ['nested/whole', '- - a\n  - b\n- c\n', '', 0, '- c\n'],
        ['nested/after-one-that-ends-in-nothing', '- - a\n  -\n- b\n', '', 1, '- - a\n  -\n'],
        ['nested/first-over-a-blank-line', '- - a # own\n\n  - b\n', '0', 0, '- - b\n'],
        [
            'block-scalar/literal',
            '- |\n  one\n\n  two\n\n- >-\n  f\n- |+\n  k\n\n- end\n',
            '',
            0,
            '\n- >-\n  f\n- |+\n  k\n\n- end\n',
        ],
        [
            'block-scalar/folded',
            '- |\n  one\n\n  two\n\n- >-\n  f\n- |+\n  k\n\n- end\n',
            '',
            1,
            '- |\n  one\n\n  two\n\n- |+\n  k\n\n- end\n',
        ],
        [
            'block-scalar/one-that-keeps',
            '- |\n  one\n\n  two\n\n- >-\n  f\n- |+\n  k\n\n- end\n',
            '',
            2,
            '- |\n  one\n\n  two\n\n- >-\n  f\n\n- end\n',
        ],
        [
            'block-scalar/after-one-that-keeps',
            '- |\n  one\n\n  two\n\n- >-\n  f\n- |+\n  k\n\n- end\n',
            '',
            3,
            '- |\n  one\n\n  two\n\n- >-\n  f\n- |+\n  k\n\n',
        ],
        [
            'block-scalar/last-of-a-mapping',
            'a:\n  - x\n  # c\n  - |\n    y\n\nb: 1\n',
            'a',
            1,
            'a:\n  - x\n  # c\n\nb: 1\n',
        ],
        ['line-ends/crlf', 'a:\r\n  - x\r\n  - y\r\nb: 1\r\n', 'a', 0, 'a:\r\n  - y\r\nb: 1\r\n'],
        ['line-ends/crlf-only', 'a:\r\n  - x\r\n', 'a', 0, 'a: []\r\n'],
        ['line-ends/return-alone', 'a:\r  - x\r    # c\r  - y\r', 'a', 0, 'a:\r    # c\r  - y\r'],
        ['nothing/one', '-\n- a:\n- \n-   # c\n- z\n', '', 0, '- a:\n- \n-   # c\n- z\n'],
        ['nothing/a-key-of-nothing', '-\n- a:\n- \n-   # c\n- z\n', '', 1, '-\n- \n-   # c\n- z\n'],
        ['nothing/one-with-a-comment', '-\n- a:\n- \n-   # c\n- z\n', '', 3, '-\n- a:\n- \n- z\n'],
        [
            'mapping/with-a-comment-in-it',
            '- a: 1\n  # in\n  b: 2\n-\n  # in\n  c\n',
            '',
            0,
            '-\n  # in\n  c\n',
        ],
        [
            'mapping/below-its-dash',
            '- a: 1\n  # in\n  b: 2\n-\n  # in\n  c\n',
            '',
            1,
            '- a: 1\n  # in\n  b: 2\n',
        ],
        ['flow/first', 'a: [x, y, z]\n', 'a', 0, 'a: [y, z]\n'],
        ['flow/between', 'a: [x, y, z]\n', 'a', 1, 'a: [x, z]\n'],
        ['flow/last', 'a: [x, y, z]\n', 'a', 2, 'a: [x, y]\n'],
        ['only/in-brackets', 'a: [ x ]\n', 'a', 0, 'a: []\n'],
        ['only/in-brackets-with-its-comma', 'a: [ x, ]\n', 'a', 0, 'a: []\n'],
        ['only/on-a-line-in-brackets', 'a: [\n  x # c\n]\n', 'a', 0, 'a: []\n'],
        [
            'only/above-a-comment-in-brackets',
            'a: [\n  x # c\n  # d\n  ]\n',
            'a',
            0,
            'a: [\n  # d\n  ]\n',
        ],
        ['only/in-brackets-before-a-comment', 'a: [ x\n  # c\n  ]\n', 'a', 0, 'a: [\n  # c\n  ]\n'],
        ['flow/last-with-its-comma', 'a: [x, y, ]\n', 'a', 1, 'a: [x, ]\n'],
        [
            'flow-lines/first',
            'a: [\n  x, # one\n  # two\n  y,\n  z # three\n]\nb: 1\n',
            'a',
            0,
            'a: [\n  # two\n  y,\n  z # three\n]\nb: 1\n',
        ],
        [
            'flow-lines/between',
            'a: [\n  x, # one\n  # two\n  y,\n  z # three\n]\nb: 1\n',
            'a',
            1,
            'a: [\n  x, # one\n  # two\n  z # three\n]\nb: 1\n',
        ],
        [
            'flow-lines/last',
            'a: [\n  x, # one\n  # two\n  y,\n  z # three\n]\nb: 1\n',
            'a',
            2,
            'a: [\n  x, # one\n  # two\n  y\n]\nb: 1\n',
        ],
        [
            'flow-lines/last-with-its-comma',
            'a: [\n  x,\n  y, # last\n  # end\n]\n',
            'a',
            1,
            'a: [\n  x,\n  # end\n]\n',
        ],
        ['flow-lines/before-the-bracket-on-its-line', 'a: [\n  x,\n  y]\n', 'a', 1, 'a: [\n  x]\n'],
        ['flow-lines/last-below-a-comment', 'a: [x, # c\n  y]\n', 'a', 1, 'a: [x # c\n  ]\n'],
        ['flow-lines/first-before-a-comment', 'a: [x, # c\n  y]\n', 'a', 0, 'a: [ # c\n  y]\n'],
        [
            'flow-lines/between-before-a-comment',
            'a: [x, y, # c\n  z]\n',
            'a',
            1,
            'a: [x, # c\n  z]\n',
        ],
        ['flow-lines/first-before-a-line', 'a: [x,\n    y]\n', 'a', 0, 'a: [y]\n'],
        [
            'flow/a-mapping',
            'z: &z 1\na: [{k: v}, [1, 2], p: q, \'r\', "s"  , *z]\n',
            'a',
            0,
            'z: &z 1\na: [[1, 2], p: q, \'r\', "s"  , *z]\n',
        ],
        [
            'flow/a-sequence',
            'z: &z 1\na: [{k: v}, [1, 2], p: q, \'r\', "s"  , *z]\n',
            'a',
            1,
            'z: &z 1\na: [{k: v}, p: q, \'r\', "s"  , *z]\n',
        ],
        [
            'flow/a-pair',
            'z: &z 1\na: [{k: v}, [1, 2], p: q, \'r\', "s"  , *z]\n',
            'a',
            2,
            'z: &z 1\na: [{k: v}, [1, 2], \'r\', "s"  , *z]\n',
        ],
        [
            'flow/a-quoted-text',
            'z: &z 1\na: [{k: v}, [1, 2], p: q, \'r\', "s"  , *z]\n',
            'a',
            4,
            "z: &z 1\na: [{k: v}, [1, 2], p: q, 'r', *z]\n",
        ],
        [
            'flow/an-alias',
            'z: &z 1\na: [{k: v}, [1, 2], p: q, \'r\', "s"  , *z]\n',
            'a',
            5,
            'z: &z 1\na: [{k: v}, [1, 2], p: q, \'r\', "s"  ]\n',
        ],
        [
            'flow/beside-an-anchor',
            'a: &s\n  - x\nb: *s\nc: [&k x, y]\nd:\n  - {e: &f 1}\n',
            'c',
            1,
            'a: &s\n  - x\nb: *s\nc: [&k x]\nd:\n  - {e: &f 1}\n',
        ],
        ['explicit/first', '? k\n: - x\n  - y\n', 'k', 0, '? k\n: - y\n'],
        ['explicit/only', '? k\n: - x\n', 'k', 0, '? k\n: []\n'],
        ['block/after-a-byte-order-mark', '\ufeff- a\n- b\n', '', 0, '\ufeff- b\n'],
        ['flow-lines/first-after-white-space', 'a: [ x, # c\n  y]\n', 'a', 0, 'a: [ # c\n  y]\n'],
        ['flow/beside-an-empty-text', "a: ['', y]\n", 'a', 1, "a: ['']\n"],
        ['flow/beside-an-anchor-alone', 'a: [&k , y]\n', 'a', 1, 'a: [&k ]\n'],
        ['explicit/with-a-colon-on-its-line', '- ? a\n  :\n- b\n', '', 0, '- b\n'],
        ['nested/first-of-three', '- - a\n  - b\n  - c\n', '0', 0, '- - b\n  - c\n'],
        ['only/of-a-text-with-no-line-end', '- x', '', 0, '[]'],
        ['only/before-its-line-end', '- x\r\n', '', 0, '[]\r\n'],
        ['flow-lines/tabs-first', 'a: [\n  x,\t# c\n  \ty\t\n]\n', 'a', 0, 'a: [\n  \ty\t\n]\n'],
        ['flow-lines/tabs-last', 'a: [\n  x,\t# c\n  \ty\t\n]\n', 'a', 1, 'a: [\n  x\t# c\n]\n'],
    ] as const)('%s', (_, text, path, index, written) => {
        expect(removeAt(text, steps(path), index)).toBe(written);
    });
});

test('an edit that would change another value is refused, at the sequence', () => {
    for (const [text, path, index, at] of [
        // A comment the block above would read as a line of its own, and a blank line.
        ['a:\n  - |\n    x\n  - y\n      # c\n', 'a', 1, 5],
        ['- |+\n  x\n\n- y\n\n', '', 1, 0],
        // A comment that is not the item's, and has nowhere to stay.
        ['- - a\n  # c\n  - b\n', '0', 0, 2],
        // A bracket no deeper than its key, which closes no collection that holds no plain text.
        ['a: [\n  x\n  # d\n]\n', 'a', 0, 3],
        // An item of marks alone, whose end is not found.
        ['- ?\n  :\n- c\n', '', 0, 0],
    ] as const) {
        const { kind, at: place } = refused(() => removeAt(text, steps(path), index));
        expect([kind, place], text).toEqual(['layout', at]);
    }
    const { kind, message } = refused(() => push('- ?\n  :\n- c\n', [], 'x'));
    expect(kind).toBe('layout');
    expect(message).toBe('line 1: the item cannot be added or taken out with the rest as it is');
});

test('a path to no sequence is refused by why and where', () => {
    for (const [text, path, reason, at] of [
        ['a: 1\n', 'a', 'mismatch', 3],
        ['a: 1\n', 'a.b', 'mismatch', 3],
        ['a: &x 1\n', 'a.b', 'mismatch', 3],
        ['x: 0\na: {b: 1}\n', 'a', 'mismatch', 8],
        ['x: 0\na: {b: 1}\n', 'a.c', 'no_path', 8],
        ['a: [[1]]\n', 'a.1', 'no_path', 3],
        ['a: [[1]]\n', 'a.b', 'mismatch', 3],
        ['a: &s [1]\nb: *s\n', 'a', 'shared', 3],
        ['a: &s [1]\nb: *s\n', 'b', 'shared', 13],
        ['a: &s [1]\nb: *s\n', 'b.0', 'shared', 13],
        ['a: &s [[1]]\n', 'a.0', 'shared', 3],
        ['\u00e9: &s {b: [1]}\n', '\u00e9.b', 'shared', 4],
        ['# none\n', '', 'empty', 7],
    ] as const satisfies readonly (readonly [string, string, Reason, number])[]) {
        const { kind, at: place } = refused(() => push(text, steps(path), null));
        expect([kind, place], `${text} ${path}`).toEqual([reason, at]);
    }
});

test('an index the sequence does not have is refused', () => {
    for (const index of [-1, 3, 0.5, Number.NaN]) {
        expect(refused(() => insertAt('[1, 2]', [], index, null)).kind).toBe('no_path');
        expect(refused(() => removeAt('[1, 2]', [], index)).kind).toBe('no_path');
    }
    expect(refused(() => removeAt('[1, 2]', [], 2)).kind).toBe('no_path');
});

test('an item that holds an anchor is not taken out, and an alias is', () => {
    const text = 'a:\n  - 1\n  - {b: &b 2}\n  - &c [3]\n  - &d {}\n  - *b\n';
    for (const [index, at] of [
        [1, 17],
        [2, 27],
        [3, 38],
    ] as const) {
        const { kind, at: place } = refused(() => removeAt(text, ['a'], index));
        expect([kind, place]).toEqual(['shared', at]);
    }
    expect(removeAt(text, ['a'], 4)).toBe(text.replace('  - *b\n', ''));
});

test('an item is read within the options, and written within them', () => {
    const within = (bytes: number): Options =>
        new Options({ limits: new Limits().bytes(bytes).depth(4) });
    expect(push('- a\n', [], 'b', within(8))).toBe('- a\n- b\n');
    expect(refused(() => push('- a\n', [], 'b', within(7))).limit).toBe(7);
    expect(refused(() => push('- a\n', [], 'b', within(3))).limit).toBe(3);
    expect(removeAt('a:\n-', ['a'], 0, within(6))).toBe('a: []\n');
    expect(refused(() => removeAt('a:\n-', ['a'], 0, within(5))).kind).toBe('too_large');
    expect(push('- a\n', [], 'no', new Options({ quoting: 'yaml_1_1' }))).toBe("- a\n- 'no'\n");
    const tags = new Options({ tags: true });
    expect(removeAt('a: [!t , y]\n', ['a'], 1, tags)).toBe('a: [!t ]\n');
});

test('a text is written so that it reads back', () => {
    for (const text of ['', ' ', 'a: b', "'", 'a, b]', '\u0085', '...', 'a:', '#', 'l1\nl2\n']) {
        for (const list of ['- a\n', '[a]\n', '[\n  a\n]\n']) {
            const item = read(push(list, [], text))
                .root()
                .item(1);
            expect(item?.value(), JSON.stringify(text)).toBe(text);
        }
    }
    // Half a surrogate pair is the U+FFFD that UTF-8 holds in its place.
    expect(push('[]', [], '\ud800')).toBe('[\ufffd]');
});
