// The sets an encoder keeps are the Rust crate's, as the crate's own test writes them into its
// tables, so the two cannot drift.
import { expect, test } from 'vitest';

import { tables } from '../../tools/files.ts';
import { FORM_KEPT, UNRESERVED } from '../src/index.ts';

/** The characters of `kept` in the order of their code points, as the tables write a set. */
function ordered(kept: string): string {
    return Array.from(kept).sort().join('');
}

test('the unreserved characters and a form’s are the Rust crate’s', () => {
    expect(ordered(UNRESERVED)).toBe(tables('encoding')['KEPT_UNRESERVED']);
    expect(ordered(FORM_KEPT)).toBe(tables('encoding')['KEPT_FORM']);
    expect(UNRESERVED).toHaveLength(66);
    expect(FORM_KEPT).toHaveLength(66);
});
