import { inspect } from 'node:util';

import { expect, test } from 'vitest';

import { NewValue } from '../src/index.ts';

test('a value is written compact, and shows its kind alone', () => {
    const value = NewValue.object([
        ['b', NewValue.array([NewValue.string('x\n'), NewValue.number('1')])],
        ['a', NewValue.raw('{"c": null}')],
        ['t', NewValue.bool(true)],
        ['n', NewValue.null()],
    ]);
    expect(value.compact()).toBe('{"b":["x\\n",1],"a":{"c": null},"t":true,"n":null}');
    expect(JSON.stringify(NewValue.string('s3cr3t'))).toBe('{"kind":"string"}');
    expect(inspect(NewValue.string('s3cr3t'))).not.toContain('s3cr3t');
});
