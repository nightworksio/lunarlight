import { expect, test } from 'vitest';

import { failures } from '../../tools/vectors.ts';
import { answer } from './answer.ts';
import { cases } from './workerd.ts';

test('what the Rust crate withholds, this package withholds', async () => {
    const all = cases().filter(({ path }) => path.startsWith('problem/test/rust/'));
    expect(all.length).toBeGreaterThan(3000);
    expect(await failures(all, answer)).toEqual([]);
});
