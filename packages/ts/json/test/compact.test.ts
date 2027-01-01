// A session whose compacted text is not read goes on as it was: each edit is held to the limits, so
// no text makes that happen, and the reader is made to refuse here.
import { expect, test, vi } from 'vitest';

import type * as parsing from '../src/parse.ts';

const reader = vi.hoisted(() => ({ refuses: false, asked: 0 }));

vi.mock(import('../src/parse.ts'), async (original): Promise<typeof parsing> => {
    const real = await original();
    return {
        ...real,
        parse: (...given) => {
            // A value an edit writes is read as well, and is none of the session's text.
            if (!given[0].startsWith('{')) {
                return real.parse(...given);
            }
            reader.asked += 1;
            if (reader.refuses) {
                throw new Error('it is not read');
            }
            return real.parse(...given);
        },
    };
});

const { NewValue, Session } = await import('../src/index.ts');

test('a session that cannot compact holds what it held, and answers as it did', () => {
    const edited = new Session('{"a":"s"}');
    edited.set(['a'], NewValue.string('x'.repeat(60)));
    const before = reader.asked;
    reader.refuses = true;
    edited.set(['a'], NewValue.string('t'));
    expect(reader.asked).toBe(before + 1);
    expect(edited.runs).toBeUndefined();
    expect(edited.held).toBeGreaterThan(60);
    expect(edited.text()).toBe('{"a":"t"}');
    reader.refuses = false;
    edited.set(['a'], NewValue.string('u'));
    expect([edited.text(), edited.held]).toEqual(['{"a":"u"}', 9]);
});
