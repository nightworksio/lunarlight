// A known value that is written as a text of its own, and not as the marker.
import { expect, test } from 'vitest';

import { Secret } from '@nightworksio/lunarlight-secret';

import { thrown } from '../../tools/thrown.ts';
import { Redactor, RuleError } from '../src/index.ts';
import { chunks, streamed, utf8, whole } from './texts.ts';

/** A redactor of a plain value and of `known`, each replaced by the text beside it. */
const replacing = (...known: readonly [string, string, string][]) =>
    new Redactor({
        known: [
            { name: 'PLAIN', value: 'abcd' },
            ...known.map(([replacement, name, value]) => ({ replacement, name, value })),
        ],
    });

test('a known value is replaced by a text of its own', () => {
    const redactor = replacing(
        ['<gone>', 'A', 'hunter2'],
        ['<gone>', 'B', 'cdef'],
        ['<host>', 'C', 'fghi'],
        ['<host>', 'D', 'x\ny'],
    );
    for (const [text, expected] of [
        ['a hunter2 b', 'a <gone> b'],
        ['a hunter%32 b', 'a <gone> b'],
        ['abcd fghi cdef', '[REDACTED] <host> <gone>'],
        ['x\ny', '<host>'],
        // What a key takes beside one changes nothing.
        ['password=hunter2x', 'password=<gone>'],
        // Values that are written otherwise overlap: the marker.
        ['abcdef', '[REDACTED]'],
        ['cdefghi', '[REDACTED]'],
        ['password=<gone> <host>', 'password=<gone> <host>'],
    ] as const) {
        expect(redactor.text(text)).toBe(expected);
        expect(redactor.text(expected)).toBe(expected);
        for (let size = 1; size <= text.length; size++) {
            const [out] = streamed(redactor.stream(), chunks(utf8(text), size));
            expect(out, `${text} by ${size}`).toBe(expected);
        }
    }
    expect(whole(redactor, 'hunter2')[1]).toEqual({ 'known:A': 1 });
    const value = { password: '<gone>', note: 'hunter2' };
    expect(redactor.value(value)).toEqual({ password: '<gone>', note: '<gone>' });
});

test('a value with a text of its own is written so whatever else is asked', () => {
    const secret = new Secret('hunter2', 'A');
    const redactor = new Redactor({
        namedKnown: true,
        markerKey: 'k'.repeat(32),
        known: [secret, { value: secret, replacement: '<gone>' }],
    });
    expect(whole(redactor, 'hunter2')).toEqual(['<gone>', { 'known:A': 1 }]);
    // The marker itself is a text like any other, and says nothing of its own.
    const same = replacing(['[REDACTED]', 'A', 'hunter2']);
    expect(same.text('hunter2 abcd')).toBe('[REDACTED] [REDACTED]');
});

test('a text that cannot replace a value is refused and not told', () => {
    for (const text of [
        ...['', '  ', 'ab', '***', 'a\nb', 'xyx'],
        // As the marker begins or ends, or as another replacement does.
        ...['x[RED', ']abc', '[REDACTED', '[REDACTED]x', '<gone>x', 'x<gone>', 'x<go', 'ne>x'],
        // One that holds a known value, its own, another's, or one escaped.
        ...['<hunter2>', '<second>', '<abcd>', '<hunter%32>'],
    ]) {
        const error = thrown(() => replacing(['<gone>', 'A', 'hunter2'], [text, 'B', 'second']));
        expect(error, text).toBeInstanceOf(RuleError);
        expect((error as RuleError).kind, text).toBe('replacement');
        expect(String(error)).not.toContain('hunter');
    }
    const wrong = thrown(() => new Redactor({ known: [{ value: 'a', replacement: 1 } as never] }));
    expect(String(wrong)).toContain('whose replacement is a number');
});
