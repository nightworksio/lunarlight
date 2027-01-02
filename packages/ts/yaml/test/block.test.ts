import { describe, expect, test } from 'vitest';

import { Options, read } from '../src/index.ts';
import { set } from './edits.ts';

/**
 * `text` with the value at `path`, keys and indexes split at `.`, set to `value`, after checking
 * that what is written reads back as `value`. The empty path names the document's own value.
 */
function written(text: string, path: string, value: string): string {
    const steps = path === '' ? [] : path.split('.');
    const result = set(text, steps, value);
    let node = read(result).root();
    for (const step of steps) {
        const next = /^\d+$/u.test(step) ? node.item(Number(step)) : node.get(step);
        expect(next, result).toBeDefined();
        node = next ?? node;
    }
    expect(node.asString(), result).toBe(value);
    return result;
}

describe('a text set over a literal block', () => {
    test('has the line ends that follow the block', () => {
        // The text's first line ends in a lone `\r`, and the block's in `\n`: a `\r` written last
        // would read as one line end with that `\n`.
        expect(written('\r  <: |\n', '<', 'x\n\n')).toBe('\r  <: |+\n    x\n\n');
        expect(written('\r  <: |\n', '<', '\n x\ty\n\nz\nw\n\n')).toBe(
            '\r  <: |2+\n\n     x\ty\n\n    z\n    w\n\n',
        );
        expect(written('a: |\r  x\r\nb: 1\n', 'a', 'y\n\n')).toBe('a: |+\r\n  y\r\n\r\nb: 1\n');
        expect(written('a: |\n  x\rb: 1\n', 'a', 'y\n\n')).toBe('a: |+\r  y\r\rb: 1\n');
        expect(written('a: 1\r\nb: |\n  x', 'b', 'y\n\n')).toBe('a: 1\r\nb: |+\r\n  y\r\n\r\n');
    });

    test('stays one at its column', () => {
        expect(written('title: |\n    a\n    b\nx: y\n', 'title', 'c\nd\n')).toBe(
            'title: |\n    c\n    d\nx: y\n',
        );
    });

    test('has the chomping indicator that says how it ends', () => {
        let text = 'a: |+\n  x\n\nb: 1\n';
        expect(written(text, 'a', 'y')).toBe('a: |-\n  y\n\nb: 1\n');
        expect(written(text, 'a', 'y\n')).toBe('a: |\n  y\n\nb: 1\n');
        text = 'a: |-\n  x\nb: 1\n';
        expect(written(text, 'a', 'y\n\n')).toBe('a: |+\n  y\n\nb: 1\n');
        expect(written(text, 'a', 'y\n\n\n')).toBe('a: |+\n  y\n\n\nb: 1\n');
    });

    test('of nothing or of line ends alone is a block of no lines', () => {
        const text = 'a: |\n  x\nb: 1\n';
        expect(written(text, 'a', '')).toBe('a: |-\nb: 1\n');
        expect(written(text, 'a', '\n')).toBe('a: |+\n\nb: 1\n');
        expect(written(text, 'a', '\n\n')).toBe('a: |+\n\n\nb: 1\n');
    });

    test('of nothing is quoted where a deeper line after it would be read as its own', () => {
        // A tab is no indentation, so the line it is on holds something, a space deep: the first
        // line a block of no lines would be read from.
        expect(written('a: >\n  x\n \t\n', 'a', '')).toBe("a: ''\n \t\n");
        // So would a comment that stands deeper than the key and less deep than the block's lines.
        const text = 'a: |\n    x\n  # c\nb: 1\n';
        expect(written(text, 'a', '')).toBe("a: ''\n  # c\nb: 1\n");
        // A text of lines says where they start, and the comment stays one.
        expect(written(text, 'a', 'y')).toBe('a: |-\n    y\n  # c\nb: 1\n');
        // A block that says its indentation reads no line less deep than that.
        expect(written('a: >2\n  x\n \t\n', 'a', '')).toBe("a: ''\n \t\n");
        // Nor does any block of no lines read a tab right after its header.
        expect(written('a: |\n  x\n\t\nb: 1\n', 'a', '')).toBe("a: ''\n\t\nb: 1\n");
        const tabbed = 'a: |\n  x\n\t# c\nb: 1\n';
        expect(written(tabbed, 'a', '')).toBe("a: ''\n\t# c\nb: 1\n");
    });

    test('that keeps its line ends is quoted where blank lines follow', () => {
        expect(written('a: |\n  x\n \nb: 1\n', 'a', 'y\n\n')).toBe('a: "y\\n\\n"\n \nb: 1\n');
    });

    test('keeps the comment after the mark', () => {
        expect(written('a: |-  # kept\n  x\nb: 1\n', 'a', 'y\nz\n')).toBe(
            'a: |  # kept\n  y\n  z\nb: 1\n',
        );
    });

    test('counts a line that starts with a space from what holds the block', () => {
        let text = 'a:\n  b: |\n      x\n';
        expect(written(text, 'a.b', '  y\n')).toBe('a:\n  b: |4\n        y\n');
        expect(written(text, 'a.b', '\n  y\n')).toBe('a:\n  b: |4\n\n        y\n');
        text = '- |\n  x\n- a: |\n    x\n';
        expect(written(text, '0', ' y\n')).toBe('- |2\n   y\n- a: |\n    x\n');
        expect(written(text, '1.a', ' y\n')).toBe('- |\n  x\n- a: |2\n     y\n');
    });

    test('keeps an indentation indicator', () => {
        expect(written('a: |2-\n   x\n', 'a', 'y\n')).toBe('a: |2\n  y\n');
        expect(written('a:\n- |1\n  x\n', 'a.0', 'y')).toBe('a:\n- |1-\n y\n');
    });

    test('over a block of no lines writes its lines a step deeper than what holds it', () => {
        expect(written('a: |\nb: 1\n', 'a', 'x\n')).toBe('a: |\n  x\nb: 1\n');
        expect(written('c:\n  a: |-\n  b: 1\n', 'c.a', 'x\n')).toBe('c:\n  a: |\n    x\n  b: 1\n');
    });

    test('writes over every line of the old block', () => {
        expect(written('a: |\n  x\n     \n\n  # z\nb: 1\n', 'a', 'y')).toBe('a: |-\n  y\nb: 1\n');
        expect(written('a: |\n  x\n     \nb: 1\n', 'a', 'y\n')).toBe('a: |\n  y\nb: 1\n');
    });

    test('at the end of the text ends its empty lines', () => {
        expect(written('a: |\n  x', 'a', 'y\n')).toBe('a: |\n  y');
        expect(written('a: |\n  x', 'a', 'y')).toBe('a: |-\n  y');
        expect(written('a: |\n  x', 'a', 'y\n\n')).toBe('a: |+\n  y\n\n');
        expect(written('a: |\n  x', 'a', '\n')).toBe('a: |+\n\n');
        expect(written('a: |\n  x\n', 'a', 'y\n\n')).toBe('a: |+\n  y\n\n');
    });

    test("ends its lines as the text's first line does", () => {
        expect(written('a: |\r\n  x\r\n  y\r\nb: 1\r\n', 'a', 'c\nd\n')).toBe(
            'a: |\r\n  c\r\n  d\r\nb: 1\r\n',
        );
    });

    test("takes a tag's place", () => {
        expect(set('a: !t |\n  x\n', ['a'], 'y\n', new Options({ tags: true }))).toBe(
            'a: |\n  y\n',
        );
    });

    test('that a block cannot hold there is written as any other is', () => {
        const text = 'a: |\n  x\nb: 1\n';
        expect(written(text, 'a', 'y\r\n')).toBe('a: "y\\r\\n"\nb: 1\n');
        expect(written(text, 'a', 'y\u0007\n')).toBe('a: "y\\a\\n"\nb: 1\n');
        expect(written('|\n  x\n', '', 'y\n')).toBe('"y\\n"\n');
        expect(written('-\n  |\n   x\n', '0', 'y\n')).toBe('-\n  "y\\n"\n');
        const deep = 'a:\n  b:\n    c:\n      d:\n        e: |\n                  x\n';
        expect(written(deep, 'a.b.c.d.e', ' y\n')).toBe(
            'a:\n  b:\n    c:\n      d:\n        e: " y\\n"\n',
        );
    });

    test('holds a tab after the margin', () => {
        expect(written('a: |\n  x\n', 'a', '\ty\n')).toBe('a: |2\n  \ty\n');
    });

    test('holds a line beyond ASCII', () => {
        expect(written('a: |\n  x\n  é\nb: 1\n', 'a', 'ü\n')).toBe('a: |\n  ü\nb: 1\n');
    });
});

