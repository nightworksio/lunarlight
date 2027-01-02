// How many runs a compacted session keeps of the text as it was given: no more than its edits part
// it in, however many pieces the text between them is held in.
import { expect, test } from 'vitest';

import { NewValue, Session } from '../src/index.ts';

test('what was given between two edits is one run, wherever it starts', () => {
    const edited = new Session('{"a":"s","b":[1,2,{"c":3}],"d":4}');
    edited.set(['a'], NewValue.string('x'.repeat(400)));
    edited.set(['b', 1], NewValue.number('5'));
    edited.remove(['b', 1]);
    edited.set(['a'], NewValue.string('t'));
    expect(edited.text()).toBe('{"a":"t","b":[1,{"c":3}],"d":4}');
    // What is before the value, the value, and what is after it up to where an item was and past it.
    expect(edited.runs).toBe(4);
});