describe('a text set over a folded block', () => {
    const text = 'a: >\n  x\nb: 1\n';

    test('stays one at its column, with the comment after its mark', () => {
        expect(written('a: >\n    one two\n    three\nb: 1\n', 'a', 'een twee drie')).toBe(
            'a: >-\n    een twee drie\nb: 1\n',
        );
        expect(written('a: >-  # kept\n  x\n\nb: 1\n', 'a', 'y\n')).toBe(
            'a: >  # kept\n  y\n\nb: 1\n',
        );
    });

    test('has an empty line more for each line end the block would join', () => {
        expect(written(text, 'a', 'c\nd\n\ne\n')).toBe('a: >\n  c\n\n  d\n\n\n  e\nb: 1\n');
        expect(written(text, 'a', '\n\nc\nd')).toBe('a: >-\n\n\n  c\n\n  d\nb: 1\n');
    });

    test('has the line ends around a line that starts with white space as they are', () => {
        expect(written(text, 'a', 'c\n  d\n\n\te\n\nf\ng\n')).toBe(
            'a: >\n  c\n    d\n\n  \te\n\n  f\n\n  g\nb: 1\n',
        );
        expect(written(text, 'a', ' c\nd')).toBe('a: >2-\n   c\n  d\nb: 1\n');
    });

    test('is quoted where a block cannot hold it there', () => {
        expect(written(text, 'a', 'y\r\n')).toBe('a: "y\\r\\n"\nb: 1\n');
        expect(written('>\n  x\n', '', 'y')).toBe('y\n');
    });
});

test('a text of any lines reads back from its block', () => {
    const pieces = ['a', 'b c', ' ', '\t', '\n', '\n\n', 'é'];
    // Every text of up to four pieces.
    let texts = [''];
    for (let length = 0; length < 4; length++) {
        texts = ['', ...texts.flatMap((text) => pieces.map((piece) => text + piece))];
    }
    for (const mark of ['|', '>']) {
        for (const value of new Set(texts)) {
            const result = written(`a: ${mark}\n  x y\n  z\nb: 1\n`, 'a', value);
            expect(result.startsWith(`a: ${mark}`), result).toBe(true);
            expect(result.endsWith('\nb: 1\n'), result).toBe(true);
        }
    }
});
